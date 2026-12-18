//! The parts of a binding checked beyond its adapter: SLO, tightened requirements, composite
//! members and readiness.

use crate::CheckInputs;
use crate::ptree::{PNode, PVal};
use crate::values::PCx;
use portolan_model::{Adapter, lit};
use portolan_syntax::{Code, Span};

pub fn check_slo(cx: &mut PCx<'_>, slo: &PNode, path: &str) {
    let fields = [
        ("objective", true),
        ("window", true),
        ("indicator", true),
        ("latency_p95_s", false),
    ];
    for (k, required) in fields {
        match slo.get(k) {
            None if required => {
                cx.err(
                    Code::MissingKey,
                    format!("`{path}.{k}` is required"),
                    slo.span,
                    "missing in this SLO",
                );
            }
            None => {}
            Some(v) => match (k, &v.val) {
                ("objective", PVal::Float(f)) if *f > 0.0 && *f <= 1.0 => {}
                ("objective", _) => cx.wrong(
                    v,
                    "a ratio in (0, 1], such as 0.9999",
                    &format!("{path}.objective"),
                ),
                ("window", PVal::Str(s)) if lit::duration_ms(s).is_some() => {}
                ("window", _) => {
                    cx.wrong(v, "a duration such as \"30d\"", &format!("{path}.window"))
                }
                ("indicator", PVal::Str(_)) => {}
                ("latency_p95_s", PVal::Float(_) | PVal::Int(_)) => {}
                _ => cx.wrong(v, "a value of the declared type", &format!("{path}.{k}")),
            },
        }
    }
    for (k, ks, _) in slo.entries() {
        if !fields.iter().any(|(f, _)| f == k) {
            cx.err(
                Code::UnknownKey,
                format!("`{path}.{k}` is not an SLO key"),
                *ks,
                "unknown key",
            );
        }
    }
}

/// `[ports.p.require] op = { timeout = "10s" }`: only ever tighter than the declaration.
pub fn check_require(cx: &mut PCx<'_>, port: &str, req: &PNode, path: &str) {
    let Some(p) = cx.model.ports.get(port) else {
        return;
    };
    for (op_name, ks, v) in req.entries() {
        let Some(op) = p.ops.iter().find(|o| &o.name == op_name) else {
            cx.err(
                Code::LoosenedRequirement,
                format!("`{port}` has no operation `{op_name}`"),
                *ks,
                "unknown operation",
            );
            continue;
        };
        for (k, kks, val) in v.entries() {
            let declared = op.req.timeout_ms;
            match (
                k.as_str(),
                val.as_str().and_then(lit::duration_ms),
                declared,
            ) {
                ("timeout", Some(t), Some(d)) if t <= d => {}
                ("timeout", Some(_), Some(d)) => {
                    let msg = format!(
                        "`{path}.require.{op_name}.timeout` loosens the declared {}",
                        lit::format_ms(d)
                    );
                    cx.err(
                        Code::LoosenedRequirement,
                        msg,
                        val.span,
                        "looser than declared",
                    )
                    .hint = Some("a profile may only tighten requirements".into());
                }
                ("timeout", Some(_), None) => {
                    cx.err(
                        Code::LoosenedRequirement,
                        format!("`{op_name}` declares no timeout to tighten"),
                        *kks,
                        "nothing to tighten",
                    );
                }
                ("timeout", None, _) => cx.wrong(
                    val,
                    "a duration such as \"10s\"",
                    &format!("{path}.require.{op_name}.timeout"),
                ),
                _ => {
                    cx.err(
                        Code::UnknownKey,
                        format!("`{k}` cannot be tightened per profile"),
                        *kks,
                        "unknown requirement",
                    )
                    .hint = Some("expected `timeout`".into());
                }
            }
        }
    }
}

pub fn check_members(
    cx: &mut PCx<'_>,
    port: &str,
    kspan: Span,
    members: Option<&PNode>,
    adapter: &Adapter,
    path: &str,
) {
    match (adapter.composite, members) {
        (false, None) => {}
        (false, Some(m)) => {
            cx.err(
                Code::BadMembers,
                format!(
                    "adapter `{}` is not composite, so it takes no members",
                    adapter.name
                ),
                m.span,
                "not composite",
            );
        }
        (true, None) => {
            cx.err(
                Code::BadMembers,
                format!(
                    "`{path}.members` is required by composite adapter `{}`",
                    adapter.name
                ),
                kspan,
                "missing members",
            );
        }
        (true, Some(m)) => {
            let PVal::Array(items) = &m.val else {
                return cx.wrong(m, "an array of adapter names", &format!("{path}.members"));
            };
            if items.is_empty() {
                cx.err(
                    Code::BadMembers,
                    "a composite needs at least one member",
                    m.span,
                    "empty",
                );
            }
            for item in items {
                let ok = item
                    .as_str()
                    .and_then(|n| cx.model.adapters.get(n))
                    .is_some_and(|a| !a.composite && a.implements.iter().any(|p| p == port));
                if !ok {
                    cx.err(
                        Code::BadMembers,
                        format!("members must be non-composite adapters of `{port}`"),
                        item.span,
                        "not a member adapter",
                    );
                }
            }
        }
    }
}

pub fn check_readiness(
    cx: &mut PCx<'_>,
    port: &str,
    at: Span,
    node: Option<&PNode>,
    adapter: &Adapter,
    inputs: &CheckInputs,
    path: &str,
) {
    if inputs
        .ready
        .contains(&(adapter.name.clone(), port.to_string()))
    {
        return;
    }
    let provisional = node.and_then(|n| {
        let state = n.get("state").and_then(PNode::as_str);
        let expires = n.get("expires").and_then(|e| match &e.val {
            PVal::Date(d) | PVal::Str(d) => Some(d.clone()),
            _ => None,
        });
        (state == Some("provisional"))
            .then_some(expires)
            .flatten()
            .map(|e| (e, n.span))
    });
    match provisional {
        Some((expires, _)) if expires.as_str() > inputs.today.as_str() => {}
        Some((expires, span)) => {
            let msg = format!("the provisional readiness of `{path}` expired on {expires}");
            cx.err(Code::NotReady, msg, span, "expired").hint = Some(format!(
                "make `{}` ready for `{port}`, or extend the date deliberately",
                adapter.name
            ));
        }
        None => {
            let msg = format!("adapter `{}` is not ready for `{port}`", adapter.name);
            cx.err(Code::NotReady, msg, at, "not ready").hint =
                Some("run its suites to record readiness, or add `readiness = { state = \"provisional\", expires = YYYY-MM-DD }`".into());
        }
    }
}
