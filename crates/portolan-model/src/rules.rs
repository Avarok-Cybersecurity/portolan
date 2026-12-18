//! Profile sections and profile rules: the shape every profile has beyond its port bindings,
//! and the cross-field rules profiles must satisfy.

use crate::ctx::Ctx;
use crate::ir::{Field, Loc, RuleDecl, RuleKind};
use portolan_syntax::ast::{Expr, Operand, Rule, Rules};
use portolan_syntax::{Code, FileId, SourceMap};

/// Roots a rule path may start with, besides the declared section names.
pub const ROOTS: &[&str] = &[
    "binding", "adapter", "port", "ports", "profile", "privacy", "today",
];

pub fn lower_rules(
    ctx: &mut Ctx<'_>,
    map: &SourceMap,
    file: FileId,
    rules: &Rules,
    sections: &[Field],
) -> Vec<RuleDecl> {
    let src = &map.get(file).text;
    rules
        .rules
        .iter()
        .map(|r| {
            let (kind, span) = match r {
                Rule::RequireEveryPort(s) => (RuleKind::RequireEveryPort, *s),
                Rule::DistinctValues(s) => (RuleKind::DistinctValues, *s),
                Rule::Expr(e) => {
                    check_paths(ctx, file, e, sections);
                    (RuleKind::Expr(e.clone()), e.span())
                }
            };
            let text = src.get(span.range()).unwrap_or_default().to_string();
            RuleDecl {
                kind,
                text,
                loc: Loc { file, span },
            }
        })
        .collect()
}

fn check_paths(ctx: &mut Ctx<'_>, file: FileId, e: &Expr, sections: &[Field]) {
    let mut check = |o: &Operand| {
        let Operand::Path(parts, span) = o else {
            return;
        };
        if parts.len() < 2 {
            return;
        }
        let root = parts[0].text.as_str();
        if !ROOTS.contains(&root) && !sections.iter().any(|s| s.name == root) {
            let msg = format!("`{root}` is not a profile section or a rule root");
            let hint = format!(
                "rule paths start with a declared section or one of: {}",
                ROOTS.join(", ")
            );
            ctx.error_hint(
                Code::BadRulePath,
                msg,
                Loc { file, span: *span },
                "unknown root",
                &hint,
            );
        }
    };
    walk(e, &mut check);
}

pub fn walk(e: &Expr, f: &mut impl FnMut(&Operand)) {
    match e {
        Expr::Implies(a, b, _) | Expr::Or(a, b, _) | Expr::And(a, b, _) => {
            walk(a, f);
            walk(b, f);
        }
        Expr::Not(a, _) => walk(a, f),
        Expr::Cmp(a, _, b, _) => {
            f(a);
            f(b);
        }
        Expr::In(a, _, _) | Expr::Present(a, _) => f(a),
    }
}
