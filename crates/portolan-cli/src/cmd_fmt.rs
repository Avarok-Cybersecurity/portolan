//! `portolan fmt`: reads files, asks the pure formatter, writes or reports.

use portolan_syntax::{SourceMap, fmt, render};
use std::path::PathBuf;
use std::process::ExitCode;

pub fn run(files: &[PathBuf], check: bool) -> Result<ExitCode, String> {
    let mut unformatted = 0usize;
    let mut broken = 0usize;
    for path in files {
        let src = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        match fmt::format(&src) {
            Ok(out) if out == src => {}
            Ok(_) if check => {
                unformatted += 1;
                println!("would reformat {}", path.display());
            }
            Ok(out) => {
                std::fs::write(path, out)
                    .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
                println!("formatted {}", path.display());
            }
            Err(diags) => {
                broken += 1;
                // The formatter parses one file as FileId(0): the only file in this map.
                let mut map = SourceMap::default();
                map.add(path.display().to_string(), src);
                for d in diags {
                    eprint!("{}", render::to_text(&map, &d));
                }
            }
        }
    }
    println!(
        "{} files checked, {unformatted} need formatting, {broken} have syntax errors",
        files.len()
    );
    Ok(if unformatted + broken == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
