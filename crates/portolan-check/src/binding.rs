//! One port binding: `[ports.<port>]` with adapter, criticality, params, secrets, SLO,
//! tightened requirements, composite members and readiness.

use crate::CheckInputs;
use crate::binding_parts::{check_members, check_require, check_slo};
use crate::ptree::{PNode, PVal};
use crate::readiness::check_readiness;
use crate::values::PCx;
use portolan_model::Adapter;
use portolan_syntax::{Code, Span};

const KEYS: &[&str] = &[
    "shares",
    "adapter",
    "criticality",
    "params",
    "secrets",
    "slo",
    "require",
    "members",
    "readiness",
];
const CRITICALITY: &[&str] = &["critical", "degradable", "optional"];

pub fn check_binding(
    cx: &mut PCx<'_>,
    port: &str,
    kspan: Span,
    node: &PNode,
    inputs: &CheckInputs,
) {
    let path = format!("ports.{port}");
    if !matches!(node.val, PVal::Table(_)) {
        cx.wrong(node, "a table", &path);
        return;
    }
    for (k, ks, _) in node.entries() {
        if !KEYS.contains(&k.as_str()) {
            cx.err(
                Code::UnknownKey,
                format!("`{path}.{k}` is not a binding key"),
                *ks,
                "unknown key",
            )
            .hint = Some(format!("expected one of: {}", KEYS.join(", ")));
        }
    }
    match node.get("criticality") {
        Some(c) if c.as_str().is_some_and(|s| CRITICALITY.contains(&s)) => {}
        Some(c) => cx.wrong(
            c,
            "one of critical, degradable, optional",
            &format!("{path}.criticality"),
        ),
        None => {
            cx.err(
                Code::MissingKey,
                format!("`{path}.criticality` is required"),
                kspan,
                "missing in this binding",
            )
            .hint = Some("critical, degradable or optional".into());
        }
    }
    let Some(adapter_node) = node.get("adapter") else {
        cx.err(
            Code::MissingKey,
            format!("`{path}.adapter` is required"),
            kspan,
            "missing in this binding",
        );
        return;
    };
    let model = cx.model;
    let candidates: Vec<&str> = model
        .adapters
        .values()
        .filter(|a| a.implements.iter().any(|p| p == port))
        .map(|a| a.name.as_str())
        .collect();
    let adapter = adapter_node
        .as_str()
        .and_then(|n| model.adapters.get(n))
        .filter(|a| a.implements.iter().any(|p| p == port));
    let Some(adapter) = adapter else {
        let msg = format!("`{path}.adapter` must name an adapter of `{port}`");
        cx.err(
            Code::BadAdapter,
            msg,
            adapter_node.span,
            "not an adapter of this port",
        )
        .hint = Some(format!("adapters of `{port}`: {}", candidates.join(", ")));
        return;
    };
    if let Some(shared) = node.get("shares") {
        if check_shares(cx, port, shared, node, adapter, &path) {
            check_readiness(
                cx,
                port,
                adapter_node.span,
                node.get("readiness"),
                adapter,
                inputs,
                &path,
            );
        }
        return;
    }
    match node.get("params") {
        Some(p) => cx.check_record(p, &adapter.params, &format!("{path}.params")),
        None if !adapter.params.is_empty() => {
            cx.err(
                Code::MissingKey,
                format!("`{path}.params` is required by adapter `{}`", adapter.name),
                kspan,
                "missing params",
            );
        }
        None => {}
    }
    check_secrets(cx, &path, kspan, node.get("secrets"), adapter);
    if let Some(slo) = node.get("slo") {
        check_slo(cx, slo, &format!("{path}.slo"));
    }
    if let Some(req) = node.get("require") {
        check_require(cx, port, req, &path);
    }
    check_members(cx, port, kspan, node.get("members"), adapter, &path);
    check_readiness(
        cx,
        port,
        adapter_node.span,
        node.get("readiness"),
        adapter,
        inputs,
        &path,
    );
}

fn check_secrets(
    cx: &mut PCx<'_>,
    path: &str,
    kspan: Span,
    node: Option<&PNode>,
    adapter: &Adapter,
) {
    let mut named: Vec<(String, Span, bool)> = Vec::new();
    if let Some(n) = node {
        let PVal::Array(items) = &n.val else {
            cx.wrong(n, "an array of secret names", &format!("{path}.secrets"));
            return;
        };
        for item in items {
            let parsed = match &item.val {
                PVal::Str(s) => Some((s.clone(), true)),
                PVal::Table(_) => item.get("name").and_then(PNode::as_str).map(|s| {
                    let optional = matches!(
                        item.get("required").map(|r| &r.val),
                        Some(PVal::Bool(false))
                    );
                    (s.to_string(), !optional)
                }),
                _ => None,
            };
            let Some((name, required)) = parsed else {
                cx.wrong(
                    item,
                    "a secret name or `{ name = \"…\", required = false }`",
                    &format!("{path}.secrets"),
                );
                continue;
            };
            if named.iter().any(|(x, _, _)| *x == name) {
                cx.err(
                    Code::BadSecrets,
                    format!("secret `{name}` is named twice"),
                    item.span,
                    "duplicate",
                );
            }
            match adapter.secrets.iter().find(|s| s.name == name) {
                None => {
                    cx.err(
                        Code::BadSecrets,
                        format!("adapter `{}` declares no secret `{name}`", adapter.name),
                        item.span,
                        "unknown secret",
                    );
                }
                Some(s) if !required && !s.optional => {
                    cx.err(
                        Code::BadSecrets,
                        format!(
                            "secret `{name}` is not @optional, so it cannot be `required = false`"
                        ),
                        item.span,
                        "must be required",
                    );
                }
                Some(_) => {}
            }
            named.push((name, item.span, required));
        }
    }
    for s in &adapter.secrets {
        if !named.iter().any(|(n, _, _)| *n == s.name) {
            let at = node.map_or(kspan, |n| n.span);
            cx.err(Code::BadSecrets, format!("secret `{}` of adapter `{}` is not named", s.name, adapter.name), at, "missing secret").hint =
                Some("name every secret the adapter declares, by name only; values never go in a profile".into());
        }
    }
}

/// `shares = "<port>"`: this binding uses the params and secrets of another binding of the same
/// adapter in this profile, or of a composite that has it as a member, so a host serving several
/// ports is described once.
fn check_shares(
    cx: &mut PCx<'_>,
    port: &str,
    shared: &PNode,
    node: &PNode,
    adapter: &Adapter,
    path: &str,
) -> bool {
    let root_ports = cx.shared_bindings.clone();
    let target = shared.as_str().unwrap_or_default();
    let same_adapter = root_ports
        .iter()
        .any(|(p, a)| p == target && *a == adapter.name);
    if target == port || !same_adapter {
        let msg = format!(
            "`{path}.shares` must name another port bound to `{}` in this profile",
            adapter.name
        );
        cx.err(Code::BadAdapter, msg, shared.span, "nothing to share");
        return false;
    }
    for key in ["params", "secrets", "members"] {
        if let Some((ks, _)) = node.entry(key) {
            let msg = format!("`{path}.{key}` comes from `ports.{target}`; state it once, there");
            cx.err(Code::UnknownKey, msg, ks, "stated twice");
        }
    }
    true
}
