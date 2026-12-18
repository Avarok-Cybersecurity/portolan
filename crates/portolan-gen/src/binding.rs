//! The schema of one port binding: one alternative per adapter, each closed.

use crate::types::{DURATION_PATTERN, record};
use portolan_model::{Adapter, Model, Port};
use serde_json::{Map, Value, json};

pub fn defs(model: &Model, defs: &mut Map<String, Value>) {
    defs.insert(
        "slo".into(),
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["objective", "window", "indicator"],
            "properties": {
                "objective": { "type": "number", "exclusiveMinimum": 0, "maximum": 1 },
                "window": { "type": "string", "pattern": DURATION_PATTERN },
                "indicator": { "type": "string" },
                "latency_p95_s": { "type": "number" },
            },
        }),
    );
    defs.insert(
        "readiness".into(),
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["state", "expires"],
            "properties": {
                "state": { "enum": ["provisional", "planned"] },
                "expires": { "type": "string", "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}$" },
            },
        }),
    );
    defs.insert(
        "criticality".into(),
        json!({ "enum": ["critical", "degradable", "optional"] }),
    );
    for port in model.ports.values() {
        let adapters: Vec<&Adapter> = model
            .adapters
            .values()
            .filter(|a| a.implements.contains(&port.name))
            .collect();
        let mut alternatives: Vec<Value> = adapters
            .iter()
            .map(|a| alternative(model, port, a))
            .collect();
        alternatives.extend(adapters.iter().filter_map(|a| shared(port, a)));
        let mut s = json!({ "oneOf": alternatives });
        crate::types::describe(&mut s, &port.doc);
        defs.insert(format!("binding.{}", port.name), s);
    }
}

fn common(port: &Port, adapter: &Adapter) -> (Map<String, Value>, Vec<Value>) {
    let mut props = Map::new();
    let mut doc = json!({ "const": adapter.name });
    crate::types::describe(&mut doc, &adapter.doc);
    props.insert("adapter".into(), doc);
    props.insert(
        "criticality".into(),
        json!({ "$ref": "#/$defs/criticality" }),
    );
    props.insert("slo".into(), json!({ "$ref": "#/$defs/slo" }));
    props.insert("readiness".into(), json!({ "$ref": "#/$defs/readiness" }));
    let mut require = Map::new();
    for op in port.ops.iter().filter(|o| o.req.timeout_ms.is_some()) {
        require.insert(
            op.name.clone(),
            json!({
                "type": "object", "additionalProperties": false,
                "properties": { "timeout": { "type": "string", "pattern": DURATION_PATTERN } },
            }),
        );
    }
    props.insert(
        "require".into(),
        json!({ "type": "object", "additionalProperties": false, "properties": require }),
    );
    (props, vec![json!("adapter"), json!("criticality")])
}

fn alternative(model: &Model, port: &Port, adapter: &Adapter) -> Value {
    let (mut props, mut required) = common(port, adapter);
    if !adapter.params.is_empty() {
        props.insert("params".into(), record(&adapter.params));
        required.push(json!("params"));
    }
    if !adapter.secrets.is_empty() {
        let names: Vec<&str> = adapter.secrets.iter().map(|s| s.name.as_str()).collect();
        let optional: Vec<&str> = adapter
            .secrets
            .iter()
            .filter(|s| s.optional)
            .map(|s| s.name.as_str())
            .collect();
        props.insert("secrets".into(), json!({
            "type": "array",
            "uniqueItems": true,
            "minItems": names.len(),
            "maxItems": names.len(),
            "items": { "anyOf": [
                { "enum": names },
                { "type": "object", "additionalProperties": false, "required": ["name", "required"],
                  "properties": { "name": { "enum": optional }, "required": { "const": false } } },
            ] },
        }));
        required.push(json!("secrets"));
    }
    if adapter.composite {
        let members: Vec<&str> = model
            .adapters
            .values()
            .filter(|a| !a.composite && a.implements.contains(&port.name))
            .map(|a| a.name.as_str())
            .collect();
        props.insert(
            "members".into(),
            json!({ "type": "array", "minItems": 1, "items": { "enum": members } }),
        );
        required.push(json!("members"));
    }
    json!({ "type": "object", "additionalProperties": false, "required": required, "properties": props })
}

/// The `shares = "<port>"` form, for adapters that implement several ports.
fn shared(port: &Port, adapter: &Adapter) -> Option<Value> {
    let others: Vec<&String> = adapter
        .implements
        .iter()
        .filter(|p| **p != port.name)
        .collect();
    if others.is_empty() {
        return None;
    }
    let (mut props, mut required) = common(port, adapter);
    props.insert("shares".into(), json!({ "enum": others }));
    required.push(json!("shares"));
    Some(
        json!({ "type": "object", "additionalProperties": false, "required": required, "properties": props }),
    )
}
