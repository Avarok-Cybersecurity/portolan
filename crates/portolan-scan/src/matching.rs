//! Whether one site breaks a rule.

use crate::site::{Site, SiteKind};
use crate::{Modules, ScanConfig};
use portolan_syntax::Code;

type Verdict = (Code, String, String, String);

pub fn judge(
    s: &Site,
    path: &str,
    cfg: &ScanConfig,
    modules: &Modules,
    deployment: &[String],
) -> Vec<Verdict> {
    let mut out = Vec::new();
    for (name, v) in &cfg.vendors {
        let home = modules
            .by_vendor
            .get(name)
            .map(Vec::as_slice)
            .unwrap_or_default();
        if home.iter().any(|m| under(path, m)) {
            continue;
        }
        let hit = match s.kind {
            SiteKind::Path => v.imports.iter().find(|i| path_matches(&s.text, i)),
            SiteKind::Str => v.hosts.iter().find(|h| mentions(&s.text, h)),
            SiteKind::Ident => v.identifiers.iter().find(|i| **i == s.text),
        };
        if let Some(hit) = hit {
            let hint = if home.is_empty() {
                format!(
                    "no adapter declares `vendor: {name}`; declare one and keep the vendor's code in its module"
                )
            } else {
                format!(
                    "move this into an adapter module that declares `vendor: {name}` ({})",
                    home.join(", ")
                )
            };
            out.push((
                Code::VendorOutsideAdapter,
                hit.clone(),
                format!("`{hit}` belongs to vendor `{name}`, outside its adapters"),
                hint,
            ));
        }
    }
    if s.kind == SiteKind::Str
        && let Some(v) = deployment.iter().find(|v| mentions(&s.text, v))
    {
        let msg = format!("`{v}` is a deployment value; code must read it from the profile");
        out.push((
            Code::DeploymentLiteral,
            v.clone(),
            msg,
            "pass it in through the adapter's params instead of writing it here".into(),
        ));
    }
    if s.kind == SiteKind::Path {
        for f in cfg.forbid.iter().filter(|f| path_matches(&s.text, &f.path)) {
            if !f.allowed_in.iter().any(|d| under(path, d)) {
                let msg = format!("`{}` is forbidden here", f.path);
                let hint = if f.allowed_in.is_empty() {
                    "it is forbidden everywhere".to_string()
                } else {
                    format!(
                        "only {} may use it; route the call through a trait implemented there",
                        f.allowed_in.join(", ")
                    )
                };
                out.push((Code::ForbiddenPath, f.path.clone(), msg, hint));
            }
        }
    }
    out
}

/// `path` is `dir` or inside it.
pub fn under(path: &str, dir: &str) -> bool {
    let dir = dir.trim_end_matches('/');
    path == dir
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// A module path names `entry` or something inside it.
fn path_matches(site: &str, entry: &str) -> bool {
    if entry.ends_with('/') {
        return site.starts_with(entry);
    }
    site == entry
        || site
            .strip_prefix(entry)
            .is_some_and(|rest| rest.starts_with("::") || rest.starts_with('/'))
}

/// `text` contains `needle` as a whole token: not glued to letters, digits, `_` or `-`.
fn mentions(text: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    let glued =
        |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    lower.match_indices(&needle).any(|(i, _)| {
        !glued(lower[..i].chars().next_back()) && !glued(lower[i + needle.len()..].chars().next())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_paths_match_on_boundaries() {
        assert!(path_matches("aws_sdk_s3::Client", "aws_sdk_s3"));
        assert!(!path_matches("aws_sdk_s3x::Client", "aws_sdk_s3"));
        assert!(path_matches("@aws-sdk/client-s3", "@aws-sdk/"));
        assert!(path_matches("stripe/lib/x", "stripe"));
        assert!(!path_matches("stripes", "stripe"));
    }

    #[test]
    fn hosts_match_as_whole_tokens_including_subdomains() {
        assert!(mentions(
            "https://s3.eu-west-1.amazonaws.com/x",
            "amazonaws.com"
        ));
        assert!(mentions("API.STRIPE.COM", "api.stripe.com"));
        assert!(!mentions("notamazonaws.com", "amazonaws.com"));
        assert!(!mentions("shop.example.com-old", "shop.example.com"));
    }

    #[test]
    fn directories_contain_their_files() {
        assert!(under("src/adapters/s3/lib.rs", "src/adapters/s3"));
        assert!(under("src/adapters/s3/lib.rs", "src/adapters/s3/"));
        assert!(!under("src/adapters/s3x/lib.rs", "src/adapters/s3"));
    }
}
