use portolan_syntax::{TokenKind as K, lex};
use proptest::prelude::*;

fn kinds(src: &str) -> Vec<(K, &str)> {
    lex(src)
        .into_iter()
        .filter(|t| !t.kind.is_trivia())
        .map(|t| (t.kind, t.text(src)))
        .collect()
}

#[test]
fn kebab_identifiers_are_one_token_but_arrows_are_not_part_of_them() {
    assert_eq!(
        kinds("port object-store@1 fn a()->b"),
        vec![
            (K::Ident, "port"),
            (K::Ident, "object-store"),
            (K::At, "@"),
            (K::Number, "1"),
            (K::Ident, "fn"),
            (K::Ident, "a"),
            (K::LParen, "("),
            (K::RParen, ")"),
            (K::Arrow, "->"),
            (K::Ident, "b"),
        ]
    );
}

#[test]
fn ranges_durations_sizes_and_floats() {
    assert_eq!(
        kinds("1..1024 30s 2MiB 0.25"),
        vec![
            (K::Number, "1"),
            (K::DotDot, ".."),
            (K::Number, "1024"),
            (K::Number, "30s"),
            (K::Number, "2MiB"),
            (K::Number, "0.25"),
        ]
    );
}

#[test]
fn doc_comments_are_distinct_from_comments() {
    let toks = lex("/// doc\n// plain\n//// banner\n");
    let comment_kinds: Vec<K> = toks
        .iter()
        .map(|t| t.kind)
        .filter(|k| *k != K::Whitespace)
        .collect();
    assert_eq!(
        comment_kinds,
        vec![K::DocComment, K::LineComment, K::LineComment]
    );
}

#[test]
fn an_unterminated_string_stops_at_the_end_of_its_line() {
    assert_eq!(
        kinds("\"abc\nx"),
        vec![(K::UnterminatedStr, "\"abc"), (K::Ident, "x")]
    );
}

#[test]
fn comparison_operators() {
    assert_eq!(
        kinds("a<=b>=c!=d==e"),
        vec![
            (K::Ident, "a"),
            (K::LtEq, "<="),
            (K::Ident, "b"),
            (K::GtEq, ">="),
            (K::Ident, "c"),
            (K::BangEq, "!="),
            (K::Ident, "d"),
            (K::EqEq, "=="),
            (K::Ident, "e"),
        ]
    );
}

proptest! {
    /// The token stream is lossless and contiguous for ANY input, including invalid UTF-8-free
    /// garbage: concatenating the tokens reproduces the source byte for byte.
    #[test]
    fn lexing_is_lossless(src in "\\PC{0,200}") {
        let toks = lex(&src);
        let mut pos = 0u32;
        let mut rebuilt = String::new();
        for t in &toks {
            prop_assert_eq!(t.span.start, pos);
            prop_assert!(t.span.end > t.span.start);
            rebuilt.push_str(t.text(&src));
            pos = t.span.end;
        }
        prop_assert_eq!(rebuilt, src);
    }

    #[test]
    fn lexing_ports_like_text_is_lossless(src in "[a-z@{}()<>;:,.=!\\-\"/ \n0-9]{0,200}") {
        let toks = lex(&src);
        let rebuilt: String = toks.iter().map(|t| t.text(&src)).collect();
        prop_assert_eq!(rebuilt, src);
    }
}
