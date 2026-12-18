// Shared by several test binaries; each one uses a subset of these helpers.
#![allow(dead_code)]

use portolan_model::{Model, ModelOptions, build};
use portolan_syntax::{Code, Diagnostic, SourceMap, parse, render};

pub const SHOP: &[(&str, &str)] = &[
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

/// A budget large enough for the example, stated explicitly as the tool requires.
pub const OPTS: ModelOptions = ModelOptions {
    max_series_per_metric: 100,
};

pub fn model(files: &[(&str, &str)]) -> (Model, Vec<Diagnostic>, SourceMap) {
    let mut map = SourceMap::default();
    let mut parsed = Vec::new();
    let mut diags = Vec::new();
    for (name, src) in files {
        let id = map.add(*name, *src);
        let p = parse(src, id);
        diags.extend(p.diagnostics);
        parsed.push((id, p.file));
    }
    let (m, more) = build(&map, &parsed, &OPTS);
    diags.extend(more);
    (m, diags, map)
}

pub fn show(map: &SourceMap, diags: &[Diagnostic]) -> String {
    diags.iter().map(|d| render::to_text(map, d)).collect()
}

/// The codes reported for one extra file added to the valid example.
pub fn codes_with(extra: &str) -> Vec<Code> {
    let mut files = SHOP.to_vec();
    files.push(("extra.ports", extra));
    let (_, diags, _) = model(&files);
    diags.iter().map(|d| d.code).collect()
}
