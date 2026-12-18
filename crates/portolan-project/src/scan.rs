//! The scan step of `check`: sources under `scan.roots`, judged against the vendors, the
//! forbidden paths and the profiles' deployment values, then filtered by the baseline.

use crate::{Loaded, SourceTree, baseline};
use portolan_check::{CheckInputs, check_profiles_full};
use portolan_scan::{Finding, Modules, is_source, scan_file};
use portolan_syntax::{Code, Diagnostic, Label, Span};

/// Checks the profiles, then scans the sources against the deployment values they state.
/// Returns the profile diagnostics, every scan finding before the baseline, and the number of
/// sources scanned.
pub fn profiles_and_sources(
    tree: &dyn SourceTree,
    l: &mut Loaded,
    inputs: &CheckInputs,
) -> (Vec<Diagnostic>, Vec<Finding>, usize) {
    let profiles = check_profiles_full(&l.model, &l.map, &l.profile_files, inputs);
    let mut deployment: Vec<String> = profiles
        .deployment_values
        .into_iter()
        .map(|(_, v)| v.text)
        .filter(|v| !portolan_scan::is_loopback(v))
        .collect();
    deployment.sort();
    deployment.dedup();
    let (found, sources) = findings(tree, l, &deployment);
    (profiles.diags, found, sources)
}

/// `portolan baseline`: the baseline that records today's findings. Without `grow` it may only
/// lower or remove counts; a file that does not parse is never baselined.
pub fn rebaseline(
    tree: &dyn SourceTree,
    inputs: &CheckInputs,
    grow: bool,
) -> Result<(String, String), Vec<String>> {
    let mut l = crate::load(tree).map_err(|r| vec![crate::output::text(&r)])?;
    let (_, found, _) = profiles_and_sources(tree, &mut l, inputs);
    let unparsed: Vec<String> = found
        .iter()
        .filter(|f| f.diag.code == Code::UnparsedSource)
        .map(|f| {
            format!(
                "`{}` does not parse; fix it, it cannot be baselined",
                f.path
            )
        })
        .collect();
    if !unparsed.is_empty() {
        return Err(unparsed);
    }
    let path = l.config.scan.baseline.clone();
    let old = match tree.read(&path) {
        Some(t) => baseline::parse(&t)
            .map_err(|e| vec![format!("`{path}` is not a valid baseline: {e}")])?,
        None => baseline::Baseline::default(),
    };
    let new = baseline::of(&found);
    let grown: Vec<String> = new
        .counts
        .iter()
        .filter(|(k, n)| old.counts.get(*k).is_none_or(|o| *n > o))
        .map(|((code, file, value), n)| {
            format!(
                "{code} `{value}` in `{file}`: {n} sites, {} recorded",
                old.counts
                    .get(&(code.clone(), file.clone(), value.clone()))
                    .copied()
                    .unwrap_or(0)
            )
        })
        .collect();
    if !grow && !grown.is_empty() {
        return Err(grown);
    }
    Ok((path, baseline::to_text(&new)))
}

/// Every finding, before the baseline.
pub fn findings(
    tree: &dyn SourceTree,
    l: &mut Loaded,
    deployment: &[String],
) -> (Vec<Finding>, usize) {
    let mut modules = Modules::default();
    for a in l.model.adapters.values() {
        if let Some(v) = &a.vendor {
            modules
                .by_vendor
                .entry(v.clone())
                .or_default()
                .push(a.module.clone());
        }
    }
    let exclude = &l.config.scan.exclude;
    let skip = |p: &str| portolan_scan::glob::excluded(exclude, p);
    let mut paths: Vec<String> = l
        .config
        .scan
        .roots
        .iter()
        .flat_map(|r| tree.list_except(r, &skip))
        .filter(|p| is_source(p))
        .collect();
    paths.sort();
    paths.dedup();
    let mut out = Vec::new();
    let count = paths.len();
    for path in paths {
        let text = tree.read(&path).unwrap_or_default();
        let file = l.map.add(path.clone(), text.clone());
        out.extend(scan_file(
            file,
            &path,
            &text,
            &l.config.scan.rules,
            &modules,
            deployment,
        ));
    }
    (out, count)
}

/// An adapter's vendor must be one the scanner knows how to recognise.
pub fn unknown_vendors(l: &Loaded) -> Vec<Diagnostic> {
    l.model
        .adapters
        .values()
        .filter_map(|a| a.vendor.as_ref().map(|v| (a, v)))
        .filter(|(_, v)| !l.config.scan.rules.vendors.contains_key(*v))
        .map(|(a, v)| {
            Diagnostic::error(
                Code::BadConfig,
                format!(
                    "adapter `{}` declares vendor `{v}`, which portolan.toml does not describe",
                    a.name
                ),
                Label::new(a.loc.file, a.loc.span, "declared here"),
            )
            .with_hint(format!(
                "add [scan.vendors.{v}] with the vendor's imports, hosts and identifiers"
            ))
        })
        .collect()
}

/// The findings the baseline does not cover, and the baseline's own problems.
pub fn judged(tree: &dyn SourceTree, l: &mut Loaded, findings: Vec<Finding>) -> Vec<Diagnostic> {
    let path = l.config.scan.baseline.clone();
    let Some(text) = tree.read(&path) else {
        return baseline::apply(findings, &baseline::Baseline::default(), l.config_file, "");
    };
    let file = l.map.add(path.clone(), text.clone());
    match baseline::parse(&text) {
        Ok(b) => baseline::apply(findings, &b, file, &text),
        Err(msg) => vec![Diagnostic::error(
            Code::BadConfig,
            format!("`{path}` is not a valid baseline: {msg}"),
            Label::new(file, Span::new(0, 0), "here"),
        )],
    }
}
