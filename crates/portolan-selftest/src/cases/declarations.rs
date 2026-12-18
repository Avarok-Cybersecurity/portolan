//! Project file, syntax and declaration codes (P00xx-P02xx).

use super::{C, Case, PAY, R, S, T};
use crate::corpus::Edit::Replace;
use portolan_syntax::Code::*;

pub const CASES: &[Case] = &[
    (
        BadConfig,
        &[Replace(T, "max_series_per_metric = 100\n", "")],
    ),
    (
        UnexpectedToken,
        &[Replace(
            C,
            "enum Direction { In, Out, }",
            "enum Direction { In, Out, } fn",
        )],
    ),
    (
        UnterminatedString,
        &[Replace(
            C,
            "@pattern(\"^[a-z0-9.-]+$\")",
            "@pattern(\"^[a-z0-9.-]+$)",
        )],
    ),
    (
        UnexpectedCharacter,
        &[Replace(
            C,
            "enum Direction { In, Out, }",
            "enum Direction { In, Out, } $",
        )],
    ),
    (
        MissingPackage,
        &[Replace(C, "package shop.common@1;\n", "")],
    ),
    (
        BadNumber,
        &[Replace(
            S,
            "max_object_bytes = 1073741824, consistency = strong, }\n}\n\n///",
            "max_object_bytes = 1_0x, consistency = strong, }\n}\n\n///",
        )],
    ),
    (
        UnclosedDelimiter,
        &[Replace(C, "in [fake];\n}\n", "in [fake];\n")],
    ),
    (
        UnclassifiedLeaf,
        &[Replace(C, "billing: bool @class(enum)", "billing: bool")],
    ),
    (
        UnknownType,
        &[Replace(C, "apex: Hostname,", "apex: Hostnam,")],
    ),
    (
        ErrorNotEnum,
        &[Replace(PAY, "-> Url ! PaymentError;", "-> Url ! Url;")],
    ),
    (
        BadAnnotation,
        &[Replace(PAY, "@timeout(10s)", "@timeout(soon)")],
    ),
    (
        UnknownParam,
        &[Replace(
            PAY,
            "@idempotent(by: account, plan)",
            "@idempotent(by: account, nope)",
        )],
    ),
    (
        ErrorVariantClass,
        &[Replace(PAY, "Declined @final,", "Declined,")],
    ),
    (
        BadMetricKind,
        &[Replace(
            S,
            "counter<By> { direction",
            "meter<By> { direction",
        )],
    ),
    (
        LabelNotEnum,
        &[Replace(
            S,
            "{ direction: Direction }",
            "{ direction: ETag }",
        )],
    ),
    (
        ClassNotAllowedInTelemetry,
        &[Replace(
            C,
            "@class(personal) @hideable;",
            "@class(personal);",
        )],
    ),
    (
        CardinalityOverBudget,
        &[Replace(
            T,
            "max_series_per_metric = 100",
            "max_series_per_metric = 3",
        )],
    ),
    (
        UnknownAttribute,
        &[Replace(
            S,
            "attrs [shop.object_store.key]",
            "attrs [shop.object_store.nothing]",
        )],
    ),
    (
        SpanNamesUnknownOp,
        &[Replace(
            S,
            "span port.object-store.put ",
            "span port.object-store.putt ",
        )],
    ),
    (BadProbe, &[Replace(S, "probe: head(", "probe: delete(")]),
    (
        MissingSuite,
        &[Replace(
            PAY,
            "  suite \"suites/payments\" { runner: \"cargo\", manifest: \"cases.json\" }\n",
            "",
        )],
    ),
    (
        MissingObserve,
        &[Replace(
            PAY,
            "  observe { span port.payments.checkout attrs [shop.account]; }\n",
            "",
        )],
    ),
    (
        BadSuite,
        &[Replace(
            PAY,
            "{ runner: \"cargo\", manifest: \"cases.json\" }",
            "{ runner: \"cargo\" }",
        )],
    ),
    (
        DuplicateDefinition,
        &[Replace(
            C,
            "enum Consistency",
            "enum Direction { Up, }\nenum Consistency",
        )],
    ),
    (
        UnknownPort,
        &[Replace(
            PAY,
            "adapter fake implements payments@1",
            "adapter fake implements payments@2",
        )],
    ),
    (
        AdapterMissingEntry,
        &[Replace(
            PAY,
            "module: \"web/adapters/fake-payments\"; vendor: none;",
            "module: \"web/adapters/fake-payments\";",
        )],
    ),
    (
        BadFact,
        &[Replace(
            R,
            "max_datagram_bytes = 1200,",
            "max_datagram_bytes = 1200, colour = 1,",
        )],
    ),
    (
        SecretNotSecretClass,
        &[Replace(
            R,
            "RELAY_API_TOKEN @class(secret)",
            "RELAY_API_TOKEN @class(id)",
        )],
    ),
    (
        UnknownImport,
        &[Replace(
            R,
            "{ClientIp, Hostname}",
            "{ClientIp, Hostname, Nope}",
        )],
    ),
    (
        BadRulePath,
        &[Replace(
            C,
            "environment.billing == false implies",
            "enviroment.billing == false implies",
        )],
    ),
    (
        BadPattern,
        &[Replace(
            S,
            "@pattern(\"^[A-Za-z0-9/_.-]+$\")",
            "@pattern(\"([\")",
        )],
    ),
    (
        DuplicateEntry,
        &[Replace(
            C,
            "  indexed: bool @class(enum),\n",
            "  indexed: bool @class(enum),\n  indexed: bool @class(enum),\n",
        )],
    ),
];
