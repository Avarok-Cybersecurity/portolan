mod common;
use common::*;

#[test]
fn the_example_project_resolves_without_diagnostics() {
    let (m, diags, map) = model(SHOP);
    assert!(diags.is_empty(), "{}", show(&map, &diags));
    assert_eq!(m.ports.len(), 4);
    assert_eq!(m.adapters.len(), 9);
    assert!(m.adapters["minio"].planned && !m.adapters["s3"].planned);
    assert_eq!(m.adapters["vps-relay"].implements, vec!["relay", "edge"]);
    let store = &m.ports["object-store"];
    assert!(store.fails_closed);
    assert_eq!(
        store
            .ops
            .iter()
            .find(|o| o.name == "put")
            .and_then(|o| o.req.timeout_ms),
        Some(30_000)
    );
    assert_eq!(store.metrics[0].series, 2);
    assert_eq!(
        store.required_cases(),
        vec![
            "put.idempotent",
            "put.durability",
            "put.timeout",
            "get.timeout",
            "get.readonly",
            "head.timeout",
            "head.readonly",
            "delete.idempotent",
            "delete.timeout",
            "semantics.read_after_write",
            "semantics.conditional_put",
            "fails_closed",
        ]
    );
    assert_eq!(m.rules.len(), 5);
    assert_eq!(m.sections.len(), 1);
}
