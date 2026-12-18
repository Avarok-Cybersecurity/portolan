//! The pipelines behind `portolan check` and `portolan gen`, pure over a [`SourceTree`]: the CLI
//! drives them over the filesystem, the self-test over memory.

pub mod baseline;
pub mod config;
pub mod output;
pub mod render;
pub mod scan;
pub mod scan_config;
mod tree;

pub use tree::{MemTree, SourceTree};

use config::Config;
use portolan_check::{CheckInputs, Observed, check_coverage, manifest_path};
use portolan_model::{Model, ModelOptions, build};
use portolan_syntax::{Code, Diagnostic, FileId, Label, SourceMap, Span, parse};

/// Everything one run read and concluded.
#[derive(Debug)]
pub struct Report {
    pub map: SourceMap,
    pub diags: Vec<Diagnostic>,
    pub summary: String,
}

#[derive(Debug)]
pub struct Loaded {
    pub map: SourceMap,
    pub config: Config,
    pub config_file: FileId,
    pub model: Model,
    pub ports_files: Vec<FileId>,
    pub profile_files: Vec<FileId>,
    pub diags: Vec<Diagnostic>,
}

/// Reads the project file, the declarations and the profiles; resolves the model.
pub fn load(tree: &dyn SourceTree) -> Result<Loaded, Report> {
    let mut map = SourceMap::default();
    let text = tree.read(config::FILE);
    let config_file = map.add(config::FILE, text.clone().unwrap_or_default());
    let Some(text) = text else {
        let d = Diagnostic::error(
            Code::BadConfig,
            "no portolan.toml at the project root",
            Label::new(config_file, Span::new(0, 0), "expected here"),
        )
        .with_hint(
            "create one with a [project] table: ports, profiles, schema, max_series_per_metric",
        );
        return Err(Report {
            map,
            diags: vec![d],
            summary: "nothing checked".into(),
        });
    };
    let config = match config::load(&text, config_file)
        .and_then(|c| vendors_from_file(tree, c, config_file))
    {
        Ok(c) => c,
        Err(diags) => {
            return Err(Report {
                map,
                diags,
                summary: "nothing checked".into(),
            });
        }
    };
    let mut diags = Vec::new();
    let mut parsed = Vec::new();
    let mut ports_files = Vec::new();
    for path in files_in(tree, &config.ports, ".ports") {
        let src = tree.read(&path).unwrap_or_default();
        let id = map.add(path, src.clone());
        let p = parse(&src, id);
        diags.extend(p.diagnostics);
        parsed.push((id, p.file));
        ports_files.push(id);
    }
    let (model, more) = build(
        &map,
        &parsed,
        &ModelOptions {
            max_series_per_metric: config.max_series_per_metric,
        },
    );
    diags.extend(more);
    let profile_files = files_in(tree, &config.profiles, ".toml")
        .into_iter()
        .map(|path| {
            let src = tree.read(&path).unwrap_or_default();
            map.add(path, src)
        })
        .collect();
    Ok(Loaded {
        map,
        config,
        config_file,
        model,
        ports_files,
        profile_files,
        diags,
    })
}

/// Fills `scan.rules.vendors` from the registry file `scan.vendors` names, if it names one.
fn vendors_from_file(
    tree: &dyn SourceTree,
    mut c: config::Config,
    file: FileId,
) -> Result<config::Config, Vec<Diagnostic>> {
    let Some((path, at)) = c.scan.vendors_file.clone() else {
        return Ok(c);
    };
    let fail = |msg: String| {
        vec![Diagnostic::error(
            Code::BadConfig,
            msg,
            Label::new(file, at, "named here"),
        )]
    };
    let text = tree
        .read(&path)
        .ok_or_else(|| fail(format!("the vendor registry `{path}` does not exist")))?;
    c.scan.rules.vendors =
        scan_config::vendors_json(&text).map_err(|e| fail(format!("`{path}`: {e}")))?;
    Ok(c)
}

fn files_in(tree: &dyn SourceTree, dirs: &[String], ext: &str) -> Vec<String> {
    let mut out: Vec<String> = dirs
        .iter()
        .flat_map(|d| tree.list(d))
        .filter(|p| p.ends_with(ext))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// `portolan check`: declarations, profiles, coverage and generated-file currency.
pub fn check(tree: &dyn SourceTree, inputs: &CheckInputs) -> Report {
    let mut l = match load(tree) {
        Ok(l) => l,
        Err(r) => return r,
    };
    let mut diags = l.diags.clone();
    let (profile_diags, found, sources) = scan::profiles_and_sources(tree, &mut l, inputs);
    diags.extend(profile_diags);
    diags.extend(scan::unknown_vendors(&l));
    diags.extend(scan::judged(tree, &mut l, found));
    let mut observed = Observed::default();
    for port in l.model.ports.values() {
        if let Some(path) = manifest_path(port)
            && let Some(text) = tree.read(&path)
        {
            observed.manifests.insert(path, text);
        }
    }
    for a in l.model.adapters.values() {
        if tree.exists(&a.module) {
            observed.existing_paths.insert(a.module.clone());
        }
    }
    diags.extend(check_coverage(&l.model, &observed));
    diags.extend(drift(tree, &l));
    if !l.diags.iter().any(Diagnostic::is_error) {
        diags.extend(render::drift(tree, &l));
    }
    let summary = format!(
        "{} .ports files, {} ports, {} adapters, {} operations, {} profiles, {} sources checked",
        l.ports_files.len(),
        l.model.ports.len(),
        l.model.adapters.len(),
        l.model.ports.values().map(|p| p.ops.len()).sum::<usize>(),
        l.profile_files.len(),
        sources,
    );
    Report {
        map: l.map,
        diags,
        summary,
    }
}

/// `portolan gen`: the generated files and their contents.
pub fn generate(l: &Loaded) -> Vec<(String, String)> {
    let schema = portolan_gen::to_text(&portolan_gen::profile_schema(&l.model));
    vec![(l.config.schema.clone(), schema)]
}

/// A generated file that differs from what the declarations produce. Reported against the
/// project file entry that names it, never against the generated output itself.
pub fn drift(tree: &dyn SourceTree, l: &Loaded) -> Vec<Diagnostic> {
    if l.diags.iter().any(Diagnostic::is_error) {
        return Vec::new();
    }
    let at = l
        .config
        .root
        .path(&["project", "schema"])
        .map_or(Span::new(0, 0), |n| n.span);
    generate(l)
        .into_iter()
        .filter(|(path, text)| tree.read(path).as_deref() != Some(text.as_str()))
        .map(|(path, _)| {
            Diagnostic::error(
                Code::OutputDrift,
                format!("`{path}` is not what the declarations generate"),
                Label::new(l.config_file, at, "generated from the declarations"),
            )
            .with_hint(
                "run `portolan gen` and commit the result; never edit generated files by hand",
            )
        })
        .collect()
}
