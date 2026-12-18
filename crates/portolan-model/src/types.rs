//! Lowering type uses: resolving names, applying refinements, and propagating privacy classes.

use crate::ctx::{Ctx, DefAst};
use crate::ir::{Class, Loc, Prim, Refinements, Ty, TyUse};
use crate::lit;
use portolan_syntax::Code;
use portolan_syntax::FileId;
use portolan_syntax::ast::{Anno, TypeRef, Value};

/// Where annotations appear; aliases may also be `@hideable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Use,
    Alias,
}

pub fn lower_ty(ctx: &mut Ctx<'_>, file: FileId, tr: &TypeRef, site: Site) -> (TyUse, bool) {
    let (ty, inner) = lower_base(ctx, file, tr);
    let mut u = TyUse {
        ty,
        class: None,
        refine: Refinements::default(),
        deployment: false,
        shared: false,
        optional: false,
        class_invalid: false,
    };
    let (explicit, hideable) = apply_annos(ctx, file, &tr.annos, &mut u, site);
    u.class = explicit.or(inner);
    (u, hideable)
}

fn lower_base(ctx: &mut Ctx<'_>, file: FileId, tr: &TypeRef) -> (Ty, Option<Class>) {
    let loc = Loc {
        file,
        span: tr.name.span,
    };
    let prim = match tr.name.text.as_str() {
        "bool" => Some(Prim::Bool),
        "u8" => Some(Prim::U8),
        "u16" => Some(Prim::U16),
        "u32" => Some(Prim::U32),
        "u64" => Some(Prim::U64),
        "i64" => Some(Prim::I64),
        "f64" => Some(Prim::F64),
        "string" => Some(Prim::String),
        "bytes" => Some(Prim::Bytes),
        "duration" => Some(Prim::Duration),
        _ => None,
    };
    let arity = match tr.name.text.as_str() {
        "list" | "option" | "stream" => 1,
        "map" => 2,
        _ => 0,
    };
    if tr.args.len() != arity {
        let msg = format!(
            "`{}` takes {arity} type argument(s), found {}",
            tr.name.text,
            tr.args.len()
        );
        ctx.error(
            Code::UnknownType,
            msg,
            loc,
            "wrong number of type arguments",
        );
        return (Ty::Error, None);
    }
    if let Some(p) = prim {
        return (Ty::Prim(p), None);
    }
    let args: Vec<TyUse> = tr
        .args
        .iter()
        .map(|a| lower_ty(ctx, file, a, Site::Use).0)
        .collect();
    let boxed = |i: usize| Box::new(args[i].clone());
    match tr.name.text.as_str() {
        "list" => return (Ty::List(boxed(0)), args[0].class),
        "option" => return (Ty::Option(boxed(0)), args[0].class),
        "stream" => return (Ty::Stream(boxed(0)), args[0].class),
        "map" => return (Ty::Map(boxed(0), boxed(1)), args[1].class),
        _ => {}
    }
    match ctx.resolve(file, &tr.name.text) {
        Some(key) => {
            let class = class_of_key(ctx, &key);
            (Ty::Named(key), class)
        }
        None => {
            let msg = format!("no type named `{}` is declared or imported", tr.name.text);
            let hint = "declare it in this package, or import it with `use pkg.{Name};`";
            ctx.error_hint(Code::UnknownType, msg, loc, "unknown type", hint);
            (Ty::Error, None)
        }
    }
}

/// The class a named type carries: an alias's own or inherited class; `enum` for an enum whose
/// variants carry no fields (its values are a closed set); none for containers.
pub fn class_of_key(ctx: &mut Ctx<'_>, key: &str) -> Option<Class> {
    if let Some(c) = ctx.class_memo.get(key) {
        return *c;
    }
    ctx.class_memo.insert(key.to_string(), None);
    let def = ctx.defs.get(key)?.clone();
    let class = match def.ast {
        DefAst::Alias(a) => {
            let explicit = a.ty.annos.iter().find(|x| x.name.text == "class");
            match explicit
                .and_then(single_ident)
                .and_then(|s| Class::parse(&s))
            {
                Some(c) => Some(c),
                None => lower_base(ctx, def.file, &a.ty).1,
            }
        }
        DefAst::Enum(e) if e.variants.iter().all(|v| v.fields.is_empty()) => Some(Class::Enum),
        _ => None,
    };
    ctx.class_memo.insert(key.to_string(), class);
    class
}

/// A record, an enum with payloads, or a collection of those: classified by its own fields.
pub fn is_container(ctx: &Ctx<'_>, ty: &Ty) -> bool {
    match ty {
        Ty::Named(key) => match ctx.defs.get(key).map(|d| d.ast) {
            Some(DefAst::Record(_)) => true,
            Some(DefAst::Enum(e)) => e.variants.iter().any(|v| !v.fields.is_empty()),
            _ => false,
        },
        Ty::List(t) | Ty::Option(t) | Ty::Stream(t) | Ty::Map(_, t) => is_container(ctx, &t.ty),
        Ty::Prim(_) | Ty::Error => false,
    }
}

/// Reports a leaf value without a privacy class.
pub fn require_class(ctx: &mut Ctx<'_>, u: &TyUse, loc: Loc, what: &str) {
    if u.class.is_some() || u.class_invalid || u.ty == Ty::Error || is_container(ctx, &u.ty) {
        return;
    }
    let msg = format!("{what} has no privacy class");
    let hint = "add one of @class(secret|content|personal|id|host|count|enum); there is no default";
    ctx.error_hint(Code::UnclassifiedLeaf, msg, loc, "unclassified", hint);
}

fn apply_annos(
    ctx: &mut Ctx<'_>,
    file: FileId,
    annos: &[Anno],
    u: &mut TyUse,
    site: Site,
) -> (Option<Class>, bool) {
    let mut class = None;
    let mut hideable = false;
    for a in annos {
        let loc = Loc { file, span: a.span };
        let ok = match a.name.text.as_str() {
            "class" => match single_ident(a).and_then(|s| Class::parse(&s)) {
                Some(c) => {
                    class = Some(c);
                    true
                }
                None => {
                    u.class_invalid = true;
                    let msg =
                        "`@class` takes one of secret, content, personal, id, host, count, enum";
                    ctx.error(Code::BadAnnotation, msg, loc, "unknown class");
                    true
                }
            },
            "len" => num_range(a)
                .map(|(lo, hi)| u.refine.len = Some((lo as u64, hi as u64)))
                .is_some(),
            "range" => num_range(a).map(|r| u.refine.range = Some(r)).is_some(),
            "unit" => single_str(a).map(|s| u.refine.unit = Some(s)).is_some(),
            "pattern" => match single_str(a) {
                Some(p) if regex::Regex::new(&p).is_ok() => {
                    u.refine.pattern = Some(p);
                    true
                }
                Some(_) => {
                    ctx.error(
                        Code::BadPattern,
                        "this pattern is not a valid regular expression",
                        loc,
                        "invalid",
                    );
                    true
                }
                None => false,
            },
            "deployment" => flag(a, &mut u.deployment),
            "shared" => flag(a, &mut u.shared),
            "optional" => flag(a, &mut u.optional),
            "hideable" if site == Site::Alias => flag(a, &mut hideable),
            _ => {
                let msg = format!("`@{}` is not a type annotation", a.name.text);
                let hint = "type annotations: @class @len @range @pattern @unit @deployment @shared @optional, and @hideable on type aliases";
                ctx.error_hint(Code::BadAnnotation, msg, loc, "unknown here", hint);
                continue;
            }
        };
        if !ok {
            let msg = format!("`@{}` has invalid arguments", a.name.text);
            ctx.error(Code::BadAnnotation, msg, loc, "invalid arguments");
        }
    }
    (class, hideable)
}

fn flag(a: &Anno, slot: &mut bool) -> bool {
    *slot = true;
    a.args.is_empty()
}

pub fn single_value(a: &Anno) -> Option<&Value> {
    match a.args.as_slice() {
        [arg] if arg.name.is_none() && arg.values.len() == 1 => arg.values.first(),
        _ => None,
    }
}

pub fn single_ident(a: &Anno) -> Option<String> {
    match single_value(a)? {
        Value::Ident(i) => Some(i.text.clone()),
        _ => None,
    }
}

fn single_str(a: &Anno) -> Option<String> {
    match single_value(a)? {
        Value::Str(s, _) => Some(s.clone()),
        _ => None,
    }
}

fn num_range(a: &Anno) -> Option<(f64, f64)> {
    let Value::Range(lo, hi, _) = single_value(a)? else {
        return None;
    };
    let (Value::Number(lo), Value::Number(hi)) = (lo.as_ref(), hi.as_ref()) else {
        return None;
    };
    let (lo, hi) = (lit::float(&lo.text)?, lit::float(&hi.text)?);
    (lo <= hi).then_some((lo, hi))
}
