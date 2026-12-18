//! TypeScript and JavaScript sources through `oxc`.

use crate::site::{Site, SiteKind, Unparsed, span};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, BindingIdentifier, CallExpression, ExportAllDeclaration, ExportFromDeclaration,
    Expression, IdentifierName, IdentifierReference, ImportDeclaration, ImportExpression,
    StringLiteral, TemplateElement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::SourceType;

/// `path` picks the dialect (`.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.mts`, `.cts`).
pub fn sites(path: &str, src: &str) -> Result<Vec<Site>, Unparsed> {
    let ty = SourceType::from_path(path).map_err(|e| Unparsed {
        span: span(0, 0),
        message: e.to_string(),
    })?;
    let alloc = Allocator::default();
    let ret = oxc_parser::Parser::new(&alloc, src, ty).parse();
    if let Some(e) = ret.diagnostics.errors().next() {
        let at = e.labels.first().map_or(span(0, 0), |l| {
            let start = l.offset() as usize;
            span(start, start + l.len() as usize)
        });
        return Err(Unparsed {
            span: at,
            message: e.message.to_string(),
        });
    }
    let mut c = Collector { out: Vec::new() };
    c.visit_program(&ret.program);
    Ok(c.out)
}

struct Collector {
    out: Vec<Site>,
}

impl Collector {
    fn push(&mut self, kind: SiteKind, text: &str, at: oxc_span::Span) {
        self.out.push(Site {
            kind,
            text: text.to_string(),
            span: span(at.start as usize, at.end as usize),
        });
    }

    fn source(&mut self, s: &StringLiteral) {
        self.push(SiteKind::Path, &s.value.display().to_string(), s.span);
    }
}

impl<'a> Visit<'a> for Collector {
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        self.source(&it.source);
        walk::walk_import_declaration(self, it);
    }

    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        self.source(&it.source);
        walk::walk_export_all_declaration(self, it);
    }

    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        self.source(&it.source);
        walk::walk_export_from_declaration(self, it);
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        if let Expression::StringLiteral(s) = &it.source {
            self.source(s);
        }
        walk::walk_import_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(callee) = &it.callee
            && callee.name == "require"
            && let Some(Argument::StringLiteral(s)) = it.arguments.first()
        {
            self.source(s);
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        self.push(SiteKind::Str, &it.value.display().to_string(), it.span);
    }

    fn visit_template_element(&mut self, it: &TemplateElement<'a>) {
        if let Some(cooked) = &it.value.cooked {
            self.push(SiteKind::Str, &cooked.display().to_string(), it.span);
        }
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.push(SiteKind::Ident, it.name.as_str(), it.span);
    }

    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        self.push(SiteKind::Ident, it.name.as_str(), it.span);
    }

    fn visit_identifier_name(&mut self, it: &IdentifierName<'a>) {
        self.push(SiteKind::Ident, it.name.as_str(), it.span);
    }
}
