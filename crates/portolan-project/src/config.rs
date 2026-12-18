//! `portolan.toml`: where a project's declarations, profiles and outputs are. Every key is
//! required; the tool has no built-in locations or budgets.

use crate::scan_config::{self, Scan};
use portolan_check::ptree::{PNode, PVal, parse};
use portolan_syntax::{Code, Diagnostic, FileId, Label, Span};

pub const FILE: &str = "portolan.toml";

#[derive(Debug, Clone)]
pub struct Config {
    /// Directories holding `.ports` files.
    pub ports: Vec<String>,
    /// Directories holding profile `.toml` files.
    pub profiles: Vec<String>,
    /// Where the generated profile JSON Schema is committed.
    pub schema: String,
    pub max_series_per_metric: u64,
    pub scan: Scan,
    /// The whole file, for locating diagnostics and later sections (`[[render]]`).
    pub root: PNode,
}

pub fn load(text: &str, file: FileId) -> Result<Config, Vec<Diagnostic>> {
    let root = parse(text)
        .map_err(|(msg, span)| vec![err(file, span, format!("portolan.toml: {msg}"))])?;
    let mut diags = Vec::new();
    let project = root.get("project");
    let at = project.map_or(Span::new(0, 0), |p| p.span);
    let list = |key: &str, diags: &mut Vec<Diagnostic>| -> Vec<String> {
        match project.and_then(|p| p.get(key)).map(|n| &n.val) {
            Some(PVal::Array(items)) if items.iter().all(|i| i.as_str().is_some()) => items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect(),
            _ => {
                diags.push(err(
                    file,
                    at,
                    format!("`project.{key}` must be a list of directories"),
                ));
                Vec::new()
            }
        }
    };
    let ports = list("ports", &mut diags);
    let profiles = list("profiles", &mut diags);
    let schema = match project
        .and_then(|p| p.get("schema"))
        .and_then(PNode::as_str)
    {
        Some(s) => s.to_string(),
        None => {
            diags.push(err(
                file,
                at,
                "`project.schema` must name where the profile schema is written".into(),
            ));
            String::new()
        }
    };
    let max_series_per_metric = match project
        .and_then(|p| p.get("max_series_per_metric"))
        .map(|n| &n.val)
    {
        Some(PVal::Int(n)) if *n > 0 => *n as u64,
        _ => {
            diags.push(err(
                file,
                at,
                "`project.max_series_per_metric` must be a positive integer".into(),
            ));
            0
        }
    };
    if let Some(p) = project {
        for (k, ks, _) in p.entries() {
            if !["ports", "profiles", "schema", "max_series_per_metric"].contains(&k.as_str()) {
                diags.push(err(
                    file,
                    *ks,
                    format!("`project.{k}` is not a project key"),
                ));
            }
        }
    }
    for (k, ks, _) in root.entries() {
        if !["project", "scan", "render"].contains(&k.as_str()) {
            diags.push(err(
                file,
                *ks,
                format!("`{k}` is not a portolan.toml table"),
            ));
        }
    }
    let scan = scan_config::load(&root, file, &mut diags);
    match (diags.is_empty(), scan) {
        (true, Some(scan)) => Ok(Config {
            ports,
            profiles,
            schema,
            max_series_per_metric,
            scan,
            root,
        }),
        _ => Err(diags),
    }
}

fn err(file: FileId, span: Span, msg: String) -> Diagnostic {
    Diagnostic::error(Code::BadConfig, msg, Label::new(file, span, "here"))
}
