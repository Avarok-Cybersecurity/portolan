//! The self-test passes, covers every code, and embeds exactly the example project.

use portolan_selftest::{Failure, cases, corpus::FILES, run};
use portolan_syntax::Code;
use std::path::Path;

#[test]
fn every_code_is_detected() {
    assert_eq!(run(), Vec::<Failure>::new());
}

#[test]
fn every_code_has_exactly_one_case() {
    for code in Code::ALL {
        assert_eq!(
            cases::all().filter(|(c, _)| c == code).count(),
            1,
            "{}",
            code.id()
        );
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).expect("readable").flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[test]
fn the_corpus_embeds_every_example_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shop");
    let mut on_disk = Vec::new();
    walk(&root, &root, &mut on_disk);
    on_disk.sort();
    let mut embedded: Vec<String> = FILES.iter().map(|(p, _)| p.to_string()).collect();
    embedded.sort();
    assert_eq!(embedded, on_disk);
}
