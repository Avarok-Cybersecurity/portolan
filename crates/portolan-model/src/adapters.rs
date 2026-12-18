//! Lowering adapters: which ports they implement, where their code lives, which vendor they
//! wrap, their parameters, secrets and facts.

use crate::NamedType;
use crate::ctx::Ctx;
use crate::decls::lower_fields;
use crate::facts::check_facts;
use crate::ir::{Adapter, Class, Lang, Loc, Port, Secret};
use portolan_syntax::ast::{self, AdapterItem};
use portolan_syntax::{Code, FileId};
use std::collections::BTreeMap;

pub fn lower_adapter(
    ctx: &mut Ctx<'_>,
    file: FileId,
    a: &ast::Adapter,
    ports: &BTreeMap<String, Port>,
    types: &BTreeMap<String, NamedType>,
) -> Option<Adapter> {
    let loc = Loc {
        file,
        span: a.name.span,
    };
    let mut implements = Vec::new();
    for r in &a.implements {
        let rloc = Loc { file, span: r.span };
        match ports.get(&r.name.text) {
            Some(p) if p.version == r.version => implements.push(r.name.text.clone()),
            Some(p) => {
                let msg = format!(
                    "`{}` is declared at version {}, not {}",
                    p.name, p.version, r.version
                );
                ctx.error(Code::UnknownPort, msg, rloc, "wrong version");
            }
            None => ctx.error(
                Code::UnknownPort,
                format!("no port named `{}` is declared", r.name.text),
                rloc,
                "unknown port",
            ),
        }
    }
    for anno in &a.annos {
        let aloc = Loc {
            file,
            span: anno.span,
        };
        ctx.error(
            Code::BadAnnotation,
            format!("`@{}` is not an adapter annotation", anno.name.text),
            aloc,
            "unknown here",
        );
    }
    let (mut lang, mut module, mut vendor) = (None, None, None);
    let mut out = Adapter {
        name: a.name.text.clone(),
        doc: a.doc.clone(),
        implements,
        lang: Lang::Rust,
        module: String::new(),
        vendor: None,
        params: Vec::new(),
        secrets: Vec::new(),
        facts: Vec::new(),
        provides: Vec::new(),
        planned: false,
        composite: false,
        loc,
    };
    let owner = format!("adapter `{}`", a.name.text);
    for item in &a.items {
        match item {
            AdapterItem::Lang(i) => {
                let l = match i.text.as_str() {
                    "rust" => Some(Lang::Rust),
                    "ts" => Some(Lang::Ts),
                    "js" => Some(Lang::Js),
                    _ => None,
                };
                if l.is_none() {
                    ctx.error(
                        Code::AdapterMissingEntry,
                        "`lang` must be rust, ts or js",
                        Loc { file, span: i.span },
                        "unknown language",
                    );
                }
                set_once(ctx, &mut lang, l.map(|l| (l, i.span)), file, "lang");
            }
            AdapterItem::Module(m, span) => {
                set_once(ctx, &mut module, Some((m.clone(), *span)), file, "module")
            }
            AdapterItem::Vendor(v) => {
                let value = (v.text != "none").then(|| v.text.clone());
                set_once(ctx, &mut vendor, Some((value, v.span)), file, "vendor");
            }
            AdapterItem::Params(fields, _) => out.params = lower_fields(ctx, file, fields, &owner),
            AdapterItem::Secrets(secrets, _) => out.secrets = lower_secrets(ctx, file, secrets),
            AdapterItem::Facts(kvs, _) => {
                out.facts = kvs
                    .iter()
                    .map(|(k, v)| (k.text.clone(), v.clone()))
                    .collect()
            }
            AdapterItem::Provides(kvs, _) => {
                out.provides = kvs
                    .iter()
                    .map(|(k, v)| (k.text.clone(), v.clone()))
                    .collect()
            }
            AdapterItem::Members(_) => out.composite = true,
            AdapterItem::Planned(_) => out.planned = true,
        }
    }
    let mut missing = Vec::new();
    match lang {
        Some((l, _)) => out.lang = l,
        None => missing.push("lang"),
    }
    match module {
        Some((m, _)) => out.module = m,
        None => missing.push("module"),
    }
    match vendor {
        Some((v, _)) => out.vendor = v,
        None => missing.push("vendor"),
    }
    if !missing.is_empty() {
        let msg = format!("{owner} does not state its {}", missing.join(", "));
        let hint = "write `vendor: none;` for an adapter that wraps no third party";
        ctx.error_hint(
            Code::AdapterMissingEntry,
            msg,
            loc,
            "incomplete adapter",
            hint,
        );
    }
    check_facts(ctx, file, a, &out, ports, types);
    Some(out)
}

fn set_once<T>(
    ctx: &mut Ctx<'_>,
    slot: &mut Option<(T, portolan_syntax::Span)>,
    v: Option<(T, portolan_syntax::Span)>,
    file: FileId,
    what: &str,
) {
    let Some(v) = v else { return };
    if slot.is_some() {
        ctx.error(
            Code::DuplicateEntry,
            format!("`{what}` is given twice"),
            Loc { file, span: v.1 },
            "second value",
        );
        return;
    }
    *slot = Some(v);
}

fn lower_secrets(ctx: &mut Ctx<'_>, file: FileId, secrets: &[ast::SecretDecl]) -> Vec<Secret> {
    let mut out: Vec<Secret> = Vec::new();
    for s in secrets {
        let loc = Loc {
            file,
            span: s.name.span,
        };
        let class = s
            .annos
            .iter()
            .find(|a| a.name.text == "class")
            .and_then(crate::types::single_ident);
        if class.as_deref().and_then(Class::parse) != Some(Class::Secret) {
            let hint = "secrets are named here and never valued; mark them @class(secret)";
            ctx.error_hint(
                Code::SecretNotSecretClass,
                format!("secret `{}` is not @class(secret)", s.name.text),
                loc,
                "not secret",
                hint,
            );
        }
        if out.iter().any(|x| x.name == s.name.text) {
            ctx.error(
                Code::DuplicateEntry,
                format!("secret `{}` is named twice", s.name.text),
                loc,
                "duplicate",
            );
            continue;
        }
        let optional = s.annos.iter().any(|a| a.name.text == "optional");
        out.push(Secret {
            name: s.name.text.clone(),
            optional,
            loc,
        });
    }
    out
}
