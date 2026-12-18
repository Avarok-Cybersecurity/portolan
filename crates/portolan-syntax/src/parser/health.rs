//! `health { probe: …; degraded_when: …; }` and `suite "path" { … }` inside a port.

use super::{PResult, Parser};
use crate::ast::{Health, Suite};
use crate::token::TokenKind as K;

impl Parser<'_> {
    pub(crate) fn health(&mut self) -> PResult<Health> {
        let start = self.bump().span;
        let open = self.expect(K::LBrace)?.span;
        let mut probe = None;
        let mut degraded_when = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            if self.eat_kw("probe") {
                self.expect(K::Colon)?;
                probe = Some(self.value()?);
            } else if self.eat_kw("degraded_when") {
                self.expect(K::Colon)?;
                degraded_when.push(self.expr()?);
            } else {
                return Err(self.error_expected("`probe` or `degraded_when`"));
            }
            self.expect(K::Semi)?;
        }
        self.close_brace(open)?;
        Ok(Health {
            probe,
            degraded_when,
            span: start.to(self.prev_span()),
        })
    }

    pub(crate) fn suite(&mut self) -> PResult<Suite> {
        let start = self.bump().span;
        let path_tok = self.expect(K::Str)?;
        let path = self.src_of(path_tok.span).trim_matches('"').to_string();
        let entries = self.key_values(K::Colon)?;
        Ok(Suite {
            path,
            path_span: path_tok.span,
            entries,
            span: start.to(self.prev_span()),
        })
    }
}
