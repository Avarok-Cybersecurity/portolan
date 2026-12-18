//! The example project, embedded, and the edits that break it.

use portolan_project::MemTree;

macro_rules! embed {
    ($($p:literal),* $(,)?) => {
        /// Every file of `examples/shop`, by path relative to it.
        pub const FILES: &[(&str, &str)] = &[$(($p, include_str!(concat!("../../../examples/shop/", $p)))),*];
    };
}

embed!(
    "portolan.toml",
    "vendors.json",
    "ports/common.ports",
    "ports/storage.ports",
    "ports/payments.ports",
    "ports/relay.ports",
    "profiles/production.toml",
    "profiles/local.toml",
    "suites/object-store/cases.json",
    "suites/payments/cases.json",
    "suites/relay/cases.json",
    "suites/edge/cases.json",
    "gen/profile.schema.json",
    "src/core.rs",
    "src/adapters/s3/lib.rs",
    "src/adapters/disk/lib.rs",
    "src/adapters/replicated/lib.rs",
    "src/adapters/relay_chain/lib.rs",
    "src/adapters/vps/lib.rs",
    "src/adapters/managed_relay/lib.rs",
    "web/adapters/stripe/index.ts",
    "web/adapters/fake-payments/index.ts",
    "deploy/production.json",
    "deploy/compose.production.yaml",
    "deploy/wrangler.toml",
);

/// The date the corpus is judged at, so its provisional readiness records never expire.
pub const TODAY: &str = "2026-12-18";

pub fn shop() -> MemTree {
    FILES
        .iter()
        .fold(MemTree::default(), |t, (p, s)| t.with(p, s))
}

#[derive(Debug, Clone, Copy)]
pub enum Edit {
    /// Replace the first occurrence of `from`, which must occur.
    Replace(&'static str, &'static str, &'static str),
    Remove(&'static str),
    Put(&'static str, &'static str),
}

/// Applies an edit; `false` if it did not apply (the corpus is stale, not the checker right).
pub fn apply(tree: &mut MemTree, edit: Edit) -> bool {
    match edit {
        Edit::Replace(file, from, to) => match tree.files.get_mut(file) {
            Some(text) if text.contains(from) => {
                *text = text.replacen(from, to, 1);
                true
            }
            _ => false,
        },
        Edit::Remove(file) => tree.files.remove(file).is_some(),
        Edit::Put(file, text) => {
            tree.files.insert(file.to_string(), text.to_string());
            true
        }
    }
}
