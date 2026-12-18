//! Checks over the resolved model: profiles (schema, bindings, readiness, rules, cross-profile
//! reuse) and coverage (adapters, modules, suite cases). Pure: inputs are file contents and the
//! facts the I/O edge observed, never paths it opens.

mod binding;
mod binding_parts;
pub mod coverage;
mod profile;
pub mod ptree;
mod readiness;
mod rules;
mod values;

pub use coverage::{Observed, check_coverage, manifest_path};

use portolan_model::{Model, RuleKind};
use portolan_syntax::{Code, Diagnostic, FileId, Label, SourceMap, Span};
use std::collections::BTreeSet;
pub use values::DeployValue;
use values::PCx;

/// Facts from outside the declarations. Explicit: the tool reads no clock itself.
#[derive(Debug, Clone)]
pub struct CheckInputs {
    /// Today's date, `YYYY-MM-DD`, for provisional readiness expiry.
    pub today: String,
    /// `(adapter, port)` pairs recorded as ready.
    pub ready: BTreeSet<(String, String)>,
}

/// What checking the profiles concluded, and the deployment values they hold (which the source
/// scanner then refuses as literals in code).
#[derive(Debug, Default)]
pub struct ProfileReport {
    pub diags: Vec<Diagnostic>,
    pub deployment_values: Vec<(FileId, DeployValue)>,
}

/// Checks every profile, then the rules that span profiles.
pub fn check_profiles(
    model: &Model,
    map: &SourceMap,
    profiles: &[FileId],
    inputs: &CheckInputs,
) -> Vec<Diagnostic> {
    check_profiles_full(model, map, profiles, inputs).diags
}

/// [`check_profiles`], also returning every deployment value.
pub fn check_profiles_full(
    model: &Model,
    map: &SourceMap,
    profiles: &[FileId],
    inputs: &CheckInputs,
) -> ProfileReport {
    let mut diags = Vec::new();
    let mut values: Vec<(FileId, String, Vec<DeployValue>)> = Vec::new();
    for &file in profiles {
        let root = match ptree::parse(&map.get(file).text) {
            Ok(root) => root,
            Err((msg, span)) => {
                diags.push(Diagnostic::error(
                    Code::ProfileSyntax,
                    msg,
                    Label::new(file, span, "invalid TOML"),
                ));
                continue;
            }
        };
        let shared_bindings = ptree_bindings(&root);
        let mut cx = PCx {
            model,
            file,
            diags: Vec::new(),
            deploy_values: Vec::new(),
            shared_bindings,
        };
        profile::check_profile(&mut cx, &root, inputs);
        rules::check_rules(model, file, &root, &inputs.today, &mut cx.diags);
        if model
            .rules
            .iter()
            .any(|r| r.kind == RuleKind::RequireEveryPort)
        {
            for port in model.ports.keys() {
                if root.path(&["ports", port]).is_none() {
                    let at = root.get("ports").map_or(Span::new(0, 0), |p| p.span);
                    cx.err(
                        Code::PortNotBound,
                        format!("port `{port}` is not bound"),
                        at,
                        "missing binding",
                    )
                    .hint = Some(format!(
                        "add `[ports.{port}]` with an adapter (a refusing `none` adapter is a binding too)"
                    ));
                }
            }
        }
        let name = root
            .get("name")
            .and_then(ptree::PNode::as_str)
            .unwrap_or("?")
            .to_string();
        values.push((file, name, std::mem::take(&mut cx.deploy_values)));
        diags.extend(cx.diags);
    }
    if model
        .rules
        .iter()
        .any(|r| r.kind == RuleKind::DistinctValues)
    {
        distinct(&values, &mut diags);
    }
    let deployment_values = values
        .into_iter()
        .flat_map(|(file, _, vals)| vals.into_iter().map(move |v| (file, v)))
        .collect();
    ProfileReport {
        diags,
        deployment_values,
    }
}

/// No deployment value of one profile may appear in another, unless declared `@shared`.
fn distinct(values: &[(FileId, String, Vec<DeployValue>)], diags: &mut Vec<Diagnostic>) {
    for (i, (file, name, vals)) in values.iter().enumerate() {
        for v in vals.iter().filter(|v| !v.shared) {
            let earlier = values[..i].iter().find_map(|(f, n, others)| {
                others
                    .iter()
                    .find(|o| !o.shared && o.text == v.text)
                    .map(|o| (f, n, o))
            });
            if let Some((ofile, oname, o)) = earlier {
                let msg = format!(
                    "`{}` in profile `{name}` reuses the value of `{}` in profile `{oname}`",
                    v.path, o.path
                );
                let d = Diagnostic::error(Code::ValueReused, msg, Label::new(*file, v.span, "reused value"))
                    .with_secondary(Label::new(*ofile, o.span, "first used here"))
                    .with_hint("each environment needs its own value; declare the field @shared if this value is legitimately common");
                diags.push(d);
            }
        }
    }
}

/// `(port, adapter)` for every binding a `shares` may name: its adapter, and each member of a
/// composite (a relay chain whose first member also serves another port).
fn ptree_bindings(root: &ptree::PNode) -> Vec<(String, String)> {
    let ports = root
        .get("ports")
        .map(ptree::PNode::entries)
        .unwrap_or_default();
    let mut out = Vec::new();
    for (p, _, b) in ports.iter().filter(|(_, _, b)| b.get("shares").is_none()) {
        out.extend(
            b.get("adapter")
                .and_then(ptree::PNode::as_str)
                .map(|a| (p.clone(), a.to_string())),
        );
        if let Some(ptree::PVal::Array(members)) = b.get("members").map(|m| &m.val) {
            out.extend(
                members
                    .iter()
                    .filter_map(|m| m.as_str().map(|a| (p.clone(), a.to_string()))),
            );
        }
    }
    out
}
