//! Lowering named types: aliases, records and enums, with their leaf-class requirements.

use crate::ctx::{Ctx, DefAst};
use crate::ir::{Field, Loc, NamedType, TypeDef, Variant};
use crate::types::{Site, lower_ty, require_class};
use portolan_syntax::Code;
use portolan_syntax::FileId;
use portolan_syntax::ast;
use std::collections::BTreeMap;

pub fn lower_types(ctx: &mut Ctx<'_>) -> BTreeMap<String, NamedType> {
    let defs: Vec<_> = ctx
        .defs
        .iter()
        .map(|(k, d)| (k.clone(), d.clone()))
        .collect();
    let mut out = BTreeMap::new();
    for (key, d) in defs {
        let (doc, def, span) = match d.ast {
            DefAst::Alias(a) => {
                let (target, hideable) = lower_ty(ctx, d.file, &a.ty, Site::Alias);
                let what = format!("type `{}`", a.name.text);
                require_class(
                    ctx,
                    &target,
                    Loc {
                        file: d.file,
                        span: a.name.span,
                    },
                    &what,
                );
                (
                    a.doc.clone(),
                    TypeDef::Alias { target, hideable },
                    a.name.span,
                )
            }
            DefAst::Record(r) => {
                let fields =
                    lower_fields(ctx, d.file, &r.fields, &format!("record `{}`", r.name.text));
                (r.doc.clone(), TypeDef::Record { fields }, r.name.span)
            }
            DefAst::Enum(e) => {
                let variants = e
                    .variants
                    .iter()
                    .map(|v| lower_variant(ctx, d.file, &e.name.text, v))
                    .collect();
                (e.doc.clone(), TypeDef::Enum { variants }, e.name.span)
            }
        };
        let loc = Loc { file: d.file, span };
        out.insert(
            key,
            NamedType {
                name: d.name,
                package: d.package,
                doc,
                def,
                loc,
            },
        );
    }
    out
}

/// Lowers a field list, requiring a class on every leaf and refusing duplicate names.
pub fn lower_fields(
    ctx: &mut Ctx<'_>,
    file: FileId,
    fields: &[ast::Field],
    owner: &str,
) -> Vec<Field> {
    let mut out: Vec<Field> = Vec::new();
    for f in fields {
        let loc = Loc {
            file,
            span: f.name.span,
        };
        if let Some(prev) = out.iter().find(|x| x.name == f.name.text) {
            let msg = format!("{owner} has two fields named `{}`", f.name.text);
            let first = portolan_syntax::Label::new(prev.loc.file, prev.loc.span, "first here");
            ctx.error(Code::DuplicateEntry, msg, loc, "duplicate");
            if let Some(d) = ctx.diags.last_mut() {
                d.secondary.push(first);
            }
            continue;
        }
        let (ty, _) = lower_ty(ctx, file, &f.ty, Site::Use);
        require_class(
            ctx,
            &ty,
            Loc { file, span: f.span },
            &format!("field `{}` of {owner}", f.name.text),
        );
        out.push(Field {
            name: f.name.text.clone(),
            doc: f.doc.clone(),
            ty,
            loc,
        });
    }
    out
}

fn lower_variant(ctx: &mut Ctx<'_>, file: FileId, owner: &str, v: &ast::Variant) -> Variant {
    let mut retryable = false;
    for a in &v.annos {
        match a.name.text.as_str() {
            "retryable" => retryable = true,
            "final" => {}
            other => {
                let msg = format!("`@{other}` is not a variant annotation");
                let loc = Loc { file, span: a.span };
                ctx.error_hint(
                    Code::BadAnnotation,
                    msg,
                    loc,
                    "unknown here",
                    "variants take @retryable or @final",
                );
            }
        }
    }
    let what = format!("variant `{owner}::{}`", v.name.text);
    Variant {
        name: v.name.text.clone(),
        doc: v.doc.clone(),
        fields: lower_fields(ctx, file, &v.fields, &what),
        retryable,
        loc: Loc {
            file,
            span: v.name.span,
        },
    }
}

/// Error enums: each variant must say how callers treat it, exactly once.
pub fn check_error_enum(ctx: &mut Ctx<'_>, key: &str, use_loc: Loc) {
    let Some(d) = ctx.defs.get(key).cloned() else {
        return;
    };
    let DefAst::Enum(e) = d.ast else {
        let msg = format!("`{}` is not an enum, so it cannot be an error type", d.name);
        ctx.error(Code::ErrorNotEnum, msg, use_loc, "not an enum");
        return;
    };
    for v in &e.variants {
        let n = v
            .annos
            .iter()
            .filter(|a| matches!(a.name.text.as_str(), "retryable" | "final"))
            .count();
        if n != 1 {
            let msg = format!(
                "error variant `{}::{}` must be exactly one of @retryable or @final",
                e.name.text, v.name.text
            );
            let loc = Loc {
                file: d.file,
                span: v.name.span,
            };
            let hint = "callers decide whether to retry from this; there is no default";
            ctx.error_hint(Code::ErrorVariantClass, msg, loc, "ambiguous", hint);
        }
    }
}
