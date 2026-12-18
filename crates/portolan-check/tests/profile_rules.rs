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

fn expect_local(local: &str, codes: &[portolan_syntax::Code]) {
    let (got, text) = run(PRODUCTION, local);
    assert_eq!(got, codes, "{text}");
}

#[test]
fn p0311_planned_adapters_are_bound_only_as_planned() {
    let planned = edit(
        LOCAL,
        "adapter = \"local-disk\"\ncriticality = \"critical\"\nparams = { root = \"./data/objects\" }",
        "adapter = \"minio\"\ncriticality = \"critical\"\nparams = { endpoint = \"minio.local\", bucket = \"shop\" }",
    );
    expect_local(&planned, &[NotReady]);
    let dated = edit(
        &planned,
        "indicator = \"operation.success_ratio\" }\nreadiness = { state = \"provisional\"",
        "indicator = \"operation.success_ratio\" }\nreadiness = { state = \"planned\"",
    );
    expect_local(&dated, &[]);
    expect_local(
        &edit(
            &dated,
            "state = \"planned\", expires = 2027-06-30",
            "state = \"planned\", expires = 2026-12-01",
        ),
        &[NotReady],
    );
    let built_as_planned = edit(
        PRODUCTION,
        "state = \"provisional\", expires = 2027-06-30 }\n\n[ports.payments]",
        "state = \"planned\", expires = 2027-06-30 }\n\n[ports.payments]",
    );
    expect(&built_as_planned, &[NotReady]);
}

#[test]
fn a_binding_may_share_a_composite_that_has_its_adapter_as_a_member() {
    let chain = edit(
        PRODUCTION,
        "adapter = \"vps-relay\"\ncriticality = \"degradable\"",
        "adapter = \"relay-chain\"\nmembers = [\"vps-relay\", \"managed-relay\"]\ncriticality = \"degradable\"",
    );
    let chain = edit(
        &chain,
        "secrets = [\"RELAY_SHARED_SECRET\"]",
        "secrets = [\"RELAY_SHARED_SECRET\", \"RELAY_API_TOKEN\"]",
    );
    expect(&chain, &[]);
    expect(
        &edit(
            &chain,
            "members = [\"vps-relay\", \"managed-relay\"]",
            "members = [\"managed-relay\"]",
        ),
        &[BadAdapter],
    );
}
