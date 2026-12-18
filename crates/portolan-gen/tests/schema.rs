//! The generated schema agrees with the checker: the example profiles validate, and each
//! structural mutation the checker refuses is refused by the schema too.

use portolan_check::ptree::{PNode, PVal, parse as parse_toml};
use portolan_gen::{profile_schema, to_text};
use portolan_model::{Model, ModelOptions, build};
use portolan_syntax::{SourceMap, parse};
use serde_json::{Value, json};

const PORTS: &[(&str, &str)] = &[
    (
        "common.ports",
        include_str!("../../../examples/shop/ports/common.ports"),
    ),
    (
        "storage.ports",
        include_str!("../../../examples/shop/ports/storage.ports"),
    ),
    (
        "payments.ports",
        include_str!("../../../examples/shop/ports/payments.ports"),
    ),
    (
        "relay.ports",
        include_str!("../../../examples/shop/ports/relay.ports"),
    ),
];
const PRODUCTION: &str = include_str!("../../../examples/shop/profiles/production.toml");
const LOCAL: &str = include_str!("../../../examples/shop/profiles/local.toml");
const COMMITTED: &str = include_str!("../../../examples/shop/gen/profile.schema.json");

fn model() -> Model {
    let mut map = SourceMap::default();
    let files: Vec<_> = PORTS
        .iter()
        .map(|(n, s)| {
            let id = map.add(*n, *s);
            (id, parse(s, id).file)
        })
        .collect();
    build(
        &map,
        &files,
        &ModelOptions {
            max_series_per_metric: 100,
        },
    )
    .0
}

fn json_of(n: &PNode) -> Value {
    match &n.val {
        PVal::Str(s) | PVal::Date(s) => json!(s),
        PVal::Int(i) => json!(i),
        PVal::Float(f) => json!(f),
        PVal::Bool(b) => json!(b),
        PVal::Array(items) => Value::Array(items.iter().map(json_of).collect()),
        PVal::Table(entries) => Value::Object(
            entries
                .iter()
                .map(|(k, _, v)| (k.clone(), json_of(v)))
                .collect(),
        ),
    }
}

fn valid(schema: &Value, toml: &str) -> bool {
    let instance = json_of(&parse_toml(toml).expect("valid TOML"));
    jsonschema::validator_for(schema)
        .expect("a valid schema")
        .is_valid(&instance)
}

fn edit(src: &str, from: &str, to: &str) -> String {
    assert!(src.contains(from), "the edit `{from}` no longer applies");
    src.replacen(from, to, 1)
}

#[test]
fn the_committed_schema_is_current() {
    assert_eq!(
        to_text(&profile_schema(&model())),
        COMMITTED,
        "regenerate with `portolan gen`"
    );
}

#[test]
fn the_example_profiles_validate() {
    let schema = profile_schema(&model());
    assert!(valid(&schema, PRODUCTION));
    assert!(valid(&schema, LOCAL));
}

#[test]
fn structural_errors_fail_the_schema_too() {
    let schema = profile_schema(&model());
    let mutations = [
        ("indexed = true\n", ""),
        ("indexed = true", "indexed = true\nindexd = true"),
        ("billing = true", "billing = \"yes\""),
        ("relay2.shop.example.com", "Relay2_Shop"),
        ("adapter = \"s3\"", "adapter = \"fake\""),
        (
            "[\"S3_ACCESS_KEY\", \"S3_SECRET_KEY\"]",
            "[\"S3_ACCESS_KEY\"]",
        ),
        ("ssh_user = \"deploy\"", "ssh_user = \"deploy\", port = 22"),
        ("shares = \"relay\"", "shares = \"payments\""),
        ("[ports.edge]", "[ports.edges]"),
        ("criticality = \"optional\"", "criticality = \"vital\""),
        ("client_ip = true", "client_ip = true, tenant_ref = true"),
    ];
    for (from, to) in mutations {
        assert!(
            !valid(&schema, &edit(PRODUCTION, from, to)),
            "the schema accepted `{from}` -> `{to}`"
        );
    }
}
