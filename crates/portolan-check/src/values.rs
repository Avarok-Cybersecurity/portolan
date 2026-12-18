//! Checking one profile value against a declared type use: records (no missing, no unknown
//! keys), enums, collections and refinements. Deployment values are collected on the way for the
//! cross-profile `distinct values` rule.

use crate::ptree::{PNode, PVal};
use portolan_model::{Field, Model, Prim, Ty, TyUse, TypeDef, lit};
use portolan_syntax::{Code, Diagnostic, FileId, Label, Span};

/// A deployment value seen in a profile: its text, where, and its key path.
#[derive(Debug, Clone)]
pub struct DeployValue {
    pub text: String,
    pub span: Span,
    pub path: String,
    /// Declared `@shared`: exempt from `distinct values`, still never a literal in code.
    pub shared: bool,
}

pub struct PCx<'a> {
    pub model: &'a Model,
    pub file: FileId,
    pub diags: Vec<Diagnostic>,
    pub deploy_values: Vec<DeployValue>,
    /// `(port, adapter)` for every binding in this profile, for `shares`.
    pub shared_bindings: Vec<(String, String)>,
}

impl PCx<'_> {
    pub fn err(
        &mut self,
        code: Code,
        msg: impl Into<String>,
        span: Span,
        label: &str,
    ) -> &mut Diagnostic {
        self.diags.push(Diagnostic::error(
            code,
            msg,
            Label::new(self.file, span, label),
        ));
        let last = self.diags.len() - 1;
        &mut self.diags[last]
    }

    pub fn check_value(&mut self, node: &PNode, u: &TyUse, path: &str) {
        match &u.ty {
            Ty::Prim(p) => self.check_prim(node, *p, path),
            Ty::List(inner) => match &node.val {
                PVal::Array(items) => {
                    for (i, item) in items.iter().enumerate() {
                        self.check_value(item, inner, &format!("{path}[{i}]"));
                    }
                }
                _ => self.wrong(node, "an array", path),
            },
            Ty::Option(inner) => self.check_value(node, inner, path),
            Ty::Map(k, v) => match &node.val {
                PVal::Table(entries) => {
                    for (key, kspan, item) in entries {
                        if let Some(variants) = enum_values(self.model, &k.ty)
                            && !variants.contains(key)
                        {
                            let msg = format!("`{key}` is not one of {}", variants.join(", "));
                            self.err(Code::WrongType, msg, *kspan, "not an allowed key");
                        }
                        self.check_value(item, v, &format!("{path}.{key}"));
                    }
                }
                _ => self.wrong(node, "a table", path),
            },
            Ty::Stream(_) => {
                self.err(
                    Code::WrongType,
                    format!("`{path}` is a stream; streams cannot be configured"),
                    node.span,
                    "not configurable",
                );
            }
            Ty::Named(key) => self.check_named(node, key, path),
            Ty::Error => {}
        }
        self.check_refinements(node, u, path);
        if u.deployment
            && let PVal::Str(s) = &node.val
        {
            self.deploy_values.push(DeployValue {
                text: s.clone(),
                span: node.span,
                path: path.to_string(),
                shared: u.shared,
            });
        }
    }

    fn check_named(&mut self, node: &PNode, key: &str, path: &str) {
        let Some(t) = self.model.types.get(key) else {
            return;
        };
        match &t.def {
            TypeDef::Alias { target, .. } => self.check_value(node, target, path),
            TypeDef::Record { fields } => self.check_record(node, fields, path),
            TypeDef::Enum { .. } => {
                let allowed =
                    enum_values(self.model, &Ty::Named(key.to_string())).unwrap_or_default();
                match &node.val {
                    PVal::Str(s) if allowed.contains(s) => {}
                    _ => {
                        let msg = format!("`{path}` must be one of {}", allowed.join(", "));
                        self.err(Code::WrongType, msg, node.span, "not an allowed value");
                    }
                }
            }
        }
    }

    pub fn check_record(&mut self, node: &PNode, fields: &[Field], path: &str) {
        let PVal::Table(entries) = &node.val else {
            self.wrong(node, "a table", path);
            return;
        };
        for f in fields {
            let child = join(path, &f.name);
            match node.get(&f.name) {
                Some(v) => self.check_value(v, &f.ty, &child),
                None if matches!(f.ty.ty, Ty::Option(_)) => {}
                None => {
                    let hint = f
                        .doc
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "state it explicitly".to_string());
                    self.err(
                        Code::MissingKey,
                        format!("`{child}` is required"),
                        node.span,
                        "missing here",
                    )
                    .hint = Some(hint);
                }
            }
        }
        for (key, kspan, _) in entries {
            if !fields.iter().any(|f| &f.name == key) {
                let known: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
                let msg = format!("`{}` is not a declared key", join(path, key));
                let hint = if known.is_empty() {
                    "this table takes no keys".to_string()
                } else {
                    format!("expected one of: {}", known.join(", "))
                };
                self.err(Code::UnknownKey, msg, *kspan, "unknown key").hint = Some(hint);
            }
        }
    }

    fn check_prim(&mut self, node: &PNode, p: Prim, path: &str) {
        let ok = match (p, &node.val) {
            (Prim::Bool, PVal::Bool(_)) => true,
            (Prim::U8, PVal::Int(i)) => (0..=255).contains(i),
            (Prim::U16, PVal::Int(i)) => (0..=65_535).contains(i),
            (Prim::U32, PVal::Int(i)) => (0..=4_294_967_295).contains(i),
            (Prim::U64, PVal::Int(i)) => *i >= 0,
            (Prim::I64, PVal::Int(_)) => true,
            (Prim::F64, PVal::Float(_) | PVal::Int(_)) => true,
            (Prim::String | Prim::Bytes, PVal::Str(_)) => true,
            (Prim::Duration, PVal::Str(s)) => lit::duration_ms(s).is_some(),
            _ => false,
        };
        if !ok {
            let want = match p {
                Prim::Bool => "a boolean",
                Prim::U8 | Prim::U16 | Prim::U32 | Prim::U64 => "a non-negative integer in range",
                Prim::I64 => "an integer",
                Prim::F64 => "a number",
                Prim::String | Prim::Bytes => "a string",
                Prim::Duration => "a duration such as \"30s\" or \"7d\"",
            };
            self.wrong(node, want, path);
        }
    }

    fn check_refinements(&mut self, node: &PNode, u: &TyUse, path: &str) {
        let r = &u.refine;
        if let (Some((lo, hi)), PVal::Str(s)) = (r.len, &node.val) {
            let n = s.chars().count() as u64;
            if n < lo || n > hi {
                let msg = format!("`{path}` has length {n}; it must be {lo}..{hi}");
                self.err(Code::RefinementViolated, msg, node.span, "wrong length");
            }
        }
        let num = match node.val {
            PVal::Int(i) => Some(i as f64),
            PVal::Float(f) => Some(f),
            _ => None,
        };
        if let (Some((lo, hi)), Some(n)) = (r.range, num)
            && (n < lo || n > hi)
        {
            self.err(
                Code::RefinementViolated,
                format!("`{path}` is {n}; it must be in {lo}..{hi}"),
                node.span,
                "out of range",
            );
        }
        if let (Some(p), PVal::Str(s)) = (&r.pattern, &node.val)
            && regex::Regex::new(p).is_ok_and(|re| !re.is_match(s))
        {
            self.err(
                Code::RefinementViolated,
                format!("`{path}` does not match {p}"),
                node.span,
                "does not match",
            );
        }
    }

    pub fn wrong(&mut self, node: &PNode, want: &str, path: &str) {
        let msg = format!("`{path}` must be {want}, found {}", node.kind());
        self.err(Code::WrongType, msg, node.span, "wrong type");
    }
}

/// The profile spellings of a field-less enum's variants.
pub fn enum_values(model: &Model, ty: &Ty) -> Option<Vec<String>> {
    let Ty::Named(key) = ty else { return None };
    match &model.types.get(key)?.def {
        TypeDef::Enum { variants } => Some(variants.iter().map(|v| lit::snake(&v.name)).collect()),
        TypeDef::Alias { target, .. } => enum_values(model, &target.ty),
        TypeDef::Record { .. } => None,
    }
}

pub fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_string()
    } else {
        format!("{path}.{key}")
    }
}
