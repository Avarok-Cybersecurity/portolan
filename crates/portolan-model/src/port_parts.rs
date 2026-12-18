//! The health probe and the contract suite of a port.

use crate::ctx::Ctx;
use crate::ir::{Loc, Port, Suite};
use portolan_syntax::ast::{self, Value};
use portolan_syntax::{Code, FileId};

pub fn check_probe(ctx: &mut Ctx<'_>, file: FileId, port: &Port) {
    let Some(probe) = &port.probe else { return };
    let ploc = Loc {
        file,
        span: probe.span(),
    };
    let target = match probe {
        Value::Call(name, _, _) => port.ops.iter().find(|o| o.name == name.text),
        _ => None,
    };
    match target {
        Some(op) if op.req.readonly => {}
        Some(op) => {
            let msg = format!("the probe calls `{}`, which is not @readonly", op.name);
            ctx.error_hint(
                Code::BadProbe,
                msg,
                ploc,
                "not read-only",
                "a health probe must not change anything",
            );
        }
        None => {
            let msg = format!("the probe must call an operation of `{}`", port.name);
            ctx.error(Code::BadProbe, msg, ploc, "no such operation");
        }
    }
}

pub fn lower_suite(ctx: &mut Ctx<'_>, file: FileId, s: &ast::Suite) -> Option<Suite> {
    let get = |k: &str| {
        s.entries
            .iter()
            .find(|(key, _)| key.text == k)
            .and_then(|(_, v)| match v {
                Value::Str(text, _) => Some(text.clone()),
                _ => None,
            })
    };
    match (get("runner"), get("manifest")) {
        (Some(runner), Some(manifest)) => Some(Suite {
            path: s.path.clone(),
            runner,
            manifest,
            loc: Loc {
                file,
                span: s.path_span,
            },
        }),
        _ => {
            let loc = Loc { file, span: s.span };
            let hint = "write `{ runner: \"cargo\", manifest: \"cases.json\" }`";
            ctx.error_hint(
                Code::BadSuite,
                "a suite needs string `runner` and `manifest` entries",
                loc,
                "incomplete",
                hint,
            );
            None
        }
    }
}
