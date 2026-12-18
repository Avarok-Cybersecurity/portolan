// Shared by the profile test binaries; each uses a subset.
#![allow(dead_code)]

use portolan_check::{CheckInputs, check_profiles};
use portolan_model::{ModelOptions, build};
use portolan_syntax::Code;
use portolan_syntax::{SourceMap, parse, render};
use std::collections::BTreeSet;

const PORTS: &[(&str, &str)] = &[
    (
        "common.ports",
        include_str!("../../../../examples/shop/ports/common.ports"),
    ),
    (
        "storage.ports",
        include_str!("../../../../examples/shop/ports/storage.ports"),
    ),
    (
        "payments.ports",
        include_str!("../../../../examples/shop/ports/payments.ports"),
    ),
    (
        "relay.ports",
        include_str!("../../../../examples/shop/ports/relay.ports"),
    ),
];
pub const PRODUCTION: &str = include_str!("../../../../examples/shop/profiles/production.toml");
pub const LOCAL: &str = include_str!("../../../../examples/shop/profiles/local.toml");

pub fn run(production: &str, local: &str) -> (Vec<Code>, String) {
    let mut map = SourceMap::default();
    let mut files = Vec::new();
    for (name, src) in PORTS {
        let id = map.add(*name, *src);
        files.push((id, parse(src, id).file));
    }
    let (model, diags) = build(
        &map,
        &files,
        &ModelOptions {
            max_series_per_metric: 100,
        },
    );
    assert!(diags.is_empty());
    let p = map.add("production.toml", production);
    let l = map.add("local.toml", local);
    // A fixed date keeps the readiness expiry deterministic.
    let inputs = CheckInputs {
        today: "2026-12-18".into(),
        ready: BTreeSet::new(),
    };
    let diags = check_profiles(&model, &map, &[p, l], &inputs);
    let text = diags.iter().map(|d| render::to_text(&map, d)).collect();
    (diags.iter().map(|d| d.code).collect(), text)
}

pub fn edit(src: &str, from: &str, to: &str) -> String {
    assert!(src.contains(from), "the edit `{from}` no longer applies");
    src.replacen(from, to, 1)
}

pub fn expect(production: &str, codes: &[Code]) {
    let (got, text) = run(production, LOCAL);
    assert_eq!(got, codes, "{text}");
}
