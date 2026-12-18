//! Declared types as JSON Schema (draft 2020-12).

use portolan_model::{Field, Model, Prim, Ty, TyUse, TypeDef, lit};
use serde_json::{Map, Value, json};

pub const DURATION_PATTERN: &str = "^[0-9]+(ms|s|m|h|d)$";

pub fn ty_use(u: &TyUse) -> Value {
    let mut s = match &u.ty {
        Ty::Prim(p) => prim(*p),
        Ty::List(inner) => json!({ "type": "array", "items": ty_use(inner) }),
        Ty::Option(inner) => ty_use(inner),
        Ty::Map(_, v) => json!({ "type": "object", "additionalProperties": ty_use(v) }),
        Ty::Stream(_) => json!(false),
        Ty::Named(key) => json!({ "$ref": format!("#/$defs/{key}") }),
        Ty::Error => json!({}),
    };
    let Some(obj) = s.as_object_mut() else {
        return s;
    };
    if let Some((lo, hi)) = u.refine.len {
        obj.insert("minLength".into(), json!(lo));
        obj.insert("maxLength".into(), json!(hi));
    }
    if let Some((lo, hi)) = u.refine.range {
        obj.insert("minimum".into(), json!(lo));
        obj.insert("maximum".into(), json!(hi));
    }
    if let Some(p) = &u.refine.pattern {
        obj.insert("pattern".into(), json!(p));
    }
    s
}

fn prim(p: Prim) -> Value {
    match p {
        Prim::Bool => json!({ "type": "boolean" }),
        Prim::U8 => json!({ "type": "integer", "minimum": 0, "maximum": 255 }),
        Prim::U16 => json!({ "type": "integer", "minimum": 0, "maximum": 65535 }),
        Prim::U32 => json!({ "type": "integer", "minimum": 0, "maximum": 4_294_967_295_u64 }),
        Prim::U64 => json!({ "type": "integer", "minimum": 0 }),
        Prim::I64 => json!({ "type": "integer" }),
        Prim::F64 => json!({ "type": "number" }),
        Prim::String | Prim::Bytes => json!({ "type": "string" }),
        Prim::Duration => json!({ "type": "string", "pattern": DURATION_PATTERN }),
    }
}

/// A closed object: every non-optional field required, nothing else allowed.
pub fn record(fields: &[Field]) -> Value {
    let mut props = Map::new();
    let mut required = Vec::new();
    for f in fields {
        let mut s = ty_use(&f.ty);
        describe(&mut s, &f.doc);
        props.insert(f.name.clone(), s);
        if !matches!(f.ty.ty, Ty::Option(_)) {
            required.push(json!(f.name));
        }
    }
    json!({ "type": "object", "additionalProperties": false, "required": required, "properties": props })
}

pub fn describe(s: &mut Value, doc: &[String]) {
    if let (Some(obj), false) = (s.as_object_mut(), doc.is_empty()) {
        obj.insert("description".into(), json!(doc.join("\n")));
    }
}

/// `$defs` for every named type.
pub fn defs(model: &Model) -> Map<String, Value> {
    let mut defs = Map::new();
    for (key, t) in &model.types {
        let mut s = match &t.def {
            TypeDef::Alias { target, .. } => ty_use(target),
            TypeDef::Record { fields } => record(fields),
            TypeDef::Enum { variants } => {
                let names: Vec<String> = variants.iter().map(|v| lit::snake(&v.name)).collect();
                json!({ "type": "string", "enum": names })
            }
        };
        describe(&mut s, &t.doc);
        defs.insert(key.clone(), s);
    }
    defs
}
