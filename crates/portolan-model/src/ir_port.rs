//! Resolved ports, operations, signals and adapters.

use crate::ir::{Field, Literal, Loc, TyUse};
use portolan_syntax::ast::{Expr, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ordering {
    None,
    Actor,
    Param,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Durability {
    Durable,
    EventualWithin(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    AtLeastOnce,
    AtMostOnce,
    ExactlyOnce,
}

/// The guarantees an operation makes. Each one needs a case in the port's suite.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Requirements {
    pub idempotent_by: Option<Vec<String>>,
    pub ordering: Option<(Ordering, Option<String>)>,
    pub durability: Option<Durability>,
    pub timeout_ms: Option<u64>,
    pub delivery: Option<Delivery>,
    pub readonly: bool,
}

impl Requirements {
    /// The suite case ids these requirements imply for operation `op`.
    pub fn case_ids(&self, op: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut add = |what: &str| out.push(format!("{op}.{what}"));
        if self.idempotent_by.is_some() {
            add("idempotent");
        }
        if self.ordering.is_some() {
            add("ordering");
        }
        if self.durability.is_some() {
            add("durability");
        }
        if self.timeout_ms.is_some() {
            add("timeout");
        }
        if self.delivery.is_some() {
            add("delivery");
        }
        if self.readonly {
            add("readonly");
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Op {
    pub name: String,
    pub hook: bool,
    pub doc: Vec<String>,
    pub params: Vec<Field>,
    pub ret: Option<TyUse>,
    /// The `package.Name` of the error enum.
    pub error: Option<String>,
    pub req: Requirements,
    pub loc: Loc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    Counter,
    UpDown,
    Gauge,
    Histogram,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Metric {
    pub name: String,
    pub kind: MetricKind,
    pub unit: String,
    pub saturation: bool,
    /// Label name and the `package.Name` of its enum type.
    pub labels: Vec<(String, String)>,
    pub series: u64,
    pub loc: Loc,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpanDecl {
    pub names: Vec<String>,
    pub attrs: Vec<String>,
    pub log: bool,
    pub loc: Loc,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Suite {
    pub path: String,
    pub runner: String,
    pub manifest: String,
    pub loc: Loc,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub name: String,
    pub version: u32,
    pub package: String,
    pub doc: Vec<String>,
    pub fails_closed: bool,
    /// Exempt from SLO rules by declaration (configuration-only ports such as secrets).
    pub is_static: bool,
    pub ops: Vec<Op>,
    pub facts: Vec<Field>,
    pub semantics: Vec<(String, String)>,
    pub metrics: Vec<Metric>,
    pub spans: Vec<SpanDecl>,
    pub probe: Option<Value>,
    pub degraded_when: Vec<Expr>,
    pub suite: Option<Suite>,
    pub loc: Loc,
}

impl Port {
    /// Every suite case id the declaration requires: one per operation requirement, one per
    /// named semantic rule, and `fails_closed` when the port fails closed.
    pub fn required_cases(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .ops
            .iter()
            .flat_map(|o| o.req.case_ids(&o.name))
            .collect();
        out.extend(self.semantics.iter().map(|(n, _)| format!("semantics.{n}")));
        if self.fails_closed {
            out.push("fails_closed".to_string());
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Rust,
    Ts,
    Js,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Secret {
    pub name: String,
    pub optional: bool,
    pub loc: Loc,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Adapter {
    pub name: String,
    pub doc: Vec<String>,
    /// Port names this adapter implements (versions were checked against the declarations).
    pub implements: Vec<String>,
    pub lang: Lang,
    pub module: String,
    /// `None` for `vendor: none`.
    pub vendor: Option<String>,
    pub params: Vec<Field>,
    pub secrets: Vec<Secret>,
    pub facts: Vec<(String, Literal)>,
    pub provides: Vec<(String, Literal)>,
    pub composite: bool,
    /// Declared before its module exists: bindable only with a dated `planned` readiness.
    pub planned: bool,
    pub loc: Loc,
}
