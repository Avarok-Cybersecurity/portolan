//! `portolan check` and `portolan gen`: build the filesystem tree, run the pure pipeline, print.

use crate::Format;
use crate::fs_tree::{FsTree, today};
use portolan_check::CheckInputs;
use portolan_project::{Report, load, output};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;

pub fn check(root: PathBuf, format: Format, date: Option<String>) -> Result<ExitCode, String> {
    let tree = FsTree { root };
    // Readiness records arrive with `portolan ready` (a later milestone); until then none exist.
    let inputs = CheckInputs {
        today: date.unwrap_or_else(today),
        ready: BTreeSet::new(),
    };
    let report = portolan_project::check(&tree, &inputs);
    print_report(&report, format);
    Ok(exit(&report))
}

pub fn generate(root: PathBuf, check: bool) -> Result<ExitCode, String> {
    let tree = FsTree { root: root.clone() };
    let loaded = match load(&tree) {
        Ok(l) if !l.diags.iter().any(|d| d.is_error()) => l,
        Ok(l) => {
            let report = Report {
                map: l.map,
                diags: l.diags,
                summary: "nothing generated".into(),
            };
            print_report(&report, Format::Text);
            return Ok(ExitCode::FAILURE);
        }
        Err(report) => {
            print_report(&report, Format::Text);
            return Ok(ExitCode::FAILURE);
        }
    };
    if check {
        let diags = portolan_project::drift(&tree, &loaded);
        let report = Report {
            map: loaded.map,
            diags,
            summary: "generated files compared".into(),
        };
        print_report(&report, Format::Text);
        return Ok(exit(&report));
    }
    for (path, text) in portolan_project::generate(&loaded) {
        let full = root.join(&path);
        if let Some(dir) = full.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        std::fs::write(&full, text).map_err(|e| format!("cannot write {}: {e}", full.display()))?;
        println!("wrote {path}");
    }
    Ok(ExitCode::SUCCESS)
}

fn print_report(r: &Report, format: Format) {
    let out = match format {
        Format::Text => output::text(r),
        Format::Json => output::json(r),
        Format::Sarif => output::sarif(r),
    };
    print!("{out}");
}

fn exit(r: &Report) -> ExitCode {
    if output::errors(r) == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
