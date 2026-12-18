//! The resolved model: what the declarations mean once names, types and classes are resolved.

use portolan_syntax::ast::{Expr, Value};
use portolan_syntax::{FileId, Span};
use std::collections::BTreeMap;

/// A place in a source file, for diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loc {
    pub file: FileId,
    pub span: Span,
}

/// The privacy class of a leaf value. There is no default: an unclassified leaf is an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Class {
    Secret,
    Content,
    Personal,
    Id,
    Host,
    Count,
    Enum,
}

impl Class {
    pub const NAMES: &'static [&'static str] = &[
        "secret", "content", "personal", "id", "host", "count", "enum",
    ];

    pub fn parse(s: &str) -> Option<Class> {
        Some(match s {
            "secret" => Class::Secret,
            "content" => Class::Content,
            "personal" => Class::Personal,
            "id" => Class::Id,
            "host" => Class::Host,
            "count" => Class::Count,
            "enum" => Class::Enum,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        Class::NAMES[self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prim {
    Bool,
    U8,
    U16,
    U32,
    U64,
    I64,
    F64,
    String,
    Bytes,
    Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    Prim(Prim),
    List(Box<TyUse>),
    Option(Box<TyUse>),
    Map(Box<TyUse>, Box<TyUse>),
    Stream(Box<TyUse>),
    Named(String),
    /// A name that did not resolve; already reported.
    Error,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Refinements {
    pub len: Option<(u64, u64)>,
    pub range: Option<(f64, f64)>,
    pub pattern: Option<String>,
    pub unit: Option<String>,
}

/// One use of a type: in a field, parameter, return, fact, label or parameter of an adapter.
#[derive(Debug, Clone, PartialEq)]
pub struct TyUse {
    pub ty: Ty,
    /// The effective class: explicit, else inherited from the element or alias.
    pub class: Option<Class>,
    pub refine: Refinements,
    /// The value is environment-specific and must never be compiled into code (gate G3).
    pub deployment: bool,
    /// The same value may legitimately appear in several profiles.
    pub shared: bool,
    /// Optional for secrets: a profile may mark it not required.
    pub optional: bool,
    /// An invalid `@class(...)` was already reported; do not also report the leaf unclassified.
    pub class_invalid: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub doc: Vec<String>,
    pub ty: TyUse,
    pub loc: Loc,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub name: String,
    pub doc: Vec<String>,
    pub fields: Vec<Field>,
    pub retryable: bool,
    pub loc: Loc,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeDef {
    Alias { target: TyUse, hideable: bool },
    Record { fields: Vec<Field> },
    Enum { variants: Vec<Variant> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedType {
    pub name: String,
    pub package: String,
    pub doc: Vec<String>,
    pub def: TypeDef,
    pub loc: Loc,
}

pub use crate::ir_port::*;

/// Every resolved declaration of a project.
#[derive(Debug, Clone, Default)]
pub struct Model {
    /// Keyed by `package.Name`.
    pub types: BTreeMap<String, NamedType>,
    pub ports: BTreeMap<String, Port>,
    pub adapters: BTreeMap<String, Adapter>,
    pub sections: Vec<Field>,
    pub rules: Vec<RuleDecl>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuleKind {
    RequireEveryPort,
    DistinctValues,
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleDecl {
    pub kind: RuleKind,
    /// The rule as written, for diagnostics.
    pub text: String,
    pub loc: Loc,
}

/// A literal as written in an adapter's `facts`/`provides`.
pub type Literal = Value;
