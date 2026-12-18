//! `portolan check` and `portolan gen`: build the filesystem tree, run the pure pipeline, print.

use crate::Format;
use crate::fs_tree::{FsTree, today};
use portolan_check::CheckInputs;
use portolan_project::{Report, load, output};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;

fn inputs(date: Option<String>) -> CheckInputs {
    // Readiness records arrive with `portolan ready` (a later milestone); until then none exist.
    CheckInputs {
        today: date.unwrap_or_else(today),
        ready: BTreeSet::new(),
    }
}

pub fn baseline(root: PathBuf, grow: bool, date: Option<String>) -> Result<ExitCode, String> {
    let tree = FsTree { root: root.clone() };
    match portolan_project::scan::rebaseline(&tree, &inputs(date), grow) {
        Ok((path, text)) => {
            write(&root, &path, &text)?;
            println!("wrote {path}");
            Ok(ExitCode::SUCCESS)
        }
        Err(problems) => {
            for p in &problems {
                eprintln!("{p}");
            }
            eprintln!("baseline not written; fix these, or pass --grow and review the diff");
            Ok(ExitCode::FAILURE)
        }
    }
}

fn write(root: &std::path::Path, path: &str, text: &str) -> Result<(), String> {
    let full = root.join(path);
    if let Some(dir) = full.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(&full, text).map_err(|e| format!("cannot write {}: {e}", full.display()))
}

pub fn check(root: PathBuf, format: Format, date: Option<String>) -> Result<ExitCode, String> {
    let tree = FsTree { root };
    let inputs = inputs(date);
    let report = portolan_project::check(&tree, &inputs);
    print_report(&report, format);
    Ok(exit(&report))
}

pub fn render(root: PathBuf, check: bool) -> Result<ExitCode, String> {
    let tree = FsTree { root: root.clone() };
    let loaded = match load(&tree) {
        Ok(l) if !l.diags.iter().any(|d| d.is_error()) => l,
        Ok(l) => {
            return Ok(fail(Report {
                map: l.map,
                diags: l.diags,
                summary: "nothing rendered".into(),
            }));
        }
        Err(report) => return Ok(fail(report)),
    };
    if check {
        let diags = portolan_project::render::drift(&tree, &loaded);
        let report = Report {
            map: loaded.map,
            diags,
            summary: "rendered files compared".into(),
        };
        print_report(&report, Format::Text);
        return Ok(exit(&report));
    }
    match portolan_project::render::outputs(&tree, &loaded) {
        Ok(files) => {
            for (path, text) in files {
                write(&root, &path, &text)?;
                println!("wrote {path}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(diags) => Ok(fail(Report {
            map: loaded.map,
            diags,
            summary: "nothing rendered".into(),
        })),
    }
}

fn fail(report: Report) -> ExitCode {
    print_report(&report, Format::Text);
    ExitCode::FAILURE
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
        write(&root, &path, &text)?;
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
