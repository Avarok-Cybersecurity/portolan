//! Files, packages, `use`, types, records, enums, fields, annotations and literal values.

use super::{PResult, Parser, Stop};
use crate::ast::{
    Enum, Field, File, Item, Package, QName, Record, TypeAlias, TypeRef, Use, Variant,
};
use crate::codes::Code;
use crate::diag::Diagnostic;
use crate::token::TokenKind as K;

impl Parser<'_> {
    pub(crate) fn file(&mut self) -> File {
        let package = self.package_header();
        let mut items = Vec::new();
        while self.kind().is_some() {
            let start = self.pos;
            match self.item() {
                Ok(item) => items.push(item),
                Err(Stop) => self.recover_to_item(),
            }
            if self.pos == start {
                self.bump();
                self.recover_to_item();
            }
        }
        File { package, items }
    }

    fn package_header(&mut self) -> Option<Package> {
        if !self.at_kw("package") {
            let span = self.span();
            self.report(
                Diagnostic::error(
                    Code::MissingPackage,
                    "a .ports file must start with a package header",
                    self.label(span, "expected `package` here"),
                )
                .with_hint("add `package my.app@1;` as the first line"),
            );
            return None;
        }
        let start = self.bump().span;
        let parsed = (|| {
            let name = self.qname()?;
            let version = self.version()?;
            self.expect(K::Semi)?;
            Ok(Package {
                name,
                version,
                span: start.to(self.prev_span()),
            })
        })();
        parsed.map_err(|Stop| self.recover_to_item()).ok()
    }

    fn item(&mut self) -> PResult<Item> {
        match self.text() {
            "use" if self.at(K::Ident) => self.use_item().map(Item::Use),
            "type" if self.at(K::Ident) => self.type_alias().map(Item::Type),
            "record" if self.at(K::Ident) => self.record().map(Item::Record),
            "enum" if self.at(K::Ident) => self.enum_item().map(Item::Enum),
            "port" if self.at(K::Ident) => self.port().map(Item::Port),
            "adapter" if self.at(K::Ident) => self.adapter().map(Item::Adapter),
            "profile" if self.at(K::Ident) => self.profile_item(),
            _ => Err(self.error_expected(
                "an item (`use`, `type`, `record`, `enum`, `port`, `adapter` or `profile`)",
            )),
        }
    }

    pub(crate) fn qname(&mut self) -> PResult<QName> {
        let first = self.ident()?;
        let mut span = first.span;
        let mut parts = vec![first];
        while self.at(K::Dot) && self.nth_kind(1) == Some(K::Ident) {
            self.bump();
            let next = self.ident()?;
            span = span.to(next.span);
            parts.push(next);
        }
        Ok(QName { parts, span })
    }

    /// `@N`, a non-negative integer version.
    pub(crate) fn version(&mut self) -> PResult<u32> {
        self.expect(K::At)?;
        let t = self.expect(K::Number)?;
        let text = t.text(self.src);
        text.parse::<u32>().map_err(|_| {
            let d = Diagnostic::error(
                Code::BadNumber,
                format!("`{text}` is not a version number"),
                self.label(t.span, "expected a whole number such as `1`"),
            );
            self.report(d);
            Stop
        })
    }

    fn use_item(&mut self) -> PResult<Use> {
        let start = self.bump().span;
        let package = self.qname()?;
        let mut names = Vec::new();
        self.expect(K::Dot)?;
        let open = self.expect(K::LBrace)?.span;
        while !self.at(K::RBrace) && self.kind().is_some() {
            names.push(self.ident()?);
            if !self.eat(K::Comma) {
                break;
            }
        }
        self.close_brace(open)?;
        self.expect(K::Semi)?;
        Ok(Use {
            package,
            names,
            span: start.to(self.prev_span()),
        })
    }

    fn type_alias(&mut self) -> PResult<TypeAlias> {
        let doc = self.docs();
        let start = self.bump().span;
        let name = self.ident()?;
        self.expect(K::Eq)?;
        let ty = self.type_ref()?;
        self.expect(K::Semi)?;
        let span = start.to(self.prev_span());
        Ok(TypeAlias {
            doc,
            name,
            ty,
            span,
        })
    }

    fn record(&mut self) -> PResult<Record> {
        let doc = self.docs();
        let start = self.bump().span;
        let name = self.ident()?;
        let fields = self.field_block()?;
        let span = start.to(self.prev_span());
        Ok(Record {
            doc,
            name,
            fields,
            span,
        })
    }

    fn enum_item(&mut self) -> PResult<Enum> {
        let doc = self.docs();
        let start = self.bump().span;
        let name = self.ident()?;
        let open = self.expect(K::LBrace)?.span;
        let mut variants = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            let doc = self.docs();
            let vname = self.ident()?;
            let fields = if self.at(K::LBrace) {
                self.field_block()?
            } else {
                Vec::new()
            };
            let annos = self.annos()?;
            let span = vname.span.to(self.prev_span());
            variants.push(Variant {
                doc,
                name: vname,
                fields,
                annos,
                span,
            });
            if !self.eat(K::Comma) && !self.at(K::RBrace) {
                return Err(self.error_expected("`,` or `}`"));
            }
        }
        self.close_brace(open)?;
        let span = start.to(self.prev_span());
        Ok(Enum {
            doc,
            name,
            variants,
            span,
        })
    }

    /// `{ name: Type, … }` with an optional trailing comma.
    pub(crate) fn field_block(&mut self) -> PResult<Vec<Field>> {
        let open = self.expect(K::LBrace)?.span;
        let mut fields = Vec::new();
        while !self.at(K::RBrace) && !self.at_item_keyword() && self.kind().is_some() {
            fields.push(self.field()?);
            if !self.eat(K::Comma) && !self.at(K::RBrace) {
                return Err(self.error_expected("`,` or `}`"));
            }
        }
        self.close_brace(open)?;
        Ok(fields)
    }

    pub(crate) fn field(&mut self) -> PResult<Field> {
        let doc = self.docs();
        let name = self.ident()?;
        self.expect(K::Colon)?;
        let ty = self.type_ref()?;
        let span = name.span.to(self.prev_span());
        Ok(Field {
            doc,
            name,
            ty,
            span,
        })
    }

    pub(crate) fn type_ref(&mut self) -> PResult<TypeRef> {
        if !self.at(K::Ident) {
            return Err(self.error_expected("a type"));
        }
        let name = self.ident()?;
        let mut args = Vec::new();
        if self.eat(K::Lt) {
            loop {
                args.push(self.type_ref()?);
                if !self.eat(K::Comma) {
                    break;
                }
            }
            self.expect(K::Gt)?;
        }
        let annos = self.annos()?;
        let span = name.span.to(self.prev_span());
        Ok(TypeRef {
            name,
            args,
            annos,
            span,
        })
    }
}
