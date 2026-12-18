//! Whether a binding's adapter may be bound: recorded ready, or a dated provisional or planned record.

use crate::CheckInputs;
use crate::ptree::{PNode, PVal};
use crate::values::PCx;
use portolan_model::Adapter;
use portolan_syntax::{Code, Span};

pub fn check_readiness(
    cx: &mut PCx<'_>,
    port: &str,
    at: Span,
    node: Option<&PNode>,
    adapter: &Adapter,
    inputs: &CheckInputs,
    path: &str,
) {
    let record = node.map(|n| {
        let state = n.get("state").and_then(PNode::as_str).map(str::to_string);
        let expires = n.get("expires").and_then(|e| match &e.val {
            PVal::Date(d) | PVal::Str(d) => Some(d.clone()),
            _ => None,
        });
        (state, expires, n.span)
    });
    let wanted = if adapter.planned {
        "planned"
    } else {
        "provisional"
    };
    if !adapter.planned
        && inputs
            .ready
            .contains(&(adapter.name.clone(), port.to_string()))
    {
        return;
    }
    match record {
        Some((Some(state), Some(expires), _))
            if state == wanted && expires.as_str() > inputs.today.as_str() => {}
        Some((Some(state), Some(expires), span)) if state == wanted => {
            let msg = format!("the {state} readiness of `{path}` expired on {expires}");
            cx.err(Code::NotReady, msg, span, "expired").hint = Some(format!(
                "make `{}` ready for `{port}`, or extend the date deliberately",
                adapter.name
            ));
        }
        Some((Some(state), _, span)) if state == "planned" || state == "provisional" => {
            let msg = if adapter.planned {
                format!(
                    "adapter `{}` is planned: its module does not exist yet",
                    adapter.name
                )
            } else {
                format!(
                    "adapter `{}` is built, so it cannot be bound as planned",
                    adapter.name
                )
            };
            cx.err(Code::NotReady, msg, span, "wrong readiness state")
                .hint = Some(format!(
                "write `readiness = {{ state = \"{wanted}\", expires = YYYY-MM-DD }}`"
            ));
        }
        _ => {
            let msg = if adapter.planned {
                format!(
                    "adapter `{}` is planned, and `{path}` does not say so",
                    adapter.name
                )
            } else {
                format!("adapter `{}` is not ready for `{port}`", adapter.name)
            };
            cx.err(Code::NotReady, msg, at, "not ready").hint = Some(format!(
                "record readiness from its suites, or add `readiness = {{ state = \"{wanted}\", expires = YYYY-MM-DD }}`"
            ));
        }
    }
}
