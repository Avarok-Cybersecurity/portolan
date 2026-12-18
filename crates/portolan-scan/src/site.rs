//! What a source file mentions: module paths, string literals and identifiers, with spans.

use portolan_syntax::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteKind {
    /// A module path: a Rust `use`/path (`a::b::c`) or a JS/TS import source (`@scope/pkg`).
    Path,
    /// A string literal's value.
    Str,
    /// An identifier.
    Ident,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub kind: SiteKind,
    pub text: String,
    pub span: Span,
}

/// A file that did not parse: where, and why.
#[derive(Debug, Clone)]
pub struct Unparsed {
    pub span: Span,
    pub message: String,
}

pub fn span(start: usize, end: usize) -> Span {
    Span::new(start, end)
}
