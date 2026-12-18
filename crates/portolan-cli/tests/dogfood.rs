//! portolan holds itself to its own rule: only the CLI performs I/O. Every other crate (and the
//! wasm build of it) reaches files, processes and the network only through the traits the CLI
//! implements.

use portolan_scan::{Forbid, Modules, ScanConfig, is_source, scan_file};
use portolan_syntax::FileId;
use std::path::Path;

fn sources(dir: &Path, out: &mut Vec<(String, String)>, root: &Path) {
    for e in std::fs::read_dir(dir).expect("readable").flatten() {
        let p = e.path();
        let rel = p
            .strip_prefix(root)
            .expect("inside")
            .to_string_lossy()
            .replace('\\', "/");
        if p.is_dir() {
            sources(&p, out, root);
        } else if is_source(&rel) {
            out.push((rel, std::fs::read_to_string(&p).expect("utf-8")));
        }
    }
}

#[test]
fn only_the_cli_touches_files_processes_or_the_network() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    sources(&root.join("crates"), &mut files, &root);
    assert!(
        files.len() > 40,
        "the scan saw the workspace ({} files)",
        files.len()
    );
    let cli_and_its_tests = vec![
        "crates/portolan-cli".to_string(),
        "crates/portolan-selftest/tests".to_string(),
    ];
    let cfg = ScanConfig {
        vendors: Default::default(),
        forbid: ["std::fs", "std::process", "std::net", "std::env"]
            .iter()
            .map(|p| Forbid {
                path: p.to_string(),
                allowed_in: cli_and_its_tests.clone(),
            })
            .collect(),
    };
    let found: Vec<String> = files
        .iter()
        .flat_map(|(path, text)| scan_file(FileId(0), path, text, &cfg, &Modules::default(), &[]))
        .map(|f| format!("{} {}: {}", f.diag.code.id(), f.path, f.diag.message))
        .collect();
    assert_eq!(found, Vec::<String>::new());
}
