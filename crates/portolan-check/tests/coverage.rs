//! Coverage: every port has an adapter, every adapter's module exists, and suite manifests match
//! the declared requirements exactly.

use portolan_check::{Observed, check_coverage, manifest_path};
use portolan_model::{Model, ModelOptions, build};
use portolan_syntax::Code::{self, *};
use portolan_syntax::{SourceMap, parse};

const PORTS: &[(&str, &str)] = &[
    (
        "common.ports",
        include_str!("../../../examples/shop/ports/common.ports"),
    ),
    (
        "storage.ports",
        include_str!("../../../examples/shop/ports/storage.ports"),
    ),
    (
        "payments.ports",
        include_str!("../../../examples/shop/ports/payments.ports"),
    ),
    (
        "relay.ports",
        include_str!("../../../examples/shop/ports/relay.ports"),
    ),
];
const MANIFESTS: &[(&str, &str)] = &[
    (
        "suites/object-store/cases.json",
        include_str!("../../../examples/shop/suites/object-store/cases.json"),
    ),
    (
        "suites/payments/cases.json",
        include_str!("../../../examples/shop/suites/payments/cases.json"),
    ),
    (
        "suites/relay/cases.json",
        include_str!("../../../examples/shop/suites/relay/cases.json"),
    ),
    (
        "suites/edge/cases.json",
        include_str!("../../../examples/shop/suites/edge/cases.json"),
    ),
];

fn model(extra: &str) -> Model {
    let mut map = SourceMap::default();
    let mut files = Vec::new();
    for (name, src) in PORTS.iter().copied().chain([("extra.ports", extra)]) {
        let id = map.add(name, src);
        files.push((id, parse(src, id).file));
    }
    let (m, diags) = build(
        &map,
        &files,
        &ModelOptions {
            max_series_per_metric: 100,
        },
    );
    assert!(diags.is_empty(), "{diags:?}");
    m
}

fn observed(m: &Model) -> Observed {
    Observed {
        manifests: MANIFESTS
            .iter()
            .map(|(p, t)| (p.to_string(), t.to_string()))
            .collect(),
        existing_paths: m.adapters.values().map(|a| a.module.clone()).collect(),
    }
}

fn codes(m: &Model, o: &Observed) -> Vec<Code> {
    check_coverage(m, o).iter().map(|d| d.code).collect()
}

#[test]
fn the_example_is_fully_covered() {
    let m = model("package t@1;");
    assert_eq!(
        manifest_path(&m.ports["edge"]).as_deref(),
        Some("suites/edge/cases.json")
    );
    assert_eq!(codes(&m, &observed(&m)), vec![]);
}

#[test]
fn p0601_a_port_without_adapters() {
    let m = model(
        "package t@1;\nport lonely@1 { observe { } suite \"suites/relay\" { runner: \"x\", manifest: \"cases.json\" } }\n",
    );
    assert_eq!(
        codes(&m, &observed(&m)),
        vec![PortWithoutAdapter, UnbackedCase]
    );
}

#[test]
fn p0602_manifests_exist_and_parse() {
    let m = model("package t@1;");
    let mut o = observed(&m);
    o.manifests.remove("suites/relay/cases.json");
    assert_eq!(codes(&m, &o), vec![BadManifest]);
    o.manifests
        .insert("suites/relay/cases.json".into(), "{\"cases\": 3}".into());
    assert_eq!(codes(&m, &o), vec![BadManifest]);
}

#[test]
fn p0603_p0604_requirements_and_cases_match_both_ways() {
    let m = model("package t@1;");
    let mut o = observed(&m);
    o.manifests
        .insert("suites/relay/cases.json".into(), "{\"cases\": []}".into());
    assert_eq!(codes(&m, &o), vec![MissingCase]);
    o.manifests.insert(
        "suites/relay/cases.json".into(),
        "{\"cases\": [\"mint.timeout\", {\"id\": \"mint.cached\"}]}".into(),
    );
    assert_eq!(codes(&m, &o), vec![UnbackedCase]);
}

#[test]
fn p0605_adapter_modules_exist() {
    let m = model("package t@1;");
    let mut o = observed(&m);
    o.existing_paths.remove("src/adapters/disk");
    assert_eq!(codes(&m, &o), vec![MissingModule]);
}
