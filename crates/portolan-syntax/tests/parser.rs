use portolan_syntax::ast::{AdapterItem, Item, PortItem, Rule, Signal};
use portolan_syntax::{Code, FileId, SourceMap, parse, render};

const FULL: &str = include_str!("fixtures/object_store.ports");

fn codes(src: &str) -> Vec<Code> {
    parse(src, FileId(0))
        .diagnostics
        .iter()
        .map(|d| d.code)
        .collect()
}

fn rendered(src: &str) -> String {
    let mut map = SourceMap::default();
    let id = map.add("t.ports", src);
    let parsed = parse(src, id);
    parsed
        .diagnostics
        .iter()
        .map(|d| render::to_text(&map, d))
        .collect()
}

#[test]
fn the_full_grammar_fixture_parses_cleanly() {
    let parsed = parse(FULL, FileId(0));
    assert!(parsed.diagnostics.is_empty(), "{:#?}", parsed.diagnostics);
    let file = parsed.file;
    assert_eq!(
        file.package.as_ref().map(|p| p.name.dotted()),
        Some("shop.storage".into())
    );
    let port = file
        .items
        .iter()
        .find_map(|i| match i {
            Item::Port(p) => Some(p),
            _ => None,
        })
        .expect("a port");
    assert_eq!(port.name.text, "object-store");
    assert_eq!(
        port.doc,
        vec!["Durable blobs addressed by key.".to_string()]
    );
    let ops = port
        .items
        .iter()
        .filter(|i| matches!(i, PortItem::Op(_)))
        .count();
    assert_eq!(ops, 4);
    let observe = port
        .items
        .iter()
        .find_map(|i| match i {
            PortItem::Observe(s, _) => Some(s),
            _ => None,
        })
        .expect("observe");
    let log = observe.iter().find_map(|s| match s {
        Signal::Log(l) => Some(l.name.expand()),
        _ => None,
    });
    assert_eq!(
        log,
        Some(vec![
            "shop.object_store.started".to_string(),
            "shop.object_store.exited".to_string()
        ])
    );
    let semantics = port.items.iter().find_map(|i| match i {
        PortItem::Semantics(r, _) => Some(r),
        _ => None,
    });
    assert_eq!(
        semantics.map(|r| r[1].text.clone()),
        Some("if_match mismatch yields PreconditionFailed, or estimated=true".to_string())
    );
    let adapters: Vec<_> = file
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Adapter(a) => Some(a),
            _ => None,
        })
        .collect();
    assert_eq!(adapters.len(), 2);
    assert!(
        adapters[1]
            .items
            .iter()
            .any(|i| matches!(i, AdapterItem::Members(_)))
    );
    assert_eq!(adapters[1].implements.len(), 2);
    assert_eq!(adapters[1].implements[1].version, 2);
    let rules = file.items.iter().find_map(|i| match i {
        Item::Rules(r) => Some(r),
        _ => None,
    });
    let rules = rules.expect("rules");
    assert_eq!(rules.rules.len(), 6);
    assert!(matches!(rules.rules[0], Rule::RequireEveryPort(_)));
    assert!(matches!(rules.rules[1], Rule::DistinctValues(_)));
}

#[test]
fn a_missing_package_header_is_reported_with_a_hint() {
    let out = rendered("type A = u8 @class(count);\n");
    assert!(out.contains("error[P0104]"), "{out}");
    assert!(out.contains("hint: add `package my.app@1;`"), "{out}");
}

#[test]
fn a_missing_semicolon_points_at_the_next_token() {
    let out = rendered("package a@1;\ntype A = u8 @class(count)\ntype B = u8 @class(count);\n");
    assert!(
        out.contains("error[P0101]: expected `;`, found `type`"),
        "{out}"
    );
    assert!(out.contains("--> t.ports:2:26"), "{out}");
}

#[test]
fn an_unclosed_brace_names_where_it_was_opened() {
    let out = rendered("package a@1;\nrecord R { a: u8 @class(count),\nport p@1 { }\n");
    assert!(out.contains("error[P0106]"), "{out}");
    assert!(out.contains("--> t.ports:2:10"), "{out}");
}

#[test]
fn lexical_errors_have_their_own_codes() {
    assert_eq!(
        codes("package a@1;\ntype A = \"x\n;"),
        vec![Code::UnterminatedString]
    );
    assert_eq!(
        codes("package a@1;\ntype A = u8 # ;"),
        vec![Code::UnexpectedCharacter]
    );
}

#[test]
fn a_version_must_be_a_whole_number() {
    assert_eq!(codes("package a@1x;"), vec![Code::BadNumber]);
}

#[test]
fn recovery_reports_errors_in_several_items_in_one_pass() {
    let src = "package a@1;\nrecord A { x u8, }\nrecord B { y: , }\nenum C { Ok, }\n";
    let parsed = parse(src, FileId(0));
    assert_eq!(parsed.diagnostics.len(), 2, "{:#?}", parsed.diagnostics);
    assert!(
        parsed
            .file
            .items
            .iter()
            .any(|i| matches!(i, Item::Enum(e) if e.name.text == "C"))
    );
}

#[test]
fn a_bad_port_member_does_not_lose_the_following_members() {
    let src = "package a@1;\nport p@1 {\n  fnn broken();\n  fn ok();\n}\n";
    let parsed = parse(src, FileId(0));
    assert_eq!(parsed.diagnostics.len(), 1);
    let Some(Item::Port(p)) = parsed.file.items.first() else {
        panic!("expected a port")
    };
    assert_eq!(p.items.len(), 1);
}

#[test]
fn malformed_numbers_are_reported_wherever_they_appear() {
    assert_eq!(
        codes("package a@1;\ntype T = string @len(1..9x) @class(id);\n"),
        vec![Code::BadNumber]
    );
    assert_eq!(
        codes("package a@1;\nport p@1 { @timeout(1.5s) fn f(); }\n"),
        vec![Code::BadNumber]
    );
    assert_eq!(
        codes("package a@1;\nprofile rules { binding.slo.objective >= 0.99_; }\n"),
        vec![Code::BadNumber]
    );
    assert_eq!(
        codes("package a@1;\nport p@1 { @timeout(30s) fn f(); }\n"),
        vec![]
    );
}
