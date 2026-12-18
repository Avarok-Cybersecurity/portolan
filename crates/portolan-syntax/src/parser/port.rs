//! `port name@N { … }`: operations, facts, semantics, observe, health and suite.

use super::{PResult, Parser, Stop};
use crate::ast::{
    Field, Ident, Metric, Op, OpKind, OtelName, Port, PortItem, SemanticRule, Signal, SpanSignal,
};
use crate::token::TokenKind as K;

impl Parser<'_> {
    pub(crate) fn port(&mut self) -> PResult<Port> {
        let doc = self.docs();
        let start = self.bump().span;
        let name = self.ident()?;
        let version = self.version()?;
        let annos = self.annos()?;
        let open = self.expect(K::LBrace)?.span;
        let mut items = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            let before = self.pos;
            match self.port_item() {
                Ok(item) => items.push(item),
                Err(Stop) => self.recover_in_block(),
            }
            if self.pos == before {
                self.bump();
            }
        }
        self.close_brace(open)?;
        Ok(Port {
            doc,
            name,
            version,
            annos,
            items,
            span: start.to(self.prev_span()),
        })
    }

    fn port_item(&mut self) -> PResult<PortItem> {
        let start = self.span();
        if self.eat_kw("facts") {
            let fields = self.field_block()?;
            return Ok(PortItem::Facts(fields, start.to(self.prev_span())));
        }
        if self.eat_kw("semantics") {
            let rules = self.semantics()?;
            return Ok(PortItem::Semantics(rules, start.to(self.prev_span())));
        }
        if self.eat_kw("observe") {
            let signals = self.observe()?;
            return Ok(PortItem::Observe(signals, start.to(self.prev_span())));
        }
        if self.at_kw("health") {
            return self.health().map(PortItem::Health);
        }
        if self.at_kw("suite") {
            return self.suite().map(PortItem::Suite);
        }
        self.op().map(PortItem::Op)
    }

    fn op(&mut self) -> PResult<Op> {
        let doc = self.docs();
        let start = self.span();
        let annos = self.annos()?;
        let kind = if self.eat_kw("fn") {
            OpKind::Fn
        } else if self.eat_kw("hook") {
            OpKind::Hook
        } else {
            return Err(self.error_expected(
                "`fn`, `hook`, `facts`, `semantics`, `observe`, `health` or `suite`",
            ));
        };
        let name = self.ident()?;
        self.expect(K::LParen)?;
        let mut params: Vec<Field> = Vec::new();
        while !self.at(K::RParen) && self.kind().is_some() {
            params.push(self.field()?);
            if !self.eat(K::Comma) {
                break;
            }
        }
        self.expect(K::RParen)?;
        let ret = if self.eat(K::Arrow) {
            Some(self.type_ref()?)
        } else {
            None
        };
        let error = if self.eat(K::Bang) {
            Some(self.ident()?)
        } else {
            None
        };
        self.expect(K::Semi)?;
        Ok(Op {
            doc,
            annos,
            kind,
            name,
            params,
            ret,
            error,
            span: start.to(self.prev_span()),
        })
    }

    /// `semantics { name: free text up to the semicolon; … }`
    fn semantics(&mut self) -> PResult<Vec<SemanticRule>> {
        let open = self.expect(K::LBrace)?.span;
        let mut rules = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            let name = self.ident()?;
            self.expect(K::Colon)?;
            let first = self.span();
            while !self.at(K::Semi) && !self.at(K::RBrace) && self.kind().is_some() {
                self.bump();
            }
            let text = self.src_of(first.to(self.prev_span())).trim().to_string();
            self.expect(K::Semi)?;
            let span = name.span.to(self.prev_span());
            rules.push(SemanticRule { name, text, span });
        }
        self.close_brace(open)?;
        Ok(rules)
    }

    fn observe(&mut self) -> PResult<Vec<Signal>> {
        let open = self.expect(K::LBrace)?.span;
        let mut out = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            let start = self.span();
            let signal = match self.text() {
                "metric" | "saturation" if self.at(K::Ident) => self.metric().map(Signal::Metric),
                "span" if self.at(K::Ident) => self.span_signal("attrs").map(Signal::Span),
                "log" if self.at(K::Ident) => self.span_signal("fields").map(Signal::Log),
                _ => Err(self.error_expected("`metric`, `saturation`, `span` or `log`")),
            };
            match signal {
                Ok(s) => out.push(s),
                Err(Stop) => self.recover_in_block(),
            }
            if self.span() == start {
                self.bump();
            }
        }
        self.close_brace(open)?;
        Ok(out)
    }

    fn metric(&mut self) -> PResult<Metric> {
        let start = self.span();
        let saturation = self.bump().text(self.src) == "saturation";
        let name = self.otel_name()?;
        self.expect(K::Colon)?;
        let kind = self.ident()?;
        self.expect(K::Lt)?;
        let unit = if self.at(K::LBrace) {
            let open = self.bump().span;
            let inner = self.ident()?;
            let close = self.expect(K::RBrace)?.span;
            Ident {
                text: format!("{{{}}}", inner.text),
                span: open.to(close),
            }
        } else {
            self.ident()?
        };
        self.expect(K::Gt)?;
        let labels = if self.at(K::LBrace) {
            self.field_block()?
        } else {
            Vec::new()
        };
        self.expect(K::Semi)?;
        Ok(Metric {
            saturation,
            name,
            kind,
            unit,
            labels,
            span: start.to(self.prev_span()),
        })
    }

    fn span_signal(&mut self, list_kw: &str) -> PResult<SpanSignal> {
        let start = self.bump().span;
        let name = self.otel_name()?;
        let mut attrs = Vec::new();
        if self.eat_kw(list_kw) {
            self.expect(K::LBracket)?;
            while !self.at(K::RBracket) && self.kind().is_some() {
                attrs.push(self.otel_name()?);
                if !self.eat(K::Comma) {
                    break;
                }
            }
            self.expect(K::RBracket)?;
        }
        self.expect(K::Semi)?;
        Ok(SpanSignal {
            name,
            attrs,
            span: start.to(self.prev_span()),
        })
    }

    fn otel_name(&mut self) -> PResult<OtelName> {
        let first = self.ident()?;
        let start = first.span;
        let mut segments = vec![vec![first]];
        while self.eat(K::Dot) {
            if self.eat(K::LBrace) {
                let mut alts = vec![self.ident()?];
                while self.eat(K::Comma) {
                    alts.push(self.ident()?);
                }
                self.expect(K::RBrace)?;
                segments.push(alts);
            } else {
                segments.push(vec![self.ident()?]);
            }
        }
        Ok(OtelName {
            segments,
            span: start.to(self.prev_span()),
        })
    }
}
