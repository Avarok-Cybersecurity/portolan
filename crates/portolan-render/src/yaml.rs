//! A small YAML writer for rendered values: block maps and lists, double-quoted strings.

use serde_json::Value;

pub fn to_text(v: &Value) -> String {
    let mut out = String::new();
    block(v, 0, &mut out);
    out
}

fn block(v: &Value, indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    match v {
        Value::Object(m) if !m.is_empty() => {
            for (k, v) in m {
                match v {
                    Value::Object(c) if !c.is_empty() => {
                        out.push_str(&format!("{pad}{}:\n", key(k)));
                        block(v, indent + 2, out);
                    }
                    Value::Array(a) if !a.is_empty() => {
                        out.push_str(&format!("{pad}{}:\n", key(k)));
                        block(v, indent, out);
                    }
                    _ => out.push_str(&format!("{pad}{}: {}\n", key(k), scalar(v))),
                }
            }
        }
        Value::Array(a) if !a.is_empty() => {
            for item in a {
                match item {
                    Value::Object(c) if !c.is_empty() => {
                        let mut inner = String::new();
                        block(item, indent + 2, &mut inner);
                        out.push_str(&format!("{pad}- {}", inner.trim_start()));
                    }
                    _ => out.push_str(&format!("{pad}- {}\n", scalar(item))),
                }
            }
        }
        other => out.push_str(&format!("{pad}{}\n", scalar(other))),
    }
}

/// YAML 1.1 reads these bare words as booleans or null, and digits as numbers.
const AMBIGUOUS: [&str; 12] = [
    "y", "n", "yes", "no", "on", "off", "true", "false", "null", "~", "nan", "inf",
];

fn key(k: &str) -> String {
    let plain = !k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && !k.starts_with(|c: char| c.is_ascii_digit() || c == '-')
        && !AMBIGUOUS.contains(&k.to_ascii_lowercase().as_str());
    if plain {
        k.to_string()
    } else {
        scalar(&Value::String(k.to_string()))
    }
}

/// JSON's scalar syntax is valid YAML, and its strings can never be read as another type.
fn scalar(v: &Value) -> String {
    match v {
        Value::Object(_) => "{}".into(),
        Value::Array(_) => "[]".into(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn nested_maps_lists_and_quoting() {
        let v = json!({ "relay": { "hosts": ["a.example", "b.example"], "port": 443, "on": true }, "a.b": "x: y" });
        assert_eq!(
            super::to_text(&json!({ "No": 1, "443": 2, "ok": 3 })),
            "\"443\": 2\n\"No\": 1\nok: 3\n"
        );
        assert_eq!(
            super::to_text(&v),
            "\"a.b\": \"x: y\"\nrelay:\n  hosts:\n  - \"a.example\"\n  - \"b.example\"\n  \"on\": true\n  port: 443\n"
        );
    }
}
