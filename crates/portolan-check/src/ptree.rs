//! A profile as a plain tree of values, each with the span it came from, so every profile
//! diagnostic points at the user's TOML.

use portolan_syntax::Span;
use toml_edit::{Item, Table, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum PVal {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Date(String),
    Array(Vec<PNode>),
    /// Keys keep their own spans, for "unknown key" diagnostics.
    Table(Vec<(String, Span, PNode)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PNode {
    pub val: PVal,
    pub span: Span,
}

impl PNode {
    pub fn get(&self, key: &str) -> Option<&PNode> {
        self.entry(key).map(|(_, n)| n)
    }

    pub fn entry(&self, key: &str) -> Option<(Span, &PNode)> {
        match &self.val {
            PVal::Table(entries) => entries
                .iter()
                .find(|(k, _, _)| k == key)
                .map(|(_, s, n)| (*s, n)),
            _ => None,
        }
    }

    pub fn path(&self, parts: &[&str]) -> Option<&PNode> {
        parts.iter().try_fold(self, |n, p| n.get(p))
    }

    pub fn as_str(&self) -> Option<&str> {
        match &self.val {
            PVal::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn entries(&self) -> &[(String, Span, PNode)] {
        match &self.val {
            PVal::Table(e) => e,
            _ => &[],
        }
    }

    pub fn kind(&self) -> &'static str {
        match self.val {
            PVal::Str(_) => "a string",
            PVal::Int(_) => "an integer",
            PVal::Float(_) => "a float",
            PVal::Bool(_) => "a boolean",
            PVal::Date(_) => "a date",
            PVal::Array(_) => "an array",
            PVal::Table(_) => "a table",
        }
    }
}

/// Parses a profile; on a TOML error returns its message and span.
pub fn parse(text: &str) -> Result<PNode, (String, Span)> {
    let doc = toml_edit::Document::parse(text).map_err(|e| {
        let span = e
            .span()
            .map_or(Span::default(), |r| Span::new(r.start, r.end));
        (e.message().to_string(), span)
    })?;
    Ok(table(doc.as_table(), Span::new(0, text.len())))
}

fn span_of(r: Option<std::ops::Range<usize>>, fallback: Span) -> Span {
    r.map_or(fallback, |r| Span::new(r.start, r.end))
}

fn table(t: &Table, fallback: Span) -> PNode {
    let here = span_of(t.span(), fallback);
    let mut entries = Vec::new();
    for (k, item) in t.iter() {
        let key_span = span_of(t.key(k).and_then(|k| k.span()), here);
        if let Some(node) = item_node(item, key_span) {
            entries.push((k.to_string(), key_span, node));
        }
    }
    PNode {
        val: PVal::Table(entries),
        span: here,
    }
}

fn item_node(item: &Item, fallback: Span) -> Option<PNode> {
    match item {
        Item::None => None,
        Item::Value(v) => Some(value(v, fallback)),
        Item::Table(t) => Some(table(t, fallback)),
        Item::ArrayOfTables(a) => {
            let here = span_of(a.span(), fallback);
            let items = a.iter().map(|t| table(t, here)).collect();
            Some(PNode {
                val: PVal::Array(items),
                span: here,
            })
        }
    }
}

fn value(v: &Value, fallback: Span) -> PNode {
    let span = span_of(v.span(), fallback);
    let val = match v {
        Value::String(s) => PVal::Str(s.value().clone()),
        Value::Integer(i) => PVal::Int(*i.value()),
        Value::Float(f) => PVal::Float(*f.value()),
        Value::Boolean(b) => PVal::Bool(*b.value()),
        Value::Datetime(d) => PVal::Date(d.value().to_string()),
        Value::Array(a) => PVal::Array(a.iter().map(|x| value(x, span)).collect()),
        Value::InlineTable(t) => {
            let mut entries = Vec::new();
            for (k, x) in t.iter() {
                let ks = span_of(t.key(k).and_then(|k| k.span()), span);
                entries.push((k.to_string(), ks, value(x, ks)));
            }
            PVal::Table(entries)
        }
    };
    PNode { val, span }
}
