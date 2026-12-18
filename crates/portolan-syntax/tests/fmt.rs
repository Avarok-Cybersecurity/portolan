use portolan_syntax::fmt::format;
use portolan_syntax::{FileId, TokenKind, lex, parse};
use proptest::prelude::*;

const FULL: &str = include_str!("fixtures/object_store.ports");

fn significant(src: &str) -> Vec<String> {
    lex(src)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Whitespace)
        .map(|t| t.text(src).trim_end().to_string())
        .collect()
}

#[test]
fn formatting_normalises_indentation_and_spacing() {
    let src = "package a@1;\n\n\n\nrecord R {\n        a :u8 @class(count) ,\n}\nlog x.{a,b};\n";
    let src = src.replace("log x.{a,b};\n", "");
    let out = format(&src).expect("valid");
    assert_eq!(
        out,
        "package a@1;\n\nrecord R {\n  a: u8 @class(count),\n}\n"
    );
}

#[test]
fn alternation_and_curly_units_stay_tight() {
    let src = "package a@1;\nport p@1 {\n observe {\n metric a.b: updown<{socket}>;\n log a.{x,y} fields [e];\n }\n}\n";
    let out = format(src).expect("valid");
    assert!(out.contains("    metric a.b: updown<{socket}>;\n"), "{out}");
    assert!(out.contains("    log a.{x,y} fields [e];\n"), "{out}");
}

#[test]
fn a_file_with_syntax_errors_is_refused() {
    assert!(format("package a@1;\nrecord R { a u8 }\n").is_err());
}

#[test]
fn the_full_fixture_formats_idempotently_and_keeps_every_token() {
    let once = format(FULL).expect("valid");
    assert_eq!(format(&once).expect("valid"), once);
    assert_eq!(significant(&once), significant(FULL));
    assert!(parse(&once, FileId(0)).diagnostics.is_empty());
}

/// Joins tokens with arbitrary whitespace and comments, never gluing two words together.
fn spaced(tokens: Vec<&'static str>) -> impl Strategy<Value = String> {
    let n = tokens.len();
    prop::collection::vec(
        prop::sample::select(vec!["", " ", "   ", "\n", "\n\n\n  ", "\t", " // note\n"]),
        n,
    )
    .prop_map(move |seps| {
        let mut out = String::new();
        for (tok, sep) in tokens.iter().zip(seps) {
            let wordy = |s: &str| {
                s.chars()
                    .all(|c| c.is_alphanumeric() || "_-\"@".contains(c))
            };
            let last_wordy = out
                .chars()
                .last()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            let sep = if sep.is_empty() && last_wordy && wordy(tok) {
                " "
            } else {
                sep
            };
            out.push_str(sep);
            out.push_str(tok);
        }
        out.push('\n');
        out
    })
}

fn source() -> impl Strategy<Value = String> {
    let item = prop::sample::select(vec![
        vec![
            "type", "K", "=", "string", "@len", "(", "1", "..", "64", ")", "@class", "(", "id",
            ")", ";",
        ],
        vec![
            "record", "M", "{", "k", ":", "K", ",", "n", ":", "u64", "@class", "(", "count", ")",
            ",", "}",
        ],
        vec![
            "enum", "E", "{", "A", "@final", ",", "B", "{", "x", ":", "u8", "@class", "(", "count",
            ")", "}", ",", "}",
        ],
        vec![
            "port", "p-q", "@", "1", "{", "@timeout", "(", "5s", ")", "fn", "get", "(", "k", ":",
            "K", ")", "->", "M", "!", "E", ";", "}",
        ],
        vec![
            "port", "o", "@", "2", "{", "observe", "{", "metric", "a", ".", "b", ":", "counter",
            "<", "{", "x", "}", ">", ";", "}", "}",
        ],
        vec![
            "adapter",
            "x",
            "implements",
            "p-q",
            "@",
            "1",
            "{",
            "lang",
            ":",
            "rust",
            ";",
            "module",
            ":",
            "\"m\"",
            ";",
            "}",
        ],
        vec![
            "profile", "rules", "{", "require", "every", "port", ";", "a", ".", "b", ">=", "0.5",
            "implies", "not", "c", ";", "}",
        ],
    ]);
    prop::collection::vec(item, 0..6).prop_flat_map(|items| {
        let mut toks = vec!["package", "a", ".", "b", "@", "1", ";"];
        for i in items {
            toks.extend(i);
        }
        spaced(toks)
    })
}

proptest! {
    #[test]
    fn generated_sources_parse_and_format_idempotently(src in source()) {
        let parsed = parse(&src, FileId(0));
        prop_assert!(parsed.diagnostics.is_empty(), "{:?}\n{}", parsed.diagnostics, src);
        let once = format(&src).expect("generated sources are valid");
        prop_assert_eq!(&format(&once).expect("formatted output is valid"), &once);
        prop_assert_eq!(significant(&once), significant(&src));
    }

    #[test]
    fn the_parser_never_panics(src in "\\PC{0,300}") {
        let _ = parse(&src, FileId(0));
    }

    #[test]
    fn the_parser_never_panics_on_ports_like_text(
        src in "(package|port|fn|record|enum|adapter|profile|rules|[a-z]|[@{}()<>;:,.=!\\[\\]\"]|->|\\.\\.| |\n|[0-9]){0,120}"
    ) {
        let _ = parse(&src, FileId(0));
    }
}
