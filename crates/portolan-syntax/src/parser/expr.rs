//! Profile-rule and health expressions. Deliberately small: comparisons, membership, presence,
//! `not`, `and`, `or` and `implies`. No calls, no loops, no bindings.

use super::items_cmp_op as cmp_op;
use super::{PResult, Parser};
use crate::ast::{Expr, Operand};
use crate::token::TokenKind as K;

impl Parser<'_> {
    /// `a implies b` binds loosest and is right-associative.
    pub(crate) fn expr(&mut self) -> PResult<Expr> {
        let lhs = self.or_expr()?;
        if self.eat_kw("implies") {
            let rhs = self.expr()?;
            let span = lhs.span().to(rhs.span());
            return Ok(Expr::Implies(Box::new(lhs), Box::new(rhs), span));
        }
        Ok(lhs)
    }

    fn or_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.and_expr()?;
        while self.eat_kw("or") {
            let rhs = self.and_expr()?;
            let span = lhs.span().to(rhs.span());
            lhs = Expr::Or(Box::new(lhs), Box::new(rhs), span);
        }
        Ok(lhs)
    }

    fn and_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.not_expr()?;
        while self.eat_kw("and") {
            let rhs = self.not_expr()?;
            let span = lhs.span().to(rhs.span());
            lhs = Expr::And(Box::new(lhs), Box::new(rhs), span);
        }
        Ok(lhs)
    }

    fn not_expr(&mut self) -> PResult<Expr> {
        let start = self.span();
        if self.eat_kw("not") {
            let inner = self.not_expr()?;
            let span = start.to(inner.span());
            return Ok(Expr::Not(Box::new(inner), span));
        }
        self.atom()
    }

    fn atom(&mut self) -> PResult<Expr> {
        let start = self.span();
        if self.eat(K::LParen) {
            let inner = self.expr()?;
            self.expect(K::RParen)?;
            return Ok(inner);
        }
        let lhs = self.operand()?;
        if let Some(op) = self.kind().and_then(cmp_op) {
            self.bump();
            let rhs = self.operand()?;
            return Ok(Expr::Cmp(lhs, op, rhs, start.to(self.prev_span())));
        }
        if self.eat_kw("in") {
            self.expect(K::LBracket)?;
            let list = self.value_list(K::RBracket)?;
            return Ok(Expr::In(lhs, list, start.to(self.prev_span())));
        }
        Ok(Expr::Present(lhs, start.to(self.prev_span())))
    }

    fn operand(&mut self) -> PResult<Operand> {
        if self.at(K::Ident) {
            let first = self.ident()?;
            let mut span = first.span;
            let mut parts = vec![first];
            while self.at(K::Dot) && self.nth_kind(1) == Some(K::Ident) {
                self.bump();
                let next = self.ident()?;
                span = span.to(next.span);
                parts.push(next);
            }
            return Ok(Operand::Path(parts, span));
        }
        if matches!(self.kind(), Some(K::Number | K::Str | K::LBracket)) {
            return self.value().map(Operand::Value);
        }
        Err(self.error_expected("a profile path or a value"))
    }
}
