//! Rendering over the example: outputs are current, drift is reported at the declaration, keys
//! mode touches only owned keys, and nothing falls back to a shell default.

use portolan_project::{MemTree, load, render};
use portolan_selftest::corpus::shop;
use portolan_syntax::Code;

fn edit(tree: &MemTree, file: &str, from: &str, to: &str) -> MemTree {
    let text = &tree.files[file];
    assert!(
        text.contains(from),
        "the edit `{from}` no longer applies to {file}"
    );
    tree.clone().with(file, &text.replacen(from, to, 1))
}

/// (code, line of portolan.toml the diagnostic points at)
fn drift(tree: &MemTree) -> Vec<(Code, String)> {
    let l = load(tree).expect("loads");
    render::drift(tree, &l)
        .into_iter()
        .map(|d| {
            let f = l.map.get(d.primary.file);
            let (line, _) = f.line_col(d.primary.span.start as usize);
            (d.code, f.line(line).trim().to_string())
        })
        .collect()
}

#[test]
fn committed_outputs_are_current_and_rendering_is_idempotent() {
    let t = shop();
    assert_eq!(drift(&t), vec![]);
    let l = load(&t).expect("loads");
    for (path, text) in render::outputs(&t, &l).expect("renders") {
        assert_eq!(t.files[&path], text, "{path}");
    }
}

#[test]
fn a_hand_edited_owned_key_is_reported_at_its_mapping() {
    let t = edit(
        &shop(),
        "deploy/wrangler.toml",
        "STORAGE_BUCKET = \"shop-production-objects\"",
        "STORAGE_BUCKET = \"edited\"",
    );
    assert_eq!(
        drift(&t),
        vec![(
            Code::OutputDrift,
            "\"env.production.vars.STORAGE_BUCKET\" = \"ports.object-store.params.bucket\"".into()
        )]
    );
}

#[test]
fn keys_mode_leaves_everything_it_does_not_own() {
    let t = edit(
        &shop(),
        "deploy/wrangler.toml",
        "compatibility_date = \"2026-12-01\"",
        "compatibility_date = \"2027-01-01\" # by hand",
    );
    assert_eq!(drift(&t), vec![]);
    let t = edit(
        &t,
        "deploy/wrangler.toml",
        "STORAGE_BUCKET = \"shop-production-objects\"",
        "STORAGE_BUCKET = \"stale\"",
    );
    let l = load(&t).expect("loads");
    let out = render::outputs(&t, &l).expect("renders");
    let wrangler = &out
        .iter()
        .find(|(p, _)| p == "deploy/wrangler.toml")
        .expect("rendered")
        .1;
    assert!(
        wrangler.contains("compatibility_date = \"2027-01-01\" # by hand"),
        "{wrangler}"
    );
    assert!(
        wrangler.contains("APEX = \"shop.example.com\" # rendered: environment.apex"),
        "{wrangler}"
    );
    assert!(
        wrangler.contains("# The bucket is the profile's: rename it there.\nSTORAGE_BUCKET = \"shop-production-objects\""),
        "a comment above a re-rendered key survives: {wrangler}"
    );
}

#[test]
fn whole_files_drift_at_their_file_entry() {
    let t = edit(
        &shop(),
        "deploy/compose.production.yaml",
        "RELAY_SSH_USER: \"deploy\"",
        "RELAY_SSH_USER: \"root\"",
    );
    assert_eq!(
        drift(&t),
        vec![(
            Code::OutputDrift,
            "file = \"deploy/compose.production.yaml\"".into()
        )]
    );
    let mut t = shop();
    t.files.remove("deploy/production.json");
    assert_eq!(
        drift(&t),
        vec![(
            Code::OutputDrift,
            "file = \"deploy/production.json\"".into()
        )]
    );
}

#[test]
fn a_profile_change_reaches_every_output_that_uses_it() {
    let t = edit(
        &shop(),
        "profiles/production.toml",
        "apex = \"shop.example.com\"",
        "apex = \"shop.example.org\"",
    );
    let lines: Vec<String> = drift(&t).into_iter().map(|(_, l)| l).collect();
    assert_eq!(
        lines,
        vec![
            "file = \"deploy/production.json\"".to_string(),
            "file = \"deploy/compose.production.yaml\"".into(),
            "\"env.production.vars.APEX\" = \"environment.apex\"".into(),
            "\"env.production.vars.CSP_CONNECT\" = \"union(provides.csp_connect)\"".into(),
            "\"env.production.vars.PUBLIC_ORIGIN\" = 'format(\"https://{environment.apex}\")'"
                .into(),
        ]
    );
}

#[test]
fn bad_specs_are_refused() {
    let t = edit(
        &shop(),
        "portolan.toml",
        "file = \"deploy/production.json\"\nformat = \"json\"\nmode = \"file\"",
        "file = \"deploy/production.json\"\nformat = \"json\"\nmode = \"keys\"",
    );
    assert_eq!(
        drift(&t).into_iter().map(|(c, _)| c).collect::<Vec<_>>(),
        vec![Code::BadRenderSpec]
    );
    let t = edit(
        &shop(),
        "portolan.toml",
        "profile = \"production\"\nfile = \"deploy/wrangler.toml\"",
        "profile = \"staging\"\nfile = \"deploy/wrangler.toml\"",
    );
    assert_eq!(
        drift(&t).into_iter().map(|(c, _)| c).collect::<Vec<_>>(),
        vec![Code::BadRenderSpec]
    );
    let t = edit(
        &shop(),
        "portolan.toml",
        "'union(provides.csp_connect, \" \")'",
        "'union(csp_connect)'",
    );
    assert_eq!(
        drift(&t).into_iter().map(|(c, _)| c).collect::<Vec<_>>(),
        vec![Code::BadRenderSpec]
    );
}

#[test]
fn string_sources_render_text_and_follow_the_profile() {
    let file = shop().files["deploy/wrangler.toml"].clone();
    for line in [
        "PUBLIC_ORIGIN = \"https://shop.example.com\"",
        "INDEXED = \"true\"",
        "RELAY_HOSTS = \"relay1.shop.example.com,relay2.shop.example.com\"",
    ] {
        assert!(file.contains(line), "{line}");
    }
    for (from, to) in [
        (
            "'join(ports.relay.params.hosts, \",\")'",
            "'join(ports.relay.params, \",\")'",
        ),
        ("\"text(environment.indexed)\"", "\"text(privacy.hide)\""),
        (
            "'format(\"https://{environment.apex}\")'",
            "'format(\"https://{environment.nothing}\")'",
        ),
        ("\"json(privacy.hide)\"", "\"json(privacy.hide\""),
    ] {
        let t = edit(&shop(), "portolan.toml", from, to);
        assert_eq!(
            drift(&t).into_iter().map(|(c, _)| c).collect::<Vec<_>>(),
            vec![Code::BadRenderSpec],
            "{to}"
        );
    }
}
