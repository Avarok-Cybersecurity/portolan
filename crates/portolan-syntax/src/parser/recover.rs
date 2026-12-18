//! Error reporting and recovery: one diagnostic per position, then skip to a safe resumption
//! point (the next item, the next `;`, or the `}` closing the current block).

use super::{PResult, Parser, Stop};
use crate::codes::Code;
use crate::diag::Diagnostic;
use crate::token::{Span, TokenKind as K};

impl Parser<'_> {
    /// Reports "expected X, found Y" once per position, naming lexical errors precisely.
    pub(crate) fn error_expected(&mut self, expected: &str) -> Stop {
        if self.last_error_at == Some(self.pos) {
            return Stop;
        }
        self.last_error_at = Some(self.pos);
        let span = self.error_anchor();
        let d = match self.kind() {
            None => Diagnostic::error(
                Code::UnexpectedToken,
                format!("expected {expected}, found the end of the file"),
                self.label(span, format!("expected {expected}")),
            ),
            Some(K::UnterminatedStr) => Diagnostic::error(
                Code::UnterminatedString,
                "this string has no closing quote",
                self.label(span, "the string starts here"),
            )
            .with_hint("strings cannot span lines; close it with `\"`"),
            Some(K::Unknown) => Diagnostic::error(
                Code::UnexpectedCharacter,
                format!("`{}` is not used by the .ports language", self.text()),
                self.label(span, format!("expected {expected}")),
            ),
            Some(k) => Diagnostic::error(
                Code::UnexpectedToken,
                format!("expected {expected}, found {}", found(k, self.text())),
                self.label(span, format!("expected {expected}")),
            ),
        };
        self.report(d);
        Stop
    }

    /// Where a missing token is reported: just after the previous token when the next one is on
    /// a later line (the usual "forgot the `;`" case), otherwise at the unexpected token.
    fn error_anchor(&self) -> Span {
        let here = self.span();
        let prev = self.prev_span();
        if self.pos == 0
            || self
                .kind()
                .is_some_and(|k| k == K::Unknown || k == K::UnterminatedStr)
        {
            return here;
        }
        let between = &self.src[prev.end as usize..here.start as usize];
        if between.contains('\n') {
            Span::new(prev.end as usize, prev.end as usize)
        } else {
            here
        }
    }

    /// Skips to the next top-level item keyword at brace depth 0.
    pub(crate) fn recover_to_item(&mut self) {
        let mut depth = 0i32;
        while let Some(k) = self.kind() {
            if depth <= 0 && self.at_item_keyword() {
                return;
            }
            match k {
                K::LBrace => depth += 1,
                K::RBrace => depth -= 1,
                _ => {}
            }
            self.bump();
        }
    }

    /// Skips to just after the next `;` (or to the `}` closing the current block).
    pub(crate) fn recover_in_block(&mut self) {
        let mut depth = 0i32;
        while let Some(k) = self.kind() {
            match k {
                K::Semi if depth == 0 => {
                    self.bump();
                    return;
                }
                K::RBrace if depth == 0 => return,
                K::LBrace => depth += 1,
                K::RBrace => depth -= 1,
                _ => {}
            }
            self.bump();
        }
    }

    /// Expects the `}` closing a block opened at `open`, naming the opener if it is missing.
    pub(crate) fn close_brace(&mut self, open: Span) -> PResult<Span> {
        if self.at(K::RBrace) {
            return Ok(self.bump().span);
        }
        if self.kind().is_none() || self.at_item_keyword() {
            let span = self.span();
            self.report(
                Diagnostic::error(
                    Code::UnclosedDelimiter,
                    "this `{` is never closed",
                    self.label(open, "opened here"),
                )
                .with_secondary(self.label(span, "expected `}` before this")),
            );
            return Err(Stop);
        }
        Err(self.error_expected("`}`"))
    }
}

pub(crate) fn found(k: K, text: &str) -> String {
    match k {
        K::Ident | K::Number => format!("`{text}`"),
        _ => k.describe().to_string(),
    }
}
