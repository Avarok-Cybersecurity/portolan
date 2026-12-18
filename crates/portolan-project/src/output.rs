//! Rendering a report for people (text), for scripts (JSON) and for code scanning (SARIF 2.1.0).

use crate::Report;
use portolan_syntax::{Diagnostic, Label, Severity, render};
use serde_json::{Value, json};

pub fn text(r: &Report) -> String {
    let mut out: String = r.diags.iter().map(|d| render::to_text(&r.map, d)).collect();
    out.push_str(&format!("{}; {} errors\n", r.summary, errors(r)));
    out
}

pub fn errors(r: &Report) -> usize {
    r.diags.iter().filter(|d| d.is_error()).count()
}

fn location(r: &Report, l: &Label) -> Value {
    let f = r.map.get(l.file);
    let (line, col) = f.line_col(l.span.start as usize);
    let (end_line, end_col) = f.line_col(l.span.end as usize);
    json!({ "file": f.name, "line": line, "column": col, "end_line": end_line, "end_column": end_col, "message": l.message })
}

pub fn json(r: &Report) -> String {
    let diags: Vec<Value> = r
        .diags
        .iter()
        .map(|d| {
            json!({
                "code": d.code.id(),
                "severity": severity(d),
                "message": d.message,
                "primary": location(r, &d.primary),
                "related": d.secondary.iter().map(|l| location(r, l)).collect::<Vec<_>>(),
                "hint": d.hint,
            })
        })
        .collect();
    let v = json!({ "summary": r.summary, "errors": errors(r), "diagnostics": diags });
    serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
}

fn severity(d: &Diagnostic) -> &'static str {
    match d.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

fn sarif_location(r: &Report, l: &Label) -> Value {
    let loc = location(r, l);
    json!({ "physicalLocation": {
        "artifactLocation": { "uri": loc["file"] },
        "region": { "startLine": loc["line"], "startColumn": loc["column"], "endLine": loc["end_line"], "endColumn": loc["end_column"] },
    }, "message": { "text": l.message } })
}

pub fn sarif(r: &Report) -> String {
    let mut codes: Vec<_> = r.diags.iter().map(|d| d.code).collect();
    codes.sort();
    codes.dedup();
    let rules: Vec<Value> = codes
        .iter()
        .map(|c| json!({ "id": c.id(), "shortDescription": { "text": c.summary() } }))
        .collect();
    let results: Vec<Value> = r
        .diags
        .iter()
        .map(|d| {
            let text = match &d.hint {
                Some(h) => format!("{} ({h})", d.message),
                None => d.message.clone(),
            };
            json!({
                "ruleId": d.code.id(),
                "level": severity(d),
                "message": { "text": text },
                "locations": [sarif_location(r, &d.primary)],
                "relatedLocations": d.secondary.iter().map(|l| sarif_location(r, l)).collect::<Vec<_>>(),
            })
        })
        .collect();
    let v = json!({
        "version": "2.1.0",
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "runs": [{ "tool": { "driver": { "name": "portolan", "rules": rules } }, "results": results }],
    });
    serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
}
