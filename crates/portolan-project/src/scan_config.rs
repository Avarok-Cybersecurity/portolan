//! The `[scan]` table of portolan.toml. Every key is required; empty lists are explicit.

use portolan_check::ptree::{PNode, PVal};
use portolan_scan::{Forbid, ScanConfig, Vendor};
use portolan_syntax::{Code, Diagnostic, FileId, Label, Span};

#[derive(Debug, Clone)]
pub struct Scan {
    /// Directories whose sources are scanned.
    pub roots: Vec<String>,
    /// Globs of paths never scanned: `**/node_modules`, `**/*.test.ts`.
    pub exclude: Vec<String>,
    /// Where accepted pre-existing findings are recorded.
    pub baseline: String,
    pub rules: ScanConfig,
    /// `vendors = "<file>"`: the vendor registry is a JSON file, read when the project loads.
    pub vendors_file: Option<(String, Span)>,
}

const KEYS: [&str; 5] = ["roots", "exclude", "baseline", "vendors", "forbid"];

pub fn load(root: &PNode, file: FileId, diags: &mut Vec<Diagnostic>) -> Option<Scan> {
    let Some(scan) = root.get("scan") else {
        diags.push(err(file, Span::new(0, 0), "no `[scan]` table".into()).with_hint(
            "add [scan] with roots, baseline, vendors and forbid; `roots = []` scans nothing, explicitly",
        ));
        return None;
    };
    let before = diags.len();
    for (k, ks, _) in scan.entries() {
        if !KEYS.contains(&k.as_str()) {
            diags.push(err(file, *ks, format!("`scan.{k}` is not a scan key")));
        }
    }
    let roots = strings(scan, "roots", "scan.roots", file, diags);
    let baseline = match scan.get("baseline").and_then(PNode::as_str) {
        Some(b) => b.to_string(),
        None => {
            diags.push(err(
                file,
                scan.span,
                "`scan.baseline` must name the baseline file".into(),
            ));
            String::new()
        }
    };
    let exclude = strings(scan, "exclude", "scan.exclude", file, diags);
    let mut rules = ScanConfig::default();
    let mut vendors_file = None;
    match scan.get("vendors").map(|v| (&v.val, v)) {
        Some((PVal::Str(path), v)) => vendors_file = Some((path.clone(), v.span)),
        Some((PVal::Table(_), v)) => {
            for (name, _, t) in v.entries() {
                let at = format!("scan.vendors.{name}");
                for (k, ks, _) in t.entries() {
                    if !["imports", "hosts", "identifiers"].contains(&k.as_str()) {
                        diags.push(err(file, *ks, format!("`{at}.{k}` is not a vendor key")));
                    }
                }
                let vendor = Vendor {
                    imports: strings(t, "imports", &format!("{at}.imports"), file, diags),
                    hosts: strings(t, "hosts", &format!("{at}.hosts"), file, diags),
                    identifiers: strings(
                        t,
                        "identifiers",
                        &format!("{at}.identifiers"),
                        file,
                        diags,
                    ),
                };
                rules.vendors.insert(name.clone(), vendor);
            }
        }
        _ => diags.push(err(
            file,
            scan.span,
            "`scan.vendors` must be a table of vendors, or the path of a JSON file of them".into(),
        )),
    }
    match scan.get("forbid").map(|f| &f.val) {
        Some(PVal::Array(items)) => {
            for item in items {
                let path = item.get("path").and_then(PNode::as_str);
                let allowed = item
                    .get("allowed_in")
                    .map(|_| strings(item, "allowed_in", "allowed_in", file, diags));
                match (path, allowed, item.entries().len()) {
                    (Some(p), Some(a), 2) => rules.forbid.push(Forbid {
                        path: p.to_string(),
                        allowed_in: a,
                    }),
                    _ => diags.push(err(
                        file,
                        item.span,
                        "each `scan.forbid` entry is `{ path = \"…\", allowed_in = [...] }`".into(),
                    )),
                }
            }
        }
        _ => diags.push(err(
            file,
            scan.span,
            "`scan.forbid` must be a list (empty forbids nothing)".into(),
        )),
    }
    (diags.len() == before).then_some(Scan {
        roots,
        exclude,
        baseline,
        rules,
        vendors_file,
    })
}

/// A vendor registry file: `{ "<vendor>": { "imports": [...], "hosts": [...], "identifiers": [...] } }`,
/// every key required, no others.
pub fn vendors_json(text: &str) -> Result<std::collections::BTreeMap<String, Vendor>, String> {
    use serde_json::Value;
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let obj = v.as_object().ok_or("expected an object of vendors")?;
    let mut out = std::collections::BTreeMap::new();
    for (name, entry) in obj {
        let fields = entry
            .as_object()
            .ok_or(format!("`{name}` must be an object"))?;
        if let Some(k) = fields
            .keys()
            .find(|k| !["imports", "hosts", "identifiers"].contains(&k.as_str()))
        {
            return Err(format!("`{name}.{k}` is not a vendor key"));
        }
        let list = |k: &str| -> Result<Vec<String>, String> {
            fields
                .get(k)
                .and_then(Value::as_array)
                .and_then(|a| {
                    a.iter()
                        .map(|s| s.as_str().map(str::to_string))
                        .collect::<Option<Vec<_>>>()
                })
                .ok_or(format!("`{name}.{k}` must be a list of strings"))
        };
        out.insert(
            name.clone(),
            Vendor {
                imports: list("imports")?,
                hosts: list("hosts")?,
                identifiers: list("identifiers")?,
            },
        );
    }
    Ok(out)
}

fn strings(
    node: &PNode,
    key: &str,
    path: &str,
    file: FileId,
    diags: &mut Vec<Diagnostic>,
) -> Vec<String> {
    match node.get(key).map(|n| &n.val) {
        Some(PVal::Array(items)) if items.iter().all(|i| i.as_str().is_some()) => items
            .iter()
            .filter_map(|i| i.as_str().map(str::to_string))
            .collect(),
        _ => {
            diags.push(err(
                file,
                node.span,
                format!("`{path}` must be a list of strings"),
            ));
            Vec::new()
        }
    }
}

fn err(file: FileId, span: Span, msg: String) -> Diagnostic {
    Diagnostic::error(Code::BadConfig, msg, Label::new(file, span, "here"))
}
