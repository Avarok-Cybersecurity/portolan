//! Annotations and literal values: `@name(args)`, strings, numbers, ranges, lists, calls.

use super::{PResult, Parser};
use crate::ast::{Anno, AnnoArg, CmpOp, Ident, Value};
use crate::codes::Code;
use crate::diag::Diagnostic;
use crate::number::problem;
use crate::token::TokenKind as K;

impl Parser<'_> {
    pub(crate) fn annos(&mut self) -> PResult<Vec<Anno>> {
        let mut out = Vec::new();
        while self.at(K::At) && self.nth_kind(1) == Some(K::Ident) {
            let start = self.bump().span;
            let name = self.ident()?;
            let mut args: Vec<AnnoArg> = Vec::new();
            if self.eat(K::LParen) {
                while !self.at(K::RParen) && self.kind().is_some() {
                    let arg = self.anno_arg()?;
                    match args.last_mut() {
                        Some(prev) if prev.name.is_some() && arg.name.is_none() => {
                            prev.span = prev.span.to(arg.span);
                            prev.values.extend(arg.values);
                        }
                        _ => args.push(arg),
                    }
                    if !self.eat(K::Comma) {
                        break;
                    }
                }
                self.expect(K::RParen)?;
            }
            out.push(Anno {
                name,
                args,
                span: start.to(self.prev_span()),
            });
        }
        Ok(out)
    }

    fn anno_arg(&mut self) -> PResult<AnnoArg> {
        let start = self.span();
        let name = if self.at(K::Ident) && self.nth_kind(1) == Some(K::Colon) {
            let n = self.ident()?;
            self.bump();
            Some(n)
        } else {
            None
        };
        let value = self.value()?;
        Ok(AnnoArg {
            name,
            values: vec![value],
            span: start.to(self.prev_span()),
        })
    }

    pub(crate) fn value(&mut self) -> PResult<Value> {
        let start = self.span();
        if let Some(op) = self.kind().and_then(cmp_op) {
            self.bump();
            let inner = self.value()?;
            return Ok(Value::Bound(
                op,
                Box::new(inner),
                start.to(self.prev_span()),
            ));
        }
        let v = match self.kind() {
            Some(K::Str) => {
                let t = self.bump();
                Value::Str(unescape(t.text(self.src)), t.span)
            }
            Some(K::Number) => {
                let t = self.bump();
                let text = t.text(self.src).to_string();
                if let Some(why) = problem(&text) {
                    let d = Diagnostic::error(Code::BadNumber, format!("`{text}` {why}"), self.label(t.span, "not a number portolan reads"))
                        .with_hint("write digits with optional `_` separators and a fraction; durations end in ms, s, m, h or d");
                    self.report(d);
                }
                Value::Number(Ident { text, span: t.span })
            }
            Some(K::Ident) => {
                let id = self.ident()?;
                if self.eat(K::LParen) {
                    let items = self.value_list(K::RParen)?;
                    Value::Call(id, items, start.to(self.prev_span()))
                } else {
                    Value::Ident(id)
                }
            }
            Some(K::LBracket) => {
                self.bump();
                let items = self.value_list(K::RBracket)?;
                Value::List(items, start.to(self.prev_span()))
            }
            _ => return Err(self.error_expected("a value")),
        };
        if self.eat(K::DotDot) {
            let hi = self.value()?;
            return Ok(Value::Range(
                Box::new(v),
                Box::new(hi),
                start.to(self.prev_span()),
            ));
        }
        Ok(v)
    }

    /// Comma-separated values up to and including `close`; a trailing comma is allowed.
    pub(crate) fn value_list(&mut self, close: K) -> PResult<Vec<Value>> {
        let mut items = Vec::new();
        while !self.at(close) && self.kind().is_some() {
            items.push(self.value()?);
            if !self.eat(K::Comma) {
                break;
            }
        }
        self.expect(close)?;
        Ok(items)
    }
}

pub(crate) fn cmp_op(k: K) -> Option<CmpOp> {
    match k {
        K::EqEq => Some(CmpOp::Eq),
        K::BangEq => Some(CmpOp::Ne),
        K::Lt => Some(CmpOp::Lt),
        K::LtEq => Some(CmpOp::Le),
        K::Gt => Some(CmpOp::Gt),
        K::GtEq => Some(CmpOp::Ge),
        _ => None,
    }
}

fn unescape(raw: &str) -> String {
    let inner = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(raw);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}
