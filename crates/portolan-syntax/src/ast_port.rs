//! Syntax tree nodes for ports, adapters, profile sections and profile rules.

use crate::ast::{Anno, CmpOp, Field, Ident, TypeRef, Value};
use crate::token::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub doc: Vec<String>,
    pub name: Ident,
    pub version: u32,
    pub annos: Vec<Anno>,
    pub items: Vec<PortItem>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortItem {
    Op(Op),
    Facts(Vec<Field>, Span),
    Semantics(Vec<SemanticRule>, Span),
    Observe(Vec<Signal>, Span),
    Health(Health),
    Suite(Suite),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    Fn,
    Hook,
}

/// `fn name(params) -> ret ! Error;` or `hook name(params) ! Error;`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Op {
    pub doc: Vec<String>,
    pub annos: Vec<Anno>,
    pub kind: OpKind,
    pub name: Ident,
    pub params: Vec<Field>,
    pub ret: Option<TypeRef>,
    pub error: Option<Ident>,
    pub span: Span,
}

/// `name: free text describing the rule;`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticRule {
    pub name: Ident,
    pub text: String,
    pub span: Span,
}

/// An OpenTelemetry name, possibly with alternatives: `citadel.actor.node.{started,exited}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtelName {
    pub segments: Vec<Vec<Ident>>,
    pub span: Span,
}

impl OtelName {
    /// Every concrete name the pattern stands for.
    pub fn expand(&self) -> Vec<String> {
        let mut out = vec![String::new()];
        for seg in &self.segments {
            let mut next = Vec::new();
            for prefix in &out {
                for alt in seg {
                    let sep = if prefix.is_empty() { "" } else { "." };
                    next.push(format!("{prefix}{sep}{}", alt.text));
                }
            }
            out = next;
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    Metric(Metric),
    Span(SpanSignal),
    Log(SpanSignal),
}

/// `metric name: kind<unit> { label: Type, … };` (`saturation` marks the saturation metric).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metric {
    pub saturation: bool,
    pub name: OtelName,
    pub kind: Ident,
    pub unit: Ident,
    pub labels: Vec<Field>,
    pub span: Span,
}

/// `span pattern attrs [a, b];` and `log pattern fields [a, b];`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanSignal {
    pub name: OtelName,
    pub attrs: Vec<OtelName>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    pub probe: Option<Value>,
    pub degraded_when: Vec<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suite {
    pub path: String,
    pub path_span: Span,
    pub entries: Vec<(Ident, Value)>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapter {
    pub doc: Vec<String>,
    pub name: Ident,
    /// Every port this adapter implements: one host or service may serve several ports.
    pub implements: Vec<PortRef>,
    pub annos: Vec<Anno>,
    pub items: Vec<AdapterItem>,
    pub span: Span,
}

/// `name@N` after `implements`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortRef {
    pub name: Ident,
    pub version: u32,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretDecl {
    pub name: Ident,
    pub annos: Vec<Anno>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterItem {
    Lang(Ident),
    Module(String, Span),
    Vendor(Ident),
    Params(Vec<Field>, Span),
    Secrets(Vec<SecretDecl>, Span),
    Facts(Vec<(Ident, Value)>, Span),
    Provides(Vec<(Ident, Value)>, Span),
    /// A composite adapter: the profile lists member adapters of the same port.
    Members(Span),
    /// `planned;`: the adapter is declared before its module exists.
    Planned(Span),
}

/// `profile sections { name: Type, … }`: the non-port top-level tables of every profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sections {
    pub fields: Vec<Field>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    pub rules: Vec<Rule>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    /// `require every port;`
    RequireEveryPort(Span),
    /// `distinct values;`: no value of one profile appears in another unless declared shared.
    DistinctValues(Span),
    Expr(Expr),
}

/// A dotted path into the profile (`binding.slo`, `environment.billing`) or a literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    Path(Vec<Ident>, Span),
    Value(Value),
}

/// Not Turing-complete: no calls, no loops, no bindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Implies(Box<Expr>, Box<Expr>, Span),
    Or(Box<Expr>, Box<Expr>, Span),
    And(Box<Expr>, Box<Expr>, Span),
    Not(Box<Expr>, Span),
    Cmp(Operand, CmpOp, Operand, Span),
    In(Operand, Vec<Value>, Span),
    Present(Operand, Span),
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Implies(_, _, s)
            | Expr::Or(_, _, s)
            | Expr::And(_, _, s)
            | Expr::Not(_, s)
            | Expr::Cmp(_, _, _, s)
            | Expr::In(_, _, s)
            | Expr::Present(_, s) => *s,
        }
    }
}
