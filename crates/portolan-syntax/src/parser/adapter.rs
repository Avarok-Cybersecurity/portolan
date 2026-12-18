//! `adapter a implements p@N { … }`, `profile sections { … }` and `profile rules { … }`.

use super::{PResult, Parser, Stop};
use crate::ast::{
    Adapter, AdapterItem, Ident, Item, PortRef, Rule, Rules, SecretDecl, Sections, Value,
};
use crate::token::TokenKind as K;

impl Parser<'_> {
    pub(crate) fn adapter(&mut self) -> PResult<Adapter> {
        let doc = self.docs();
        let start = self.bump().span;
        let name = self.ident()?;
        self.expect_kw("implements")?;
        let mut implements = Vec::new();
        loop {
            let port = self.ident()?;
            let version = self.version()?;
            let span = port.span.to(self.prev_span());
            implements.push(PortRef {
                name: port,
                version,
                span,
            });
            if !self.eat(K::Comma) {
                break;
            }
        }
        let annos = self.annos()?;
        let open = self.expect(K::LBrace)?.span;
        let mut items = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            let before = self.pos;
            match self.adapter_item() {
                Ok(item) => items.push(item),
                Err(Stop) => self.recover_in_block(),
            }
            if self.pos == before {
                self.bump();
            }
        }
        self.close_brace(open)?;
        Ok(Adapter {
            doc,
            name,
            implements,
            annos,
            items,
            span: start.to(self.prev_span()),
        })
    }

    fn adapter_item(&mut self) -> PResult<AdapterItem> {
        let start = self.span();
        let kw = self.text();
        if !self.at(K::Ident) {
            return Err(self.error_expected("an adapter entry"));
        }
        match kw {
            "lang" | "vendor" => {
                self.bump();
                self.expect(K::Colon)?;
                let v = self.ident()?;
                self.expect(K::Semi)?;
                Ok(if kw == "lang" {
                    AdapterItem::Lang(v)
                } else {
                    AdapterItem::Vendor(v)
                })
            }
            "module" => {
                self.bump();
                self.expect(K::Colon)?;
                let t = self.expect(K::Str)?;
                let path = self.src_of(t.span).trim_matches('"').to_string();
                self.expect(K::Semi)?;
                Ok(AdapterItem::Module(path, t.span))
            }
            "params" => {
                self.bump();
                let fields = self.field_block()?;
                Ok(AdapterItem::Params(fields, start.to(self.prev_span())))
            }
            "secrets" => {
                self.bump();
                let secrets = self.secrets()?;
                Ok(AdapterItem::Secrets(secrets, start.to(self.prev_span())))
            }
            "facts" | "provides" => {
                self.bump();
                let kvs = self.key_values(K::Eq)?;
                let span = start.to(self.prev_span());
                Ok(if kw == "facts" {
                    AdapterItem::Facts(kvs, span)
                } else {
                    AdapterItem::Provides(kvs, span)
                })
            }
            "members" => {
                self.bump();
                self.expect(K::Semi)?;
                Ok(AdapterItem::Members(start.to(self.prev_span())))
            }
            "planned" => {
                self.bump();
                self.expect(K::Semi)?;
                Ok(AdapterItem::Planned(start.to(self.prev_span())))
            }
            _ => Err(self.error_expected(
                "`lang`, `module`, `vendor`, `params`, `secrets`, `facts`, `provides`, `members` or `planned`",
            )),
        }
    }

    fn secrets(&mut self) -> PResult<Vec<SecretDecl>> {
        let open = self.expect(K::LBrace)?.span;
        let mut out = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            let name = self.ident()?;
            let annos = self.annos()?;
            out.push(SecretDecl { name, annos });
            if !self.eat(K::Comma) && !self.at(K::RBrace) {
                return Err(self.error_expected("`,` or `}`"));
            }
        }
        self.close_brace(open)?;
        Ok(out)
    }

    /// `{ key <sep> value, … }`; entries end with `,` or `;`, the last one optionally.
    pub(crate) fn key_values(&mut self, sep: K) -> PResult<Vec<(Ident, Value)>> {
        let open = self.expect(K::LBrace)?.span;
        let mut out = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            let key = self.ident()?;
            self.expect(sep)?;
            let value = self.value()?;
            out.push((key, value));
            if !self.eat(K::Comma) && !self.eat(K::Semi) && !self.at(K::RBrace) {
                return Err(self.error_expected("`,`, `;` or `}`"));
            }
        }
        self.close_brace(open)?;
        Ok(out)
    }

    pub(crate) fn profile_item(&mut self) -> PResult<Item> {
        let start = self.bump().span;
        if self.eat_kw("sections") {
            let fields = self.field_block()?;
            return Ok(Item::Sections(Sections {
                fields,
                span: start.to(self.prev_span()),
            }));
        }
        if !self.eat_kw("rules") {
            return Err(self.error_expected("`sections` or `rules`"));
        }
        let open = self.expect(K::LBrace)?.span;
        let mut rules = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            let before = self.pos;
            match self.rule() {
                Ok(r) => rules.push(r),
                Err(Stop) => self.recover_in_block(),
            }
            if self.pos == before {
                self.bump();
            }
        }
        self.close_brace(open)?;
        Ok(Item::Rules(Rules {
            rules,
            span: start.to(self.prev_span()),
        }))
    }

    fn rule(&mut self) -> PResult<Rule> {
        let start = self.span();
        let rule = if self.at_kw("require")
            && self.nth_kind(1) == Some(K::Ident)
            && self.nth_kind(2) == Some(K::Ident)
        {
            self.bump();
            self.expect_kw("every")?;
            self.expect_kw("port")?;
            Rule::RequireEveryPort(start.to(self.prev_span()))
        } else if self.at_kw("distinct") && self.nth_kind(1) == Some(K::Ident) {
            self.bump();
            self.expect_kw("values")?;
            Rule::DistinctValues(start.to(self.prev_span()))
        } else {
            Rule::Expr(self.expr()?)
        };
        self.expect(K::Semi)?;
        Ok(rule)
    }
}
