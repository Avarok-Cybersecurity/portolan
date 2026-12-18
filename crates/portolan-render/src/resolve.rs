//! A spec's values, read from its profile and the adapters the profile binds.

use crate::spec::{KeySpec, Source, Spec};
use portolan_check::ptree::{PNode, PVal};
use portolan_model::Model;
use portolan_syntax::ast::Value as Lit;
use portolan_syntax::{Code, Diagnostic, FileId, Label};
use serde_json::{Map, Value};

#[derive(Debug, Clone)]
pub struct Job {
    pub spec: Spec,
    pub values: Vec<(KeySpec, Value)>,
}

pub fn resolve(
    spec: &Spec,
    profiles: &[(String, PNode)],
    model: &Model,
    file: FileId,
    diags: &mut Vec<Diagnostic>,
) -> Option<Job> {
    let Some((_, root)) = profiles.iter().find(|(n, _)| *n == spec.profile) else {
        diags.push(Diagnostic::error(
            Code::BadRenderSpec,
            format!("no profile is named `{}`", spec.profile),
            Label::new(file, spec.at, "rendered from it"),
        ));
        return None;
    };
    let before = diags.len();
    let mut values = Vec::new();
    for k in &spec.keys {
        let v = match &k.source {
            Source::Path(parts) => {
                let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
                root.path(&refs).map(json)
            }
            Source::Union { key, sep } => union(root, model, key).map(|items| match sep {
                Some(sep) => Value::String(items.join(sep)),
                None => Value::Array(items.into_iter().map(Value::String).collect()),
            }),
            Source::Text(parts) => at(root, parts).and_then(scalar).map(Value::String),
            Source::Join { path, sep } => at(root, path)
                .and_then(|n| match &n.val {
                    PVal::Array(items) => items.iter().map(scalar).collect::<Option<Vec<_>>>(),
                    _ => None,
                })
                .map(|items| Value::String(items.join(sep))),
            Source::Json(parts) => at(root, parts).map(|n| Value::String(json(n).to_string())),
            Source::Format(template) => fill(template, root).map(Value::String),
        };
        match v {
            Some(v) if has_shell_default(&v) => diags.push(
                Diagnostic::error(
                    Code::ShellDefault,
                    format!("`{}` would render `${{...}}`", k.out.join(".")),
                    Label::new(file, k.at, "rendered here"),
                )
                .with_hint(
                    "a missing value must fail where it is read; state the value in the profile",
                ),
            ),
            Some(v) => values.push((k.clone(), v)),
            None => diags.push(Diagnostic::error(
                Code::BadRenderSpec,
                format!("profile `{}` has no value for this source", spec.profile),
                Label::new(file, k.at, "nothing to render"),
            )),
        }
    }
    (diags.len() == before).then(|| Job {
        spec: spec.clone(),
        values,
    })
}

pub fn json(n: &PNode) -> Value {
    match &n.val {
        PVal::Str(s) | PVal::Date(s) => Value::String(s.clone()),
        PVal::Int(i) => Value::from(*i),
        PVal::Float(f) => Value::from(*f),
        PVal::Bool(b) => Value::Bool(*b),
        PVal::Array(items) => Value::Array(items.iter().map(json).collect()),
        PVal::Table(entries) => Value::Object(
            entries
                .iter()
                .map(|(k, _, v)| (k.clone(), json(v)))
                .collect::<Map<_, _>>(),
        ),
    }
}

/// Every `provides.<key>` string of the adapters the profile binds, `{path}` filled in from the
/// profile, sorted and without repeats. `None` if a placeholder names nothing.
fn union(root: &PNode, model: &Model, key: &str) -> Option<Vec<String>> {
    let mut bound: Vec<String> = Vec::new();
    for (_, _, b) in root.get("ports").map(PNode::entries).unwrap_or_default() {
        bound.extend(b.get("adapter").and_then(PNode::as_str).map(str::to_string));
        if let Some(PVal::Array(members)) = b.get("members").map(|m| &m.val) {
            bound.extend(
                members
                    .iter()
                    .filter_map(|m| m.as_str().map(str::to_string)),
            );
        }
    }
    let mut out = Vec::new();
    for a in model.adapters.values().filter(|a| bound.contains(&a.name)) {
        for (_, v) in a.provides.iter().filter(|(k, _)| k == key) {
            let items = match v {
                Lit::List(items, _) => items.iter().collect(),
                one => vec![one],
            };
            for item in items {
                if let Lit::Str(s, _) = item {
                    out.push(fill(s, root)?);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    Some(out)
}

fn at<'a>(root: &'a PNode, parts: &[String]) -> Option<&'a PNode> {
    let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
    root.path(&refs)
}

/// A string, number, boolean or date as text; `None` for lists and tables.
fn scalar(n: &PNode) -> Option<String> {
    match &n.val {
        PVal::Str(s) | PVal::Date(s) => Some(s.clone()),
        PVal::Int(i) => Some(i.to_string()),
        PVal::Float(f) => Some(f.to_string()),
        PVal::Bool(b) => Some(b.to_string()),
        PVal::Array(_) | PVal::Table(_) => None,
    }
}

/// `wss://*.{environment.apex}` with the profile's apex.
/// A `${...}` is left as written, for the shell-default refusal to report.
fn fill(template: &str, root: &PNode) -> Option<String> {
    if template.contains("${") {
        return Some(template.to_string());
    }
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let close = rest[open..].find('}')? + open;
        out.push_str(&rest[..open]);
        let path: Vec<&str> = rest[open + 1..close].split('.').collect();
        out.push_str(&scalar(root.path(&path)?)?);
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn has_shell_default(v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains("${"),
        Value::Array(items) => items.iter().any(has_shell_default),
        Value::Object(m) => m.values().any(has_shell_default),
        _ => false,
    }
}
