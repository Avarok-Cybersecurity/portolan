//! Lowering ports: operations with their requirements, facts, semantics, health and suite.

use crate::ModelOptions;
use crate::ctx::Ctx;
use crate::decls::{check_error_enum, lower_fields};
use crate::ir::{Field, Loc, Op, Port};
use crate::observe::lower_observe;
use crate::port_parts::{check_probe, lower_suite};
use crate::reqs::lower_requirements;
use crate::types::{Site, lower_ty, require_class};
use portolan_syntax::ast::{self, OpKind, PortItem};
use portolan_syntax::{Code, FileId};

pub fn lower_port(
    ctx: &mut Ctx<'_>,
    file: FileId,
    package: &str,
    p: &ast::Port,
    opts: &ModelOptions,
) -> Port {
    let loc = Loc {
        file,
        span: p.name.span,
    };
    let mut port = Port {
        name: p.name.text.clone(),
        version: p.version,
        package: package.to_string(),
        doc: p.doc.clone(),
        fails_closed: false,
        is_static: false,
        ops: Vec::new(),
        facts: Vec::new(),
        semantics: Vec::new(),
        metrics: Vec::new(),
        spans: Vec::new(),
        probe: None,
        degraded_when: Vec::new(),
        suite: None,
        loc,
    };
    for a in &p.annos {
        match a.name.text.as_str() {
            "fails_closed" => port.fails_closed = true,
            "static" => port.is_static = true,
            other => {
                let msg = format!("`@{other}` is not a port annotation");
                let aloc = Loc { file, span: a.span };
                ctx.error_hint(
                    Code::BadAnnotation,
                    msg,
                    aloc,
                    "unknown here",
                    "ports take @fails_closed or @static",
                );
            }
        }
    }
    let mut observe: Option<&Vec<ast::Signal>> = None;
    let mut suite_seen = false;
    for item in &p.items {
        match item {
            PortItem::Op(op) => {
                let lowered = lower_op(ctx, file, &port.name, op);
                if port.ops.iter().any(|o| o.name == lowered.name) {
                    let msg = format!("port `{}` declares `{}` twice", port.name, lowered.name);
                    ctx.error(
                        Code::DuplicateEntry,
                        msg,
                        lowered.loc,
                        "duplicate operation",
                    );
                } else {
                    port.ops.push(lowered);
                }
            }
            PortItem::Facts(fields, span) => {
                once(
                    ctx,
                    !port.facts.is_empty(),
                    "facts",
                    Loc { file, span: *span },
                );
                port.facts =
                    lower_fields(ctx, file, fields, &format!("the facts of `{}`", port.name));
            }
            PortItem::Semantics(rules, _) => {
                for r in rules {
                    if port.semantics.iter().any(|(n, _)| *n == r.name.text) {
                        let rloc = Loc {
                            file,
                            span: r.name.span,
                        };
                        ctx.error(
                            Code::DuplicateEntry,
                            format!("semantic rule `{}` is declared twice", r.name.text),
                            rloc,
                            "duplicate",
                        );
                    } else {
                        port.semantics.push((r.name.text.clone(), r.text.clone()));
                    }
                }
            }
            PortItem::Observe(signals, span) => {
                once(ctx, observe.is_some(), "observe", Loc { file, span: *span });
                observe = Some(signals);
            }
            PortItem::Health(h) => {
                port.probe = h.probe.clone();
                port.degraded_when = h.degraded_when.clone();
            }
            PortItem::Suite(s) => {
                once(ctx, suite_seen, "suite", Loc { file, span: s.span });
                suite_seen = true;
                port.suite = lower_suite(ctx, file, s);
            }
        }
    }
    if let Some(signals) = observe {
        let fields: Vec<Field> = port
            .ops
            .iter()
            .flat_map(|o| o.params.clone())
            .chain(port.facts.clone())
            .collect();
        let (metrics, spans) = lower_observe(ctx, file, &port, &fields, signals, opts);
        port.metrics = metrics;
        port.spans = spans;
    }
    check_probe(ctx, file, &port);
    if !suite_seen {
        let hint = "add `suite \"path/to/suite\" { runner: \"cargo\", manifest: \"cases.json\" }`";
        ctx.error_hint(
            Code::MissingSuite,
            format!("port `{}` has no contract suite", port.name),
            loc,
            "no suite",
            hint,
        );
    }
    if observe.is_none() {
        let hint = "add `observe { }`; the shared duration/active/health family is implied, add port-specific signals inside";
        ctx.error_hint(
            Code::MissingObserve,
            format!("port `{}` has no observe declaration", port.name),
            loc,
            "no observe",
            hint,
        );
    }
    port
}

fn once(ctx: &mut Ctx<'_>, seen: bool, what: &str, loc: Loc) {
    if seen {
        ctx.error(
            Code::DuplicateEntry,
            format!("a port has one `{what}` block"),
            loc,
            "second block",
        );
    }
}

fn lower_op(ctx: &mut Ctx<'_>, file: FileId, port: &str, op: &ast::Op) -> Op {
    let owner = format!("operation `{port}.{}`", op.name.text);
    let params = lower_fields(ctx, file, &op.params, &owner);
    let ret = op.ret.as_ref().map(|r| {
        let (u, _) = lower_ty(ctx, file, r, Site::Use);
        require_class(
            ctx,
            &u,
            Loc { file, span: r.span },
            &format!("the result of {owner}"),
        );
        u
    });
    let error = op.error.as_ref().and_then(|e| {
        let eloc = Loc { file, span: e.span };
        match ctx.resolve(file, &e.text) {
            Some(key) => {
                check_error_enum(ctx, &key, eloc);
                Some(key)
            }
            None => {
                ctx.error(
                    Code::UnknownType,
                    format!("no type named `{}` is declared or imported", e.text),
                    eloc,
                    "unknown type",
                );
                None
            }
        }
    });
    let req = lower_requirements(ctx, file, op, &params);
    Op {
        name: op.name.text.clone(),
        hook: op.kind == OpKind::Hook,
        doc: op.doc.clone(),
        params,
        ret,
        error,
        req,
        loc: Loc {
            file,
            span: op.name.span,
        },
    }
}
