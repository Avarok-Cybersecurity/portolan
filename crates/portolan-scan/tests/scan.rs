//! Each rule fires where it should and stays silent where it should not; spans land on the text.

use portolan_scan::{Forbid, Modules, ScanConfig, Vendor, scan_file};
use portolan_syntax::{Code, FileId};

fn cfg() -> ScanConfig {
    let mut c = ScanConfig::default();
    c.vendors.insert(
        "aws".into(),
        Vendor {
            imports: vec!["aws_sdk_s3".into(), "@aws-sdk/".into()],
            hosts: vec!["amazonaws.com".into()],
            identifiers: vec![],
        },
    );
    c.vendors.insert(
        "stripe".into(),
        Vendor {
            imports: vec!["stripe".into()],
            hosts: vec!["api.stripe.com".into()],
            identifiers: vec!["Stripe".into()],
        },
    );
    c.forbid.push(Forbid {
        path: "std::fs".into(),
        allowed_in: vec!["crates/cli".into()],
    });
    c
}

fn modules() -> Modules {
    let mut m = Modules::default();
    m.by_vendor
        .insert("aws".into(), vec!["src/adapters/s3".into()]);
    m.by_vendor
        .insert("stripe".into(), vec!["web/adapters/stripe".into()]);
    m
}

/// (code, the source text its span covers)
fn scan(path: &str, src: &str) -> Vec<(Code, String)> {
    let deployment = vec!["shop-production-objects".to_string()];
    scan_file(FileId(0), path, src, &cfg(), &modules(), &deployment)
        .into_iter()
        .map(|f| {
            let s = f.diag.primary.span;
            (
                f.diag.code,
                src[s.start as usize..s.end as usize].to_string(),
            )
        })
        .collect()
}

fn codes(path: &str, src: &str) -> Vec<Code> {
    scan(path, src).into_iter().map(|(c, _)| c).collect()
}

#[test]
fn rust_vendor_imports_only_inside_the_vendor_adapter() {
    let src =
        "use aws_sdk_s3::{Client, config::Region};\nfn f() { let _ = aws_sdk_s3::Client::new; }\n";
    let found = scan("src/core/store.rs", src);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found.iter().all(|(c, _)| *c == Code::VendorOutsideAdapter));
    assert_eq!(found[0].1, "Client");
    assert_eq!(found[1].1, "config::Region");
    assert_eq!(found[2].1, "aws_sdk_s3::Client::new");
    assert!(codes("src/adapters/s3/lib.rs", src).is_empty());
    assert!(
        codes("src/adapters/s3x/lib.rs", src).len() == 3,
        "a sibling directory is not the module"
    );
}

#[test]
fn hosts_in_literals_and_macros_count_but_comments_and_tests_do_not() {
    let src = r#"
/// Talks to s3.amazonaws.com, which a doc comment may mention.
fn url() -> String { format!("https://{}.s3.amazonaws.com/", "b") }
#[cfg(test)]
mod tests { const U: &str = "https://s3.amazonaws.com"; use aws_sdk_s3::Client; }
#[test]
fn t() { let _ = "s3.amazonaws.com"; }
"#;
    assert_eq!(
        scan("src/core/url.rs", src),
        vec![(
            Code::VendorOutsideAdapter,
            "\"https://{}.s3.amazonaws.com/\"".into()
        )]
    );
}

#[test]
fn typescript_imports_requires_hosts_and_identifiers() {
    let src = r#"import Stripe from "stripe";
const s3 = await import("@aws-sdk/client-s3");
const legacy = require("stripe/lib/x");
export * from "@aws-sdk/types";
const host = `https://api.stripe.com/v1`;
"#;
    let found = codes("web/app/pay.ts", src);
    assert!(found.iter().all(|c| *c == Code::VendorOutsideAdapter));
    let texts: Vec<String> = scan("web/app/pay.ts", src)
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    for expected in [
        "Stripe",
        "\"stripe\"",
        "\"@aws-sdk/client-s3\"",
        "\"stripe/lib/x\"",
        "\"@aws-sdk/types\"",
        "https://api.stripe.com/v1",
    ] {
        assert!(
            texts.iter().any(|t| t == expected),
            "missing {expected} in {texts:?}"
        );
    }
    let only_stripe: Vec<_> = scan("web/adapters/stripe/index.ts", src)
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    assert_eq!(
        only_stripe.len(),
        2,
        "inside the stripe adapter only aws remains: {only_stripe:?}"
    );
    assert!(only_stripe.iter().all(|t| t.contains("aws")));
}

#[test]
fn tsx_and_jsx_parse() {
    assert!(
        codes(
            "web/app/a.tsx",
            "export const A = () => <div title=\"x\" />;\n"
        )
        .is_empty()
    );
    assert!(codes("web/app/a.jsx", "export const A = () => <div />;\n").is_empty());
}

#[test]
fn deployment_values_are_never_literals_even_in_adapters() {
    let src = "const BUCKET: &str = \"shop-production-objects\";\n";
    assert_eq!(
        scan("src/adapters/s3/lib.rs", src),
        vec![(
            Code::DeploymentLiteral,
            "\"shop-production-objects\"".into()
        )]
    );
    assert!(
        codes(
            "src/adapters/s3/lib.rs",
            "const B: &str = \"shop-production-objects-old\";\n"
        )
        .is_empty()
    );
}

#[test]
fn forbidden_paths_outside_their_allowed_directories() {
    let src = "use std::{fs, io};\nfn f() { let _ = std::fs::read(\"x\"); }\n";
    let found = scan("crates/core/src/lib.rs", src);
    assert_eq!(
        found
            .iter()
            .filter(|(c, _)| *c == Code::ForbiddenPath)
            .count(),
        2,
        "{found:?}"
    );
    assert!(codes("crates/cli/src/main.rs", src).is_empty());
    assert!(codes("crates/core/src/lib.rs", "use std::fmt;\n").is_empty());
}

#[test]
fn unparsable_sources_fail_closed() {
    assert_eq!(
        codes("src/core/x.rs", "fn broken( {\n"),
        vec![Code::UnparsedSource]
    );
    assert_eq!(
        codes("web/app/x.ts", "const = ;\n"),
        vec![Code::UnparsedSource]
    );
}

#[test]
fn a_plain_use_underlines_the_whole_path() {
    assert_eq!(
        scan("src/core/a.rs", "use aws_sdk_s3::types::Bucket;\n"),
        vec![(
            Code::VendorOutsideAdapter,
            "aws_sdk_s3::types::Bucket".into()
        )]
    );
}

#[test]
fn a_local_named_like_a_crate_is_not_an_import() {
    let src = "fn f(stripes: Vec<usize>, m: Vec<u8>) {\n    for stripe in stripes { let _ = m[stripe]; }\n}\nfn g() { let _ = ::stripe::Client::new; }\n";
    assert_eq!(
        scan("src/core/locks.rs", src),
        vec![(Code::VendorOutsideAdapter, "::stripe::Client::new".into())]
    );
}
