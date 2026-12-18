//! The example profiles pass; one edit per check makes exactly that check fire. Each mutation
//! asserts its edit applied, so a stale pattern cannot pass vacuously.

mod common;
use common::*;
use portolan_syntax::Code::*;

#[test]
fn the_example_profiles_pass() {
    let (codes, text) = run(PRODUCTION, LOCAL);
    assert!(codes.is_empty(), "{text}");
}

#[test]
fn p0301_toml_syntax() {
    expect(
        &edit(PRODUCTION, "billing = true", "billing = "),
        &[ProfileSyntax],
    );
}

#[test]
fn p0302_missing_keys_have_no_defaults() {
    expect(&edit(PRODUCTION, "indexed = true\n", ""), &[MissingKey]);
    expect(
        &edit(PRODUCTION, "criticality = \"degradable\"\n", ""),
        &[MissingKey],
    );
    expect(&edit(PRODUCTION, ", window = \"30d\"", ""), &[MissingKey]);
}

#[test]
fn p0303_unknown_keys_are_errors() {
    expect(
        &edit(
            PRODUCTION,
            "indexed = true",
            "indexed = true\nindexd = true",
        ),
        &[UnknownKey],
    );
    expect(
        &edit(
            PRODUCTION,
            "ssh_user = \"deploy\"",
            "ssh_user = \"deploy\", port = 22",
        ),
        &[UnknownKey],
    );
    expect(
        &edit(PRODUCTION, "[ports.edge]", "[ports.edges]"),
        &[UnknownKey, PortNotBound],
    );
}

#[test]
fn p0304_wrong_types() {
    expect(
        &edit(PRODUCTION, "billing = true", "billing = \"yes\""),
        &[WrongType],
    );
    expect(
        &edit(PRODUCTION, "profile = 1", "profile = 2"),
        &[WrongType],
    );
    expect(
        &edit(
            PRODUCTION,
            "criticality = \"optional\"",
            "criticality = \"vital\"",
        ),
        &[WrongType],
    );
}

#[test]
fn p0305_refinements() {
    expect(
        &edit(PRODUCTION, "relay2.shop.example.com", "Relay2_Shop"),
        &[RefinementViolated],
    );
}

#[test]
fn p0306_placeholders_and_shell_defaults() {
    expect(
        &edit(PRODUCTION, "\"portal_production_example\"", "\"CHANGE-ME\""),
        &[Placeholder],
    );
    expect(
        &edit(
            PRODUCTION,
            "\"portal_production_example\"",
            "\"${PORTAL:-x}\"",
        ),
        &[Placeholder],
    );
}

#[test]
fn p0307_adapters_implement_the_port() {
    expect(
        &edit(PRODUCTION, "adapter = \"s3\"", "adapter = \"fake\""),
        &[BadAdapter],
    );
}

#[test]
fn p0308_every_secret_named_once() {
    expect(
        &edit(
            PRODUCTION,
            "[\"S3_ACCESS_KEY\", \"S3_SECRET_KEY\"]",
            "[\"S3_ACCESS_KEY\"]",
        ),
        &[BadSecrets],
    );
    expect(
        &edit(
            PRODUCTION,
            "[\"RELAY_SHARED_SECRET\"]",
            "[\"RELAY_SHARED_SECRET\", \"RELAY_SHARED_SECRET\"]",
        ),
        &[BadSecrets],
    );
    expect(
        &edit(
            PRODUCTION,
            "[\"RELAY_SHARED_SECRET\"]",
            "[{ name = \"RELAY_SHARED_SECRET\", required = false }]",
        ),
        &[BadSecrets],
    );
}

#[test]
fn p0309_requirements_only_tighten() {
    expect(
        &edit(PRODUCTION, "timeout = \"10s\"", "timeout = \"60s\""),
        &[LoosenedRequirement],
    );
}
