//! One profile: its schema version and name, the declared sections, every port binding, privacy
//! hide overrides, and the placeholder ban.

use crate::CheckInputs;
use crate::binding::check_binding;
use crate::ptree::{PNode, PVal};
use crate::values::PCx;
use portolan_model::{TypeDef, lit};
use portolan_syntax::Code;

const PLACEHOLDERS: &[&str] = &["change-me", "changeme", "unset", "todo", "fixme", "xxx"];

pub fn check_profile(cx: &mut PCx<'_>, root: &PNode, inputs: &CheckInputs) {
    let mut known: Vec<String> = vec![
        "profile".into(),
        "name".into(),
        "ports".into(),
        "privacy".into(),
    ];
    known.extend(cx.model.sections.iter().map(|s| s.name.clone()));
    match root.get("profile") {
        Some(n) if n.val == PVal::Int(1) => {}
        Some(n) => {
            cx.err(
                Code::WrongType,
                "`profile` is the schema version and must be 1",
                n.span,
                "unsupported version",
            );
        }
        None => missing(
            cx,
            root,
            "profile",
            "`profile = 1` states the profile schema version",
        ),
    }
    match root.get("name") {
        Some(n) => match n.as_str() {
            Some(s) if is_name(s) => {}
            _ => {
                cx.err(
                    Code::WrongType,
                    "`name` must be lowercase letters, digits and `-`",
                    n.span,
                    "bad name",
                );
            }
        },
        None => missing(
            cx,
            root,
            "name",
            "name the environment, e.g. `name = \"production\"`",
        ),
    }
    for section in &cx.model.sections.clone() {
        match root.get(&section.name) {
            Some(n) => cx.check_value(n, &section.ty, &section.name),
            None => missing(
                cx,
                root,
                &section.name,
                section
                    .doc
                    .first()
                    .map_or("a declared profile section", String::as_str),
            ),
        }
    }
    if let Some(ports) = root.get("ports") {
        for (port, kspan, node) in ports.entries() {
            if cx.model.ports.contains_key(port) {
                check_binding(cx, port, *kspan, node, inputs);
            } else {
                let names: Vec<&str> = cx.model.ports.keys().map(String::as_str).collect();
                cx.err(
                    Code::UnknownKey,
                    format!("no port named `{port}` is declared"),
                    *kspan,
                    "unknown port",
                )
                .hint = Some(format!("declared ports: {}", names.join(", ")));
            }
        }
    }
    if let Some(privacy) = root.get("privacy") {
        check_privacy(cx, privacy);
    }
    for (key, kspan, _) in root.entries() {
        if !known.contains(key) {
            cx.err(
                Code::UnknownKey,
                format!("`{key}` is not a declared profile section"),
                *kspan,
                "unknown key",
            )
            .hint = Some(format!("expected one of: {}", known.join(", ")));
        }
    }
    placeholders(cx, root, "");
}

fn missing(cx: &mut PCx<'_>, root: &PNode, key: &str, hint: &str) {
    let at = portolan_syntax::Span::new(root.span.start as usize, root.span.start as usize);
    cx.err(
        Code::MissingKey,
        format!("`{key}` is required"),
        at,
        "missing in this profile",
    )
    .hint = Some(hint.to_string());
}

fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && s.len() <= 32
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `[privacy] hide = { <type> = true|false }`, one optional entry per `@hideable` type.
fn check_privacy(cx: &mut PCx<'_>, privacy: &PNode) {
    let hideable: Vec<String> = cx
        .model
        .types
        .values()
        .filter(|t| matches!(t.def, TypeDef::Alias { hideable: true, .. }))
        .map(|t| lit::snake(&t.name))
        .collect();
    for (key, kspan, node) in privacy.entries() {
        if key != "hide" {
            cx.err(
                Code::UnknownKey,
                format!("`privacy.{key}` is not a declared key"),
                *kspan,
                "unknown key",
            )
            .hint = Some("expected `hide`".into());
            continue;
        }
        for (ty, tspan, v) in node.entries() {
            if !hideable.contains(ty) {
                let hint = if hideable.is_empty() {
                    "no type is declared @hideable".to_string()
                } else {
                    format!("hideable types: {}", hideable.join(", "))
                };
                cx.err(
                    Code::UnknownHideable,
                    format!("`{ty}` is not a @hideable type"),
                    *tspan,
                    "not hideable",
                )
                .hint = Some(hint);
            } else if !matches!(v.val, PVal::Bool(_)) {
                cx.wrong(v, "a boolean", &format!("privacy.hide.{ty}"));
            }
        }
    }
}

/// Refuses placeholder values and shell-style defaults anywhere in a profile.
fn placeholders(cx: &mut PCx<'_>, node: &PNode, path: &str) {
    match &node.val {
        PVal::Str(s) => {
            let lower = s.trim().to_ascii_lowercase();
            if PLACEHOLDERS.contains(&lower.as_str()) || (s.contains("${") && s.contains(":-")) {
                let msg = format!("`{path}` holds a placeholder or a shell default, `{s}`");
                cx.err(Code::Placeholder, msg, node.span, "not a real value")
                    .hint = Some("state the real value; a profile has no defaults".into());
            }
        }
        PVal::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                placeholders(cx, item, &format!("{path}[{i}]"));
            }
        }
        PVal::Table(entries) => {
            for (k, _, v) in entries {
                placeholders(cx, v, &crate::values::join(path, k));
            }
        }
        _ => {}
    }
}
