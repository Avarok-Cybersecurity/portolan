//! An adapter's `facts` against the facts its ports declare: all stated, none extra, each of
//! the declared type.

use crate::NamedType;
use crate::ctx::Ctx;
use crate::ir::{Adapter, Loc, Port, Prim, Ty, TypeDef};
use crate::lit;
use portolan_syntax::ast::{self, Value};
use portolan_syntax::{Code, FileId};
use std::collections::BTreeMap;

/// Every fact the implemented ports declare is stated once, with a value of the declared type.
pub fn check_facts(
    ctx: &mut Ctx<'_>,
    file: FileId,
    a: &ast::Adapter,
    ad: &Adapter,
    ports: &BTreeMap<String, Port>,
    types: &BTreeMap<String, NamedType>,
) {
    let declared: Vec<_> = ad
        .implements
        .iter()
        .filter_map(|p| ports.get(p))
        .flat_map(|p| p.facts.iter())
        .collect();
    for f in &declared {
        let given = ad.facts.iter().find(|(k, _)| *k == f.name);
        let Some((_, v)) = given else {
            let loc = Loc {
                file,
                span: a.name.span,
            };
            let msg = format!("adapter `{}` does not state fact `{}`", ad.name, f.name);
            ctx.error_hint(
                Code::BadFact,
                msg,
                loc,
                "missing fact",
                "facts have no defaults; state every one",
            );
            continue;
        };
        if !fits(&f.ty.ty, v, types) {
            let msg = format!("fact `{}` does not fit its declared type", f.name);
            ctx.error(
                Code::BadFact,
                msg,
                Loc {
                    file,
                    span: v.span(),
                },
                "wrong type",
            );
        }
    }
    for (k, v) in &ad.facts {
        if !declared.iter().any(|f| f.name == *k) {
            let msg = format!("`{k}` is not a fact of any port `{}` implements", ad.name);
            ctx.error(
                Code::BadFact,
                msg,
                Loc {
                    file,
                    span: v.span(),
                },
                "undeclared fact",
            );
        }
    }
}

fn fits(ty: &Ty, v: &Value, types: &BTreeMap<String, NamedType>) -> bool {
    match (ty, v) {
        (Ty::Prim(Prim::Bool), Value::Ident(i)) => i.text == "true" || i.text == "false",
        (Ty::Prim(Prim::F64), Value::Number(n)) => lit::float(&n.text).is_some(),
        (Ty::Prim(Prim::Duration), Value::Number(n)) => lit::duration_ms(&n.text).is_some(),
        (Ty::Prim(Prim::U8 | Prim::U16 | Prim::U32 | Prim::U64 | Prim::I64), Value::Number(n)) => {
            lit::unsigned(&n.text).is_some()
        }
        (Ty::Prim(Prim::String), Value::Str(..)) => true,
        (Ty::List(inner), Value::List(items, _)) => items.iter().all(|i| fits(&inner.ty, i, types)),
        (Ty::Named(key), _) => match types.get(key).map(|t| &t.def) {
            Some(TypeDef::Alias { target, .. }) => fits(&target.ty, v, types),
            Some(TypeDef::Enum { variants }) => match v {
                Value::Ident(i) => variants
                    .iter()
                    .any(|x| lit::snake(&x.name) == lit::snake(&i.text)),
                _ => false,
            },
            _ => true,
        },
        (Ty::Error, _) => true,
        _ => false,
    }
}
