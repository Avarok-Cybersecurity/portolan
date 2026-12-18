//! Evaluating the declared `profile rules` against one profile. A rule that mentions `binding`,
//! `adapter` or `port` is checked once per bound port; any other rule once per profile.

use crate::ptree::{PNode, PVal};
use portolan_model::{Model, RuleDecl, RuleKind, rules::walk};
use portolan_syntax::ast::{CmpOp, Expr, Operand, Value};
use portolan_syntax::{Code, Diagnostic, FileId, Label, Span};

#[derive(Debug, Clone, PartialEq)]
enum RV {
    Missing,
    Present,
    Bool(bool),
    Num(f64),
    Str(String),
}

struct Env<'a> {
    model: &'a Model,
    root: &'a PNode,
    binding: Option<(&'a str, &'a PNode)>,
    today: &'a str,
}

pub fn check_rules(
    model: &Model,
    file: FileId,
    root: &PNode,
    today: &str,
    diags: &mut Vec<Diagnostic>,
) {
    let name = root.get("name").and_then(PNode::as_str).unwrap_or("?");
    for rule in &model.rules {
        let RuleKind::Expr(e) = &rule.kind else {
            continue;
        };
        let per_binding = mentions_binding(e);
        if per_binding {
            for (port, kspan, node) in root.get("ports").map(PNode::entries).unwrap_or_default() {
                let env = Env {
                    model,
                    root,
                    binding: Some((port, node)),
                    today,
                };
                if !eval(&env, e) {
                    let msg = format!("`ports.{port}` in profile `{name}` breaks a profile rule");
                    diags.push(violation(file, *kspan, msg, rule));
                }
            }
        } else {
            let env = Env {
                model,
                root,
                binding: None,
                today,
            };
            if !eval(&env, e) {
                let at = first_span(e, root).unwrap_or(Span::new(0, 0));
                diags.push(violation(
                    file,
                    at,
                    format!("profile `{name}` breaks a profile rule"),
                    rule,
                ));
            }
        }
    }
}

fn violation(file: FileId, at: Span, msg: String, rule: &RuleDecl) -> Diagnostic {
    Diagnostic::error(Code::RuleViolated, msg, Label::new(file, at, "here"))
        .with_secondary(Label::new(rule.loc.file, rule.loc.span, "the rule"))
        .with_hint(format!("the rule: {}", rule.text))
}

fn mentions_binding(e: &Expr) -> bool {
    let mut found = false;
    walk(e, &mut |o| {
        if let Operand::Path(parts, _) = o {
            found |=
                parts.len() > 1 && matches!(parts[0].text.as_str(), "binding" | "adapter" | "port");
        }
    });
    found
}

fn first_span(e: &Expr, root: &PNode) -> Option<Span> {
    let mut span = None;
    walk(e, &mut |o| {
        if let (None, Operand::Path(parts, _)) = (span, o) {
            let keys: Vec<&str> = parts.iter().map(|p| p.text.as_str()).collect();
            span = root.path(&keys).map(|n| n.span);
        }
    });
    span
}

fn eval(env: &Env<'_>, e: &Expr) -> bool {
    match e {
        Expr::Implies(a, b, _) => !eval(env, a) || eval(env, b),
        Expr::Or(a, b, _) => eval(env, a) || eval(env, b),
        Expr::And(a, b, _) => eval(env, a) && eval(env, b),
        Expr::Not(a, _) => !eval(env, a),
        Expr::Present(o, _) => !matches!(operand(env, o), RV::Missing | RV::Bool(false)),
        Expr::In(o, list, _) => {
            let v = operand(env, o);
            list.iter().any(|x| equal(&v, &literal(x)))
        }
        Expr::Cmp(a, op, b, _) => {
            let (a, b) = (operand(env, a), operand(env, b));
            match op {
                CmpOp::Eq => equal(&a, &b),
                CmpOp::Ne => {
                    !matches!(a, RV::Missing) && !matches!(b, RV::Missing) && !equal(&a, &b)
                }
                _ => order(&a, &b).is_some_and(|ord| match op {
                    CmpOp::Lt => ord.is_lt(),
                    CmpOp::Le => ord.is_le(),
                    CmpOp::Gt => ord.is_gt(),
                    _ => ord.is_ge(),
                }),
            }
        }
    }
}

fn text(v: &RV) -> Option<String> {
    match v {
        RV::Bool(b) => Some(b.to_string()),
        RV::Num(n) => Some(n.to_string()),
        RV::Str(s) => Some(s.clone()),
        RV::Missing | RV::Present => None,
    }
}

fn equal(a: &RV, b: &RV) -> bool {
    match (a, b) {
        (RV::Num(x), RV::Num(y)) => x == y,
        _ => text(a).is_some() && text(a) == text(b),
    }
}

fn order(a: &RV, b: &RV) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (RV::Num(x), RV::Num(y)) => x.partial_cmp(y),
        (RV::Str(x), RV::Str(y)) => Some(x.cmp(y)),
        _ => None,
    }
}

fn literal(v: &Value) -> RV {
    match v {
        Value::Ident(i) => RV::Str(i.text.clone()),
        Value::Number(n) => n
            .text
            .replace('_', "")
            .parse()
            .map_or(RV::Str(n.text.clone()), RV::Num),
        Value::Str(s, _) => RV::Str(s.clone()),
        _ => RV::Present,
    }
}

fn node_value(n: Option<&PNode>) -> RV {
    match n.map(|n| &n.val) {
        None => RV::Missing,
        Some(PVal::Bool(b)) => RV::Bool(*b),
        Some(PVal::Int(i)) => RV::Num(*i as f64),
        Some(PVal::Float(f)) => RV::Num(*f),
        Some(PVal::Str(s) | PVal::Date(s)) => RV::Str(s.clone()),
        Some(PVal::Array(_) | PVal::Table(_)) => RV::Present,
    }
}

fn operand(env: &Env<'_>, o: &Operand) -> RV {
    let parts: Vec<&str> = match o {
        Operand::Value(v) => return literal(v),
        Operand::Path(parts, _) => parts.iter().map(|p| p.text.as_str()).collect(),
    };
    let rest = &parts[1..];
    match (parts[0], env.binding) {
        ("today", _) => RV::Str(env.today.to_string()),
        ("profile", _) if rest == ["name"] => node_value(env.root.get("name")),
        (_, _) if parts.len() == 1 => RV::Str(parts[0].to_string()),
        ("binding", Some((_, b))) => node_value(b.path(rest)),
        ("port", Some((p, _))) => port_value(env, p, rest),
        ("adapter", Some((_, b))) => adapter_value(env, b, rest),
        (root, _) => node_value(env.root.get(root).and_then(|n| n.path(rest))),
    }
}

fn port_value(env: &Env<'_>, port: &str, rest: &[&str]) -> RV {
    let Some(p) = env.model.ports.get(port) else {
        return RV::Missing;
    };
    match rest {
        ["name"] => RV::Str(p.name.clone()),
        ["static"] => RV::Bool(p.is_static),
        ["fails_closed"] => RV::Bool(p.fails_closed),
        ["version"] => RV::Num(f64::from(p.version)),
        _ => RV::Missing,
    }
}

fn adapter_value(env: &Env<'_>, binding: &PNode, rest: &[&str]) -> RV {
    let name = binding
        .get("adapter")
        .and_then(PNode::as_str)
        .unwrap_or_default();
    let Some(a) = env.model.adapters.get(name) else {
        return RV::Missing;
    };
    match rest {
        ["name"] => RV::Str(a.name.clone()),
        ["vendor"] => RV::Str(a.vendor.clone().unwrap_or_else(|| "none".into())),
        ["composite"] => RV::Bool(a.composite),
        ["facts", f] => a
            .facts
            .iter()
            .find(|(k, _)| k == f)
            .map_or(RV::Missing, |(_, v)| literal(v)),
        _ => RV::Missing,
    }
}
