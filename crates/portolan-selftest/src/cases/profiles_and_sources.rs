//! Profile, scan, output and coverage codes (P03xx-P06xx).

use super::{Case, EDGE, LEAK, PR, R, T};
use crate::corpus::Edit::{Put, Remove, Replace};
use portolan_syntax::Code::*;

pub const CASES: &[Case] = &[
    (
        ProfileSyntax,
        &[Replace(PR, "billing = true", "billing = ")],
    ),
    (MissingKey, &[Replace(PR, "indexed = true\n", "")]),
    (
        UnknownKey,
        &[Replace(
            PR,
            "indexed = true",
            "indexed = true\nindexd = true",
        )],
    ),
    (
        WrongType,
        &[Replace(PR, "billing = true", "billing = \"yes\"")],
    ),
    (
        RefinementViolated,
        &[Replace(PR, "relay2.shop.example.com", "Relay2_Shop")],
    ),
    (
        Placeholder,
        &[Replace(
            PR,
            "\"portal_production_example\"",
            "\"CHANGE-ME\"",
        )],
    ),
    (
        BadAdapter,
        &[Replace(PR, "adapter = \"s3\"", "adapter = \"fake\"")],
    ),
    (
        BadSecrets,
        &[Replace(
            PR,
            "[\"S3_ACCESS_KEY\", \"S3_SECRET_KEY\"]",
            "[\"S3_ACCESS_KEY\"]",
        )],
    ),
    (
        LoosenedRequirement,
        &[Replace(PR, "timeout = \"10s\"", "timeout = \"60s\"")],
    ),
    (
        BadMembers,
        &[Replace(
            PR,
            "adapter = \"s3\"",
            "adapter = \"s3\"\nmembers = [\"local-disk\"]",
        )],
    ),
    (
        NotReady,
        &[Replace(
            PR,
            "expires = 2027-06-30 }\n\n[ports.payments]",
            "expires = 2026-12-01 }\n\n[ports.payments]",
        )],
    ),
    (
        RuleViolated,
        &[Replace(
            PR,
            "objective = 0.9999, window = \"30d\", indicator = \"checkout",
            "objective = 0.999, window = \"30d\", indicator = \"checkout",
        )],
    ),
    (
        PortNotBound,
        &[Replace(
            PR,
            "[ports.edge]\nadapter = \"vps-relay\"\nshares = \"relay\"\ncriticality = \"optional\"\nreadiness = { state = \"provisional\", expires = 2027-06-30 }\n",
            "",
        )],
    ),
    (
        ValueReused,
        &[Replace(
            PR,
            "apex = \"shop.example.com\"",
            "apex = \"localhost\"",
        )],
    ),
    (
        UnknownHideable,
        &[Replace(
            PR,
            "client_ip = true",
            "client_ip = true, tenant_ref = true",
        )],
    ),
    (
        VendorOutsideAdapter,
        &[Put(LEAK, "use aws_sdk_s3::Client;\n")],
    ),
    (
        DeploymentLiteral,
        &[Put(LEAK, "const B: &str = \"shop-production-objects\";\n")],
    ),
    (
        ForbiddenPath,
        &[Put(LEAK, "fn f() { std::process::exit(1) }\n")],
    ),
    (
        StaleBaseline,
        &[Put(
            ".portolan/baseline.json",
            "{\n  \"version\": 1,\n  \"entries\": [\n    {\"code\":\"P0401\",\"count\":1,\"file\":\"src/core.rs\",\"value\":\"aws_sdk_s3\"}\n  ]\n}\n",
        )],
    ),
    (UnparsedSource, &[Put(LEAK, "fn broken( {\n")]),
    (
        OutputDrift,
        &[Replace(
            "gen/profile.schema.json",
            "\"title\": \"portolan profile\"",
            "\"title\": \"edited\"",
        )],
    ),
    (
        BadRenderSpec,
        &[Replace(
            T,
            "\"environment.apex\"\n\"services",
            "\"environment.apexx\"\n\"services",
        )],
    ),
    (
        ShellDefault,
        &[Replace(
            R,
            "\"wss://*.{environment.apex}\"",
            "\"wss://${RELAY_HOST:-relay.local}\"",
        )],
    ),
    (
        PortWithoutAdapter,
        &[Put(
            "ports/audit.ports",
            "package shop.audit@1;\n\nport audit@1 {\n  observe { }\n  suite \"suites/audit\" { runner: \"cargo\", manifest: \"cases.json\" }\n}\n",
        )],
    ),
    (BadManifest, &[Put(EDGE, "not json")]),
    (MissingCase, &[Replace(EDGE, "\"assign.timeout\", ", "")]),
    (
        UnbackedCase,
        &[Replace(
            EDGE,
            "\"assign.timeout\", ",
            "\"assign.timeout\", \"assign.extra\", ",
        )],
    ),
    (MissingModule, &[Remove("src/adapters/vps/lib.rs")]),
];
