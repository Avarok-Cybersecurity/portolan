//! A hand-written recursive-descent parser with error recovery. It reports every problem it can
//! find in one pass, never panics, and always terminates (each loop consumes a token or exits).

mod adapter;
mod expr;
mod health;
mod items;
mod port;
mod recover;
mod values;

pub(crate) use values::cmp_op as items_cmp_op;

use crate::ast::{File, Ident};
use crate::diag::{Diagnostic, FileId, Label};
use crate::lexer::lex;
use crate::token::{Span, Token, TokenKind as K};

/// The result of parsing one file: the tree (partial when there were errors) and diagnostics.
#[derive(Debug)]
pub struct Parsed {
    pub file: File,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn parse(src: &str, file: FileId) -> Parsed {
    let mut p = Parser::new(src, file);
    let file = p.file();
    Parsed {
        file,
        diagnostics: p.diags,
    }
}

/// The error was recorded; the caller recovers.
#[derive(Debug)]
pub(crate) struct Stop;
pub(crate) type PResult<T> = Result<T, Stop>;

pub(crate) const ITEM_KEYWORDS: &[&str] = &[
    "use", "type", "record", "enum", "port", "adapter", "profile",
];

pub(crate) struct Parser<'a> {
    src: &'a str,
    file_id: FileId,
    toks: Vec<Token>,
    docs: Vec<Vec<String>>,
    pos: usize,
    diags: Vec<Diagnostic>,
    last_error_at: Option<usize>,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, file_id: FileId) -> Self {
        let mut toks = Vec::new();
        let mut docs = Vec::new();
        let mut pending: Vec<String> = Vec::new();
        for t in lex(src) {
            match t.kind {
                K::DocComment => pending.push(doc_text(t.text(src))),
                K::Whitespace | K::LineComment => {}
                _ => {
                    toks.push(t);
                    docs.push(std::mem::take(&mut pending));
                }
            }
        }
        Self {
            src,
            file_id,
            toks,
            docs,
            pos: 0,
            diags: Vec::new(),
            last_error_at: None,
        }
    }

    pub(crate) fn kind(&self) -> Option<K> {
        self.toks.get(self.pos).map(|t| t.kind)
    }

    pub(crate) fn nth_kind(&self, n: usize) -> Option<K> {
        self.toks.get(self.pos + n).map(|t| t.kind)
    }

    pub(crate) fn at(&self, k: K) -> bool {
        self.kind() == Some(k)
    }

    pub(crate) fn at_kw(&self, kw: &str) -> bool {
        self.at(K::Ident) && self.text() == kw
    }

    pub(crate) fn at_item_keyword(&self) -> bool {
        self.at(K::Ident) && ITEM_KEYWORDS.contains(&self.text())
    }

    pub(crate) fn text(&self) -> &'a str {
        self.toks.get(self.pos).map_or("", |t| t.text(self.src))
    }

    pub(crate) fn span(&self) -> Span {
        match self.toks.get(self.pos) {
            Some(t) => t.span,
            None => Span::new(self.src.len(), self.src.len()),
        }
    }

    pub(crate) fn prev_span(&self) -> Span {
        self.pos
            .checked_sub(1)
            .and_then(|i| self.toks.get(i))
            .map_or(Span::default(), |t| t.span)
    }

    pub(crate) fn docs(&self) -> Vec<String> {
        self.docs.get(self.pos).cloned().unwrap_or_default()
    }

    pub(crate) fn bump(&mut self) -> Token {
        let t = self.toks[self.pos];
        self.pos += 1;
        t
    }

    pub(crate) fn eat(&mut self, k: K) -> bool {
        if self.at(k) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub(crate) fn eat_kw(&mut self, kw: &str) -> bool {
        if self.at_kw(kw) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub(crate) fn expect(&mut self, k: K) -> PResult<Token> {
        if self.at(k) {
            Ok(self.bump())
        } else {
            Err(self.error_expected(k.describe()))
        }
    }

    pub(crate) fn expect_kw(&mut self, kw: &str) -> PResult<()> {
        if self.eat_kw(kw) {
            Ok(())
        } else {
            Err(self.error_expected(&format!("`{kw}`")))
        }
    }

    pub(crate) fn ident(&mut self) -> PResult<Ident> {
        let t = self.expect(K::Ident)?;
        Ok(Ident {
            text: t.text(self.src).to_string(),
            span: t.span,
        })
    }

    pub(crate) fn src_of(&self, span: Span) -> &'a str {
        &self.src[span.range()]
    }

    pub(crate) fn report(&mut self, d: Diagnostic) {
        self.diags.push(d);
    }

    pub(crate) fn label(&self, span: Span, msg: impl Into<String>) -> Label {
        Label::new(self.file_id, span, msg)
    }
}

fn doc_text(raw: &str) -> String {
    let body = raw.trim_start_matches("///");
    body.strip_prefix(' ')
        .unwrap_or(body)
        .trim_end()
        .to_string()
}
