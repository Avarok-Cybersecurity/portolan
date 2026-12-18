//! Operation requirements (`@idempotent`, `@ordering`, `@durability`, `@timeout`, `@delivery`,
//! `@readonly`). Each one later requires a case in the port's suite.

use crate::ctx::Ctx;
use crate::ir::{Delivery, Durability, Field, Loc, Ordering, Requirements};
use crate::lit;
use portolan_syntax::ast::{self, Anno, CmpOp, Value};
use portolan_syntax::{Code, FileId};

pub fn lower_requirements(
    ctx: &mut Ctx<'_>,
    file: FileId,
    op: &ast::Op,
    params: &[Field],
) -> Requirements {
    let mut req = Requirements::default();
    for a in &op.annos {
        let loc = Loc { file, span: a.span };
        let ok = match a.name.text.as_str() {
            "idempotent" => named_idents(a, "by").map(|names| {
                check_params(ctx, loc, &op.name.text, params, &names);
                req.idempotent_by = Some(names);
            }),
            "ordering" => named_idents(a, "per")
                .and_then(|v| match v.as_slice() {
                    [k] if k == "none" => Some((Ordering::None, None)),
                    [k] if k == "actor" => Some((Ordering::Actor, None)),
                    [k] => {
                        check_params(ctx, loc, &op.name.text, params, std::slice::from_ref(k));
                        Some((Ordering::Param, Some(k.clone())))
                    }
                    _ => None,
                })
                .map(|o| req.ordering = Some(o)),
            "durability" => durability(a).map(|d| req.durability = Some(d)),
            "timeout" => match single(a) {
                Some(Value::Number(n)) => {
                    lit::duration_ms(&n.text).map(|ms| req.timeout_ms = Some(ms))
                }
                _ => None,
            },
            "delivery" => match single(a) {
                Some(Value::Ident(i)) => match i.text.as_str() {
                    "at_least_once" => Some(Delivery::AtLeastOnce),
                    "at_most_once" => Some(Delivery::AtMostOnce),
                    "exactly_once" => Some(Delivery::ExactlyOnce),
                    _ => None,
                }
                .map(|d| req.delivery = Some(d)),
                _ => None,
            },
            "readonly" if a.args.is_empty() => {
                req.readonly = true;
                Some(())
            }
            other => {
                let msg = format!("`@{other}` is not an operation annotation");
                let hint = "operations take @idempotent @ordering @durability @timeout @delivery @readonly";
                ctx.error_hint(Code::BadAnnotation, msg, loc, "unknown here", hint);
                Some(())
            }
        };
        if ok.is_none() {
            let msg = format!("`@{}` has invalid arguments", a.name.text);
            ctx.error_hint(
                Code::BadAnnotation,
                msg,
                loc,
                "invalid arguments",
                usage(&a.name.text),
            );
        }
    }
    req
}

fn usage(name: &str) -> &'static str {
    match name {
        "idempotent" => "write @idempotent(by: param, other_param)",
        "ordering" => "write @ordering(per: param | actor | none)",
        "durability" => "write @durability(ack: durable) or @durability(ack: eventual(<=60s))",
        "timeout" => "write @timeout(30s)",
        "delivery" => "write @delivery(at_least_once | at_most_once | exactly_once)",
        _ => "this annotation takes no arguments",
    }
}

fn check_params(ctx: &mut Ctx<'_>, loc: Loc, op: &str, params: &[Field], names: &[String]) {
    for n in names {
        if !params.iter().any(|p| &p.name == n) {
            let msg = format!("`{op}` has no parameter `{n}`");
            ctx.error(Code::UnknownParam, msg, loc, "unknown parameter");
        }
    }
}

fn single(a: &Anno) -> Option<&Value> {
    crate::types::single_value(a)
}

/// `name: a, b` as identifiers.
fn named_idents(a: &Anno, key: &str) -> Option<Vec<String>> {
    let [arg] = a.args.as_slice() else {
        return None;
    };
    if arg.name.as_ref().map(|n| n.text.as_str()) != Some(key) {
        return None;
    }
    arg.values
        .iter()
        .map(|v| match v {
            Value::Ident(i) => Some(i.text.clone()),
            _ => None,
        })
        .collect()
}

fn durability(a: &Anno) -> Option<Durability> {
    let [arg] = a.args.as_slice() else {
        return None;
    };
    if arg.name.as_ref().map(|n| n.text.as_str()) != Some("ack") {
        return None;
    }
    match arg.values.as_slice() {
        [Value::Ident(i)] if i.text == "durable" => Some(Durability::Durable),
        [Value::Call(f, args, _)] if f.text == "eventual" => match args.as_slice() {
            [Value::Bound(CmpOp::Le, inner, _)] => match inner.as_ref() {
                Value::Number(n) => lit::duration_ms(&n.text).map(Durability::EventualWithin),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}
