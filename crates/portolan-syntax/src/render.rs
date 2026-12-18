//! Plain-text rendering of diagnostics, in the familiar compiler layout:
//!
//! ```text
//! error[P0101]: expected `;`, found `}`
//!   --> ports/store.ports:3:14
//!    |
//!  3 | type Key = string }
//!    |                   ^ expected `;`
//!    = hint: …
//! ```

use crate::diag::{Diagnostic, Label, Severity};
use crate::source::SourceMap;
use std::fmt::Write;

pub fn to_text(map: &SourceMap, d: &Diagnostic) -> String {
    let mut out = String::new();
    let sev = match d.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    let _ = writeln!(out, "{sev}[{}]: {}", d.code.id(), d.message);
    snippet(&mut out, map, &d.primary, '^');
    for label in &d.secondary {
        snippet(&mut out, map, label, '-');
    }
    if let Some(hint) = &d.hint {
        let _ = writeln!(out, "   = hint: {hint}");
    }
    out
}

fn snippet(out: &mut String, map: &SourceMap, label: &Label, mark: char) {
    let file = map.get(label.file);
    let (line, col) = file.line_col(label.span.start as usize);
    let (end_line, end_col) = file.line_col(label.span.end as usize);
    let _ = writeln!(out, "  --> {}:{line}:{col}", file.name);
    let text = file.line(line);
    let width = line.to_string().len();
    let gutter = " ".repeat(width);
    let _ = writeln!(out, " {gutter} |");
    let _ = writeln!(out, " {line} | {text}");
    let last_col = if end_line == line {
        end_col.max(col + 1)
    } else {
        text.chars().count() + 2
    };
    let pad = " ".repeat(col - 1);
    let marks: String = std::iter::repeat_n(mark, last_col - col).collect();
    let _ = writeln!(out, " {gutter} | {pad}{marks} {}", label.message);
}
