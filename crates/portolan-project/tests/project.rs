//! The whole `check` pipeline over the example project held in memory.

use portolan_check::CheckInputs;
use portolan_project::{MemTree, check, generate, load};
use portolan_syntax::Code::{self, *};
use std::collections::BTreeSet;

macro_rules! example {
    ($($p:literal),* $(,)?) => {
        MemTree::default() $(.with($p, include_str!(concat!("../../../examples/shop/", $p))))*
    };
}

fn shop() -> MemTree {
    example!(
        "portolan.toml",
        "ports/common.ports",
        "ports/storage.ports",
        "ports/payments.ports",
        "ports/relay.ports",
        "profiles/production.toml",
        "profiles/local.toml",
        "suites/object-store/cases.json",
        "suites/payments/cases.json",
        "suites/relay/cases.json",
        "suites/edge/cases.json",
        "gen/profile.schema.json",
    )
    .with("src/adapters/s3/lib.rs", "")
    .with("src/adapters/disk/lib.rs", "")
    .with("src/adapters/replicated/lib.rs", "")
    .with("src/adapters/vps/lib.rs", "")
    .with("src/adapters/managed_relay/lib.rs", "")
    .with("web/adapters/stripe/index.ts", "")
    .with("web/adapters/fake-payments/index.ts", "")
}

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
        "4 .ports files, 4 ports, 7 adapters, 8 operations, 2 profiles checked"
    );
}

#[test]
fn p0001_the_project_file_is_required_and_strict() {
    let mut t = shop();
    t.files.remove("portolan.toml");
    assert_eq!(codes(&t), vec![BadConfig]);
    let t = shop().with("portolan.toml", "[project]\nports = [\"ports\"]\nprofiles = [\"profiles\"]\nschema = \"gen/profile.schema.json\"\n");
    assert_eq!(codes(&t), vec![BadConfig]);
    let t = shop().with("portolan.toml", "[project]\nports = [\"ports\"]\nprofiles = [\"profiles\"]\nschema = \"gen/profile.schema.json\"\nmax_series_per_metric = 100\nextra = 1\n");
    assert_eq!(codes(&t), vec![BadConfig]);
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
