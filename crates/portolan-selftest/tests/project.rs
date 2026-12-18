//! The whole `check` pipeline over the example project held in memory.

use portolan_check::CheckInputs;
use portolan_project::{MemTree, check, generate, load};
use portolan_syntax::Code::{self, *};
use std::collections::BTreeSet;

use portolan_selftest::corpus::shop;

fn codes(tree: &MemTree) -> Vec<Code> {
    let inputs = CheckInputs {
        today: "2026-12-18".into(),
        ready: BTreeSet::new(),
    };
    check(tree, &inputs).diags.iter().map(|d| d.code).collect()
}

#[test]
fn the_example_project_checks_clean_and_counts_what_it_saw() {
    let inputs = CheckInputs {
        today: "2026-12-18".into(),
        ready: BTreeSet::new(),
    };
    let r = check(&shop(), &inputs);
    assert!(r.diags.is_empty(), "{:?}", r.diags);
    assert_eq!(
        r.summary,
        "4 .ports files, 4 ports, 7 adapters, 8 operations, 2 profiles, 8 sources checked"
    );
}

/// The example's portolan.toml with one edit, which must apply.
fn config(from: &str, to: &str) -> MemTree {
    let text = shop().files["portolan.toml"].clone();
    assert!(text.contains(from), "the edit `{from}` no longer applies");
    shop().with("portolan.toml", &text.replacen(from, to, 1))
}

#[test]
fn p0001_the_project_file_is_required_and_strict() {
    let mut t = shop();
    t.files.remove("portolan.toml");
    assert_eq!(codes(&t), vec![BadConfig]);
    let one_each = [
        ("max_series_per_metric = 100\n", ""),
        (
            "schema = \"gen/profile.schema.json\"",
            "schema = \"gen/profile.schema.json\"\nextra = 1",
        ),
        ("[scan]\n", "[scan]\nmode = \"strict\"\n"),
        ("baseline = \".portolan/baseline.json\"\n", ""),
        (
            "forbid = [{ path = \"std::process\", allowed_in = [] }]",
            "forbid = [{ path = \"std::process\" }]",
        ),
        ("identifiers = [\"Stripe\"]", "identifiers = \"Stripe\""),
        (
            "[scan.vendors.relaycorp]",
            "[scan.vendors.relaycorp]\nurls = []",
        ),
        (
            "[scan.vendors.relaycorp]\nimports = [\"relaycorp_client\"]\nhosts = [\"api.relaycorp.example\"]\nidentifiers = []\n",
            "",
        ),
        ("# Vendor names", "[deploy]\n# Vendor names"),
    ];
    for (from, to) in one_each {
        assert_eq!(
            codes(&config(from, to)),
            vec![BadConfig],
            "`{from}` -> `{to}`"
        );
    }
    let mut t = shop();
    t.files.insert(".portolan/baseline.json".into(), "{\"version\": 1, \"entries\": [{\"code\":\"P0405\",\"count\":1,\"file\":\"a.rs\",\"value\":\"\"}]}".into());
    assert_eq!(
        codes(&t),
        vec![BadConfig],
        "unparsable files can never be baselined"
    );
}

#[test]
fn p0501_generated_files_must_be_current() {
    let t = shop().with("gen/profile.schema.json", "{}\n");
    assert_eq!(codes(&t), vec![OutputDrift]);
    let mut t = shop();
    t.files.remove("gen/profile.schema.json");
    assert_eq!(codes(&t), vec![OutputDrift]);
    let l = load(&shop()).expect("loads");
    assert_eq!(generate(&l)[0].0, "gen/profile.schema.json");
}
