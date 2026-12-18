//! Rust sources through `syn`. Test-only items (`#[cfg(test)]`, `#[test]`) and attributes
//! (doc comments included) are skipped: they never ship.

use crate::site::{Site, SiteKind, Unparsed, span};
use proc_macro2::{Span as PSpan, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Item, UseTree};

pub fn sites(src: &str) -> Result<Vec<Site>, Unparsed> {
    let parsed = syn::parse_file(src);
    let out = match parsed {
        Ok(file) => {
            let mut v = Collector { out: Vec::new() };
            v.visit_file(&file);
            Ok(v.out)
        }
        Err(e) => {
            let r = e.span().byte_range();
            Err(Unparsed {
                span: span(r.start, r.end),
                message: e.to_string(),
            })
        }
    };
    proc_macro2::extra::invalidate_current_thread_spans();
    out
}

struct Collector {
    out: Vec<Site>,
}

impl Collector {
    fn push(&mut self, kind: SiteKind, text: String, at: PSpan) {
        let r = at.byte_range();
        self.out.push(Site {
            kind,
            text,
            span: span(r.start, r.end),
        });
    }

    /// `start` is where the written path began, so a finding covers all of `a::b::C` (inside a
    /// `{…}` group, the item's own path).
    fn use_tree(&mut self, prefix: &str, start: Option<PSpan>, tree: &UseTree) {
        let join = |name: &str| {
            if prefix.is_empty() {
                name.to_string()
            } else {
                format!("{prefix}::{name}")
            }
        };
        let whole = |end: PSpan| start.and_then(|s| s.join(end)).unwrap_or(end);
        match tree {
            UseTree::Path(p) => {
                let start = start.or(Some(p.ident.span()));
                self.use_tree(&join(&p.ident.to_string()), start, &p.tree);
            }
            UseTree::Name(n) => self.push(
                SiteKind::Path,
                join(&n.ident.to_string()),
                whole(n.ident.span()),
            ),
            UseTree::Rename(r) => self.push(
                SiteKind::Path,
                join(&r.ident.to_string()),
                whole(r.ident.span()),
            ),
            UseTree::Glob(g) => {
                self.push(SiteKind::Path, prefix.to_string(), whole(g.star_token.span))
            }
            UseTree::Group(g) => g.items.iter().for_each(|t| self.use_tree(prefix, None, t)),
        }
    }

    fn tokens(&mut self, tokens: proc_macro2::TokenStream) {
        for t in tokens {
            match t {
                TokenTree::Group(g) => self.tokens(g.stream()),
                TokenTree::Ident(i) => self.push(SiteKind::Ident, i.to_string(), i.span()),
                TokenTree::Literal(l) => {
                    if let Ok(s) = syn::parse_str::<syn::LitStr>(&l.to_string()) {
                        self.push(SiteKind::Str, s.value(), l.span());
                    }
                }
                TokenTree::Punct(_) => {}
            }
        }
    }
}

fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("test")
            || (a.path().is_ident("cfg") && a.parse_args::<syn::Ident>().is_ok_and(|i| i == "test"))
    })
}

fn attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::ExternCrate(i) => &i.attrs,
        Item::Fn(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::TraitAlias(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        _ => &[],
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item(&mut self, item: &'ast Item) {
        if !test_only(attrs(item)) {
            visit::visit_item(self, item);
        }
    }

    fn visit_attribute(&mut self, _: &'ast Attribute) {}

    fn visit_item_use(&mut self, u: &'ast syn::ItemUse) {
        self.use_tree("", None, &u.tree);
    }

    fn visit_item_extern_crate(&mut self, e: &'ast syn::ItemExternCrate) {
        self.push(SiteKind::Path, e.ident.to_string(), e.ident.span());
    }

    /// A crate reached without `use` is written `krate::item` or `::krate`. A lone segment is a
    /// local, a parameter or something already imported (and reported at its `use`).
    fn visit_path(&mut self, p: &'ast syn::Path) {
        if p.segments.len() > 1 || p.leading_colon.is_some() {
            let text: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
            self.push(SiteKind::Path, text.join("::"), p.span());
        }
        visit::visit_path(self, p);
    }

    fn visit_ident(&mut self, i: &'ast proc_macro2::Ident) {
        self.push(SiteKind::Ident, i.to_string(), i.span());
    }

    fn visit_lit_str(&mut self, s: &'ast syn::LitStr) {
        self.push(SiteKind::Str, s.value(), s.span());
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        visit::visit_path(self, &m.path);
        self.tokens(m.tokens.clone());
    }
}
