//! The syntax tree. Every node carries the span of the source it came from, so later stages can
//! point diagnostics at the user's own text.

use crate::token::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    pub text: String,
    pub span: Span,
}

/// `a.b.c`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QName {
    pub parts: Vec<Ident>,
    pub span: Span,
}

impl QName {
    pub fn dotted(&self) -> String {
        let parts: Vec<&str> = self.parts.iter().map(|p| p.text.as_str()).collect();
        parts.join(".")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub package: Option<Package>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: QName,
    pub version: u32,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Use(Use),
    Type(TypeAlias),
    Record(Record),
    Enum(Enum),
    Port(Port),
    Adapter(Adapter),
    Rules(Rules),
    Sections(Sections),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub package: QName,
    pub names: Vec<Ident>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAlias {
    pub doc: Vec<String>,
    pub name: Ident,
    pub ty: TypeRef,
    pub span: Span,
}

/// A type use with its annotations: `option<string @class(id)> @len(1..8)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeRef {
    pub name: Ident,
    pub args: Vec<TypeRef>,
    pub annos: Vec<Anno>,
    pub span: Span,
}

/// `@name` or `@name(args)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anno {
    pub name: Ident,
    pub args: Vec<AnnoArg>,
    pub span: Span,
}

/// `value`, or `name: value, value…` (positional values after a named one belong to it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnoArg {
    pub name: Option<Ident>,
    pub values: Vec<Value>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Ident(Ident),
    /// The literal text (`30s`, `1_000`, `0.25`); checked by the parser, interpreted by the model.
    Number(Ident),
    /// The unescaped contents.
    Str(String, Span),
    Range(Box<Value>, Box<Value>, Span),
    List(Vec<Value>, Span),
    Call(Ident, Vec<Value>, Span),
    Bound(CmpOp, Box<Value>, Span),
}

impl Value {
    pub fn span(&self) -> Span {
        match self {
            Value::Ident(i) | Value::Number(i) => i.span,
            Value::Str(_, s)
            | Value::Range(_, _, s)
            | Value::List(_, s)
            | Value::Call(_, _, s)
            | Value::Bound(_, _, s) => *s,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub doc: Vec<String>,
    pub name: Ident,
    pub ty: TypeRef,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub doc: Vec<String>,
    pub name: Ident,
    pub fields: Vec<Field>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub doc: Vec<String>,
    pub name: Ident,
    pub fields: Vec<Field>,
    pub annos: Vec<Anno>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enum {
    pub doc: Vec<String>,
    pub name: Ident,
    pub variants: Vec<Variant>,
    pub span: Span,
}

pub use crate::ast_port::*;
