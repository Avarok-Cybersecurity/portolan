//! Composite members, readiness, rules, binding coverage and cross-profile values: one edit per check makes exactly that check fire. Each mutation
//! asserts its edit applied, so a stale pattern cannot pass vacuously.

mod common;
use common::*;
use portolan_syntax::Code::*;

#[test]
fn p0310_composite_members() {
    let composite = edit(
        PRODUCTION,
        "adapter = \"s3\"",
        "adapter = \"replicated\"\nmembers = [\"s3\", \"local-disk\"]",
    );
    let composite = edit(
        &composite,
        "params = { region = \"eu-west-1\", bucket = \"shop-production-objects\" }\nsecrets = [\"S3_ACCESS_KEY\", \"S3_SECRET_KEY\"]\n",
        "",
    );
    expect(&composite, &[]);
    expect(
        &edit(&composite, "members = [\"s3\", \"local-disk\"]\n", ""),
        &[BadMembers],
    );
    expect(
        &edit(&composite, "\"local-disk\"]", "\"replicated\"]"),
        &[BadMembers],
    );
    expect(
        &edit(
            PRODUCTION,
            "adapter = \"s3\"",
            "adapter = \"s3\"\nmembers = [\"local-disk\"]",
        ),
        &[BadMembers],
    );
}

#[test]
fn p0311_readiness_is_recorded_or_provisional_and_unexpired() {
    expect(
        &edit(
            PRODUCTION,
            "expires = 2027-06-30 }\n\n[ports.payments]",
            "expires = 2026-12-01 }\n\n[ports.payments]",
        ),
        &[NotReady],
    );
    let no_record = edit(
        PRODUCTION,
        "readiness = { state = \"provisional\", expires = 2027-06-30 }\n\n[ports.payments]",
        "\n[ports.payments]",
    );
    expect(&no_record, &[NotReady]);
}

#[test]
fn p0312_profile_rules() {
    expect(
        &edit(
            PRODUCTION,
            "objective = 0.9999, window = \"30d\", indicator = \"checkout",
            "objective = 0.999, window = \"30d\", indicator = \"checkout",
        ),
        &[RuleViolated],
    );
    let no_slo = edit(
        PRODUCTION,
        "slo = { objective = 0.9999, window = \"30d\", indicator = \"checkout.success_ratio\" }\n",
        "",
    );
    expect(&no_slo, &[RuleViolated]);
    let (codes, text) = run(
        PRODUCTION,
        &edit(
            LOCAL,
            "adapter = \"fake\"",
            "adapter = \"stripe\"\nparams = { portal = \"p_local\" }\nsecrets = [\"STRIPE_SECRET_KEY\", \"STRIPE_WEBHOOK_SECRET\"]",
        ),
    );
    assert_eq!(codes, vec![RuleViolated], "{text}");
    assert!(
        text.contains(
            "the rule: environment.billing == false implies ports.payments.adapter in [fake]"
        ),
        "{text}"
    );
}

#[test]
fn p0313_every_port_is_bound() {
    let src = PRODUCTION
        .split("[ports.edge]")
        .next()
        .expect("the edge binding is last");
    expect(src, &[PortNotBound]);
}

#[test]
fn p0314_deployment_values_differ_between_profiles() {
    let (codes, text) = run(
        PRODUCTION,
        &edit(LOCAL, "apex = \"localhost\"", "apex = \"shop.example.com\""),
    );
    assert_eq!(codes, vec![ValueReused], "{text}");
}

#[test]
fn p0315_only_hideable_types_can_be_hidden() {
    expect(
        &edit(
            PRODUCTION,
            "client_ip = true",
            "client_ip = true, tenant_ref = true",
        ),
        &[UnknownHideable],
    );
}

#[test]
fn sharing_a_binding_requires_the_same_adapter() {
    expect(
        &edit(PRODUCTION, "shares = \"relay\"", "shares = \"payments\""),
        &[BadAdapter],
    );
    expect(
        &edit(
            PRODUCTION,
            "shares = \"relay\"",
            "shares = \"relay\"\nsecrets = [\"RELAY_SHARED_SECRET\"]",
        ),
        &[UnknownKey],
    );
}
