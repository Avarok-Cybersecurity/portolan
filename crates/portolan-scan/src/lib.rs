//! The source scanner: vendor names only inside the adapters that declare the vendor, no
//! deployment value as a literal, no forbidden module path outside its allowed directories.
//! Pure: it receives file contents, never paths to open.

pub mod glob;
mod loopback;
pub use loopback::is_loopback;
mod js;
mod matching;
mod rust;
mod site;

pub use site::{Site, SiteKind, Unparsed};

use portolan_syntax::{Code, Diagnostic, FileId, Label};
use std::collections::BTreeMap;

/// How a vendor is recognised in code.
#[derive(Debug, Clone, Default)]
pub struct Vendor {
    /// Module paths: Rust crate paths (`aws_sdk_s3`) and package specifiers (`@aws-sdk/`).
    pub imports: Vec<String>,
    /// Host names; a string literal mentioning one (or a subdomain) is the vendor's.
    pub hosts: Vec<String>,
    /// Identifiers only the vendor's SDK defines (`Stripe`).
    pub identifiers: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Forbid {
    pub path: String,
    /// Directories (relative to the project root) allowed to use it.
    pub allowed_in: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ScanConfig {
    pub vendors: BTreeMap<String, Vendor>,
    pub forbid: Vec<Forbid>,
}

/// Which directories hold the adapter modules for each vendor.
#[derive(Debug, Clone, Default)]
pub struct Modules {
    pub by_vendor: BTreeMap<String, Vec<String>>,
}

/// One finding; `value` groups findings for the baseline.
#[derive(Debug, Clone)]
pub struct Finding {
    pub diag: Diagnostic,
    pub path: String,
    pub value: String,
}

pub fn is_source(path: &str) -> bool {
    [
        ".rs", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".mts", ".cts",
    ]
    .iter()
    .any(|e| path.ends_with(e))
}

/// Scans one file. `deployment` holds every deployment value the profiles state.
pub fn scan_file(
    file: FileId,
    path: &str,
    src: &str,
    cfg: &ScanConfig,
    modules: &Modules,
    deployment: &[String],
) -> Vec<Finding> {
    let parsed = if path.ends_with(".rs") {
        rust::sites(src)
    } else {
        js::sites(path, src)
    };
    let sites = match parsed {
        Ok(s) => s,
        Err(u) => {
            let d = Diagnostic::error(
                Code::UnparsedSource,
                format!("`{path}` does not parse: {}", u.message),
                Label::new(file, u.span, "here"),
            )
            .with_hint(
                "fix the syntax error; a file that cannot be read cannot be checked, so it fails",
            );
            return vec![Finding {
                diag: d,
                path: path.to_string(),
                value: String::new(),
            }];
        }
    };
    let mut out = Vec::new();
    for s in &sites {
        for (code, value, msg, hint) in matching::judge(s, path, cfg, modules, deployment) {
            let d = Diagnostic::error(code, msg, Label::new(file, s.span, "here")).with_hint(hint);
            out.push(Finding {
                diag: d,
                path: path.to_string(),
                value,
            });
        }
    }
    dedup(out)
}

/// One finding per (span, code, value), in source order.
fn dedup(mut v: Vec<Finding>) -> Vec<Finding> {
    let key = |f: &Finding| {
        (
            f.diag.primary.span.start,
            f.diag.primary.span.end,
            f.diag.code,
            f.value.clone(),
        )
    };
    v.sort_by_key(key);
    v.dedup_by(|a, b| key(a) == key(b));
    v
}
