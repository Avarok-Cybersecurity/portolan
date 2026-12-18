//! One failing declaration per check, asserting exactly that check fires (and nothing else).
//! Together with `shop.rs` (the passing case) these are the checks' negative controls.

mod common;
use common::codes_with;
use portolan_syntax::Code::{self, *};

/// A port with everything a port must have, around `body`.
fn port(body: &str) -> String {
    format!(
        "package t@1;\nport p@1 {{\n{body}\n  observe {{ }}\n  suite \"s\" {{ runner: \"cargo\", manifest: \"c.json\" }}\n}}\n"
    )
}

fn assert_only(src: &str, code: Code) {
    assert_eq!(codes_with(src), vec![code], "source:\n{src}");
}

#[test]
fn p0201_unclassified_leaf() {
    assert_only("package t@1;\nrecord R { size: u64, }\n", UnclassifiedLeaf);
    assert_only(&port("  fn f(x: string);"), UnclassifiedLeaf);
}

#[test]
fn p0202_unknown_type() {
    assert_only("package t@1;\nrecord R { a: Missing, }\n", UnknownType);
    assert_only(
        "package t@1;\nrecord R { a: list<u8, u8> @class(count), }\n",
        UnknownType,
    );
}

#[test]
fn p0203_error_type_must_be_an_enum() {
    let src = port("  fn f() ! R;") + "record R { a: u8 @class(count), }\n";
    assert_only(&src, ErrorNotEnum);
}

#[test]
fn p0204_bad_annotations() {
    assert_only(
        "package t@1;\nrecord R { a: u8 @class(count) @frobnicate, }\n",
        BadAnnotation,
    );
    assert_only(
        "package t@1;\nrecord R { a: u8 @class(spicy), }\n",
        BadAnnotation,
    );
    assert_only(&port("  @timeout(soon) fn f();"), BadAnnotation);
}

#[test]
fn p0205_requirements_name_real_parameters() {
    assert_only(
        &port("  @idempotent(by: nope) fn f(a: u8 @class(count));"),
        UnknownParam,
    );
}

#[test]
fn p0206_error_variants_say_how_to_treat_them() {
    let src = port("  fn f() ! E;") + "enum E { A, B @final, C @final @retryable, }\n";
    assert_eq!(codes_with(&src), vec![ErrorVariantClass, ErrorVariantClass]);
}

#[test]
fn p0207_metric_kinds() {
    assert_only(
        "package t@1;\nport p@1 { observe { metric a.b: meter<s>; } suite \"s\" { runner: \"x\", manifest: \"y\" } }\n",
        BadMetricKind,
    );
}

#[test]
fn p0208_labels_are_enums() {
    assert_only(
        "package t@1;\ntype N = u64 @class(count);\nport p@1 { observe { metric a.b: counter<s> { n: N }; } suite \"s\" { runner: \"x\", manifest: \"y\" } }\n",
        LabelNotEnum,
    );
}

#[test]
fn p0209_content_and_unhideable_personal_values_stay_out_of_telemetry() {
    let src = "package t@1;\ntype Name = string @class(personal);\nport p@1 {\n  fn f(name: Name);\n  observe { span port.p.f attrs [x.name]; }\n  suite \"s\" { runner: \"x\", manifest: \"y\" }\n}\n";
    assert_only(src, ClassNotAllowedInTelemetry);
    let src = "package t@1;\nport p@1 {\n  fn f(body: bytes @class(content));\n  observe { span port.p.f attrs [x.body]; }\n  suite \"s\" { runner: \"x\", manifest: \"y\" }\n}\n";
    assert_only(src, ClassNotAllowedInTelemetry);
    let src = "package t@1;\ntype Name = string @class(personal);\nport p@1 {\n  observe { metric a.b: counter<s> { n: Name }; }\n  suite \"s\" { runner: \"x\", manifest: \"y\" }\n}\n";
    assert_only(src, ClassNotAllowedInTelemetry);
}

#[test]
fn p0209_hideable_personal_values_are_allowed_in_spans() {
    let src = "package t@1;\ntype Name = string @class(personal) @hideable;\nport p@1 {\n  fn f(name: Name);\n  observe { span port.p.f attrs [x.name]; }\n  suite \"s\" { runner: \"x\", manifest: \"y\" }\n}\n";
    assert_eq!(codes_with(src), vec![]);
}

#[test]
fn p0210_cardinality_budget() {
    let src = "package t@1;\nenum A { A0, A1, A2, A3, A4, A5, A6, A7, A8, A9, }\nenum B { B0, B1, B2, B3, B4, B5, B6, B7, B8, B9, B10, }\nport p@1 { observe { metric a.b: counter<s> { a: A, b: B }; } suite \"s\" { runner: \"x\", manifest: \"y\" } }\n";
    assert_only(src, CardinalityOverBudget);
}

#[test]
fn p0211_attributes_name_declared_fields() {
    assert_only(
        &port("  fn f();\n  observe { span port.p.f attrs [x.nothing]; }")
            .replace("  observe { }\n", ""),
        UnknownAttribute,
    );
}

#[test]
fn p0212_operation_spans_name_real_operations() {
    assert_only(
        &port("  fn f();").replace("observe { }", "observe { span port.p.g; }"),
        SpanNamesUnknownOp,
    );
}

#[test]
fn p0213_probes_are_read_only_operations() {
    assert_only(&port("  fn f();\n  health { probe: f(); }"), BadProbe);
    assert_only(&port("  health { probe: g(); }"), BadProbe);
}

#[test]
fn p0214_p0215_ports_need_a_suite_and_an_observe_block() {
    assert_only("package t@1;\nport p@1 { observe { } }\n", MissingSuite);
    assert_only(
        "package t@1;\nport p@1 { suite \"s\" { runner: \"x\", manifest: \"y\" } }\n",
        MissingObserve,
    );
}

#[test]
fn p0216_suites_name_runner_and_manifest() {
    assert_only(
        "package t@1;\nport p@1 { observe { } suite \"s\" { runner: \"x\" } }\n",
        BadSuite,
    );
}

#[test]
fn p0217_duplicates() {
    assert_only(
        "package shop.common@1;\nenum Direction { Up, }\n",
        DuplicateDefinition,
    );
    assert_only(
        &port("").replace("port p@1", "port payments@1"),
        DuplicateDefinition,
    );
}

#[test]
fn p0218_adapters_implement_declared_ports() {
    assert_only(
        "package t@1;\nadapter a implements nothing@1 { lang: rust; module: \"m\"; vendor: none; }\n",
        UnknownPort,
    );
    assert_only(
        "package t@1;\nadapter a implements payments@2 { lang: rust; module: \"m\"; vendor: none; }\n",
        UnknownPort,
    );
}

#[test]
fn p0219_adapters_state_lang_module_and_vendor() {
    assert_only(
        "package t@1;\nadapter a implements payments@1 { lang: rust; module: \"m\"; }\n",
        AdapterMissingEntry,
    );
}

#[test]
fn p0220_facts_match_the_port() {
    let base = "package t@1;\nadapter a implements object-store@1 { lang: rust; module: \"m\"; vendor: none; facts { FACTS } }\n";
    assert_only(&base.replace("FACTS", "max_object_bytes = 1,"), BadFact);
    assert_only(
        &base.replace("FACTS", "max_object_bytes = 1, consistency = sometimes,"),
        BadFact,
    );
    assert_only(
        &base.replace(
            "FACTS",
            "max_object_bytes = 1, consistency = strong, colour = blue,",
        ),
        BadFact,
    );
}

#[test]
fn p0221_secrets_are_secret() {
    assert_only(
        "package t@1;\nadapter a implements payments@1 { lang: rust; module: \"m\"; vendor: none; secrets { KEY @class(id), } }\n",
        SecretNotSecretClass,
    );
}

#[test]
fn p0222_imports_exist() {
    assert_only("package t@1;\nuse shop.common.{Nope};\n", UnknownImport);
}

#[test]
fn p0223_rule_paths_have_known_roots() {
    assert_only(
        "package t@1;\nprofile rules { enviroment.billing == false; }\n",
        BadRulePath,
    );
}

#[test]
fn p0224_patterns_compile() {
    assert_only(
        "package t@1;\ntype K = string @pattern(\"([\") @class(id);\n",
        BadPattern,
    );
}

#[test]
fn p0225_single_entries() {
    assert_only(
        "package t@1;\nrecord R { a: u8 @class(count), a: u8 @class(count), }\n",
        DuplicateEntry,
    );
}
