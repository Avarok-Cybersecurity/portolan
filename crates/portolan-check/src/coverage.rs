//! Declarations against the code and suites that back them: every port has an adapter, every
//! adapter's module exists, and every requirement has a suite case (and every case a requirement).

use portolan_model::{Model, Port};
use portolan_syntax::{Code, Diagnostic, Label};
use std::collections::{BTreeMap, BTreeSet};

/// What the I/O edge observed: manifest texts by path, and which module paths exist.
#[derive(Debug, Clone, Default)]
pub struct Observed {
    pub manifests: BTreeMap<String, String>,
    pub existing_paths: BTreeSet<String>,
}

pub fn manifest_path(port: &Port) -> Option<String> {
    port.suite
        .as_ref()
        .map(|s| format!("{}/{}", s.path.trim_end_matches('/'), s.manifest))
}

pub fn check_coverage(model: &Model, observed: &Observed) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for port in model.ports.values() {
        if !model
            .adapters
            .values()
            .any(|a| a.implements.contains(&port.name))
        {
            let d = Diagnostic::error(
                Code::PortWithoutAdapter,
                format!("port `{}` has no adapter", port.name),
                Label::new(port.loc.file, port.loc.span, "no adapter implements this"),
            )
            .with_hint("declare at least one adapter, even a refusing `none` adapter");
            diags.push(d);
        }
        check_suite(port, observed, &mut diags);
    }
    for a in model.adapters.values() {
        if !a.planned && !observed.existing_paths.contains(&a.module) {
            let msg = format!(
                "adapter `{}` points at `{}`, which does not exist",
                a.name, a.module
            );
            diags.push(Diagnostic::error(
                Code::MissingModule,
                msg,
                Label::new(a.loc.file, a.loc.span, "module not found"),
            ));
        }
    }
    diags
}

fn check_suite(port: &Port, observed: &Observed, diags: &mut Vec<Diagnostic>) {
    let (Some(suite), Some(path)) = (&port.suite, manifest_path(port)) else {
        return;
    };
    let at = Label::new(suite.loc.file, suite.loc.span, "this suite");
    let cases = match observed.manifests.get(&path).map(|t| parse_cases(t)) {
        Some(Ok(cases)) => cases,
        Some(Err(why)) => {
            diags.push(Diagnostic::error(
                Code::BadManifest,
                format!("`{path}` is not a case manifest: {why}"),
                at,
            ));
            return;
        }
        None => {
            let d = Diagnostic::error(Code::BadManifest, format!("`{path}` does not exist"), at)
                .with_hint("a manifest is `{\"cases\": [\"put.idempotent\", \"semantics.read_after_write\", …]}`");
            diags.push(d);
            return;
        }
    };
    let required: BTreeSet<String> = port.required_cases().into_iter().collect();
    for case in required.difference(&cases) {
        let msg = format!(
            "`{}` declares `{case}`, but `{path}` has no such case",
            port.name
        );
        let d = Diagnostic::error(
            Code::MissingCase,
            msg,
            Label::new(port.loc.file, port.loc.span, "requirement declared here"),
        )
        .with_secondary(at.clone())
        .with_hint("every requirement must be proved by a suite case");
        diags.push(d);
    }
    for case in cases.difference(&required) {
        let msg = format!(
            "case `{case}` in `{path}` backs no requirement of `{}`",
            port.name
        );
        diags.push(
            Diagnostic::error(Code::UnbackedCase, msg, at.clone())
                .with_hint("declare the requirement it proves, or remove the case"),
        );
    }
}

fn parse_cases(text: &str) -> Result<BTreeSet<String>, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let list = v
        .get("cases")
        .and_then(|c| c.as_array())
        .ok_or("no `cases` array")?;
    list.iter()
        .map(|c| match c {
            serde_json::Value::String(s) => Ok(s.clone()),
            other => other
                .get("id")
                .and_then(|i| i.as_str())
                .map(str::to_string)
                .ok_or_else(|| "a case is neither a string nor {\"id\": …}".to_string()),
        })
        .collect()
}
