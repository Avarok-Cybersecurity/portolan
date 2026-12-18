//! The scan baseline: findings that existed when a rule was adopted, counted per
//! (code, file, value). More sites than recorded fail; fewer make the entry stale, so the count
//! only goes down.

use portolan_scan::Finding;
use portolan_syntax::{Code, Diagnostic, FileId, Label, Span};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub type Key = (String, String, String);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Baseline {
    pub counts: BTreeMap<Key, u64>,
}

pub fn parse(text: &str) -> Result<Baseline, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if v.get("version") != Some(&json!(1)) {
        return Err("expected `\"version\": 1`".into());
    }
    let entries = v
        .get("entries")
        .and_then(Value::as_array)
        .ok_or("expected an `entries` list")?;
    let mut out = Baseline::default();
    for e in entries {
        let field = |k: &str| e.get(k).and_then(Value::as_str).map(str::to_string);
        let (Some(code), Some(file), Some(value), Some(count)) = (
            field("code"),
            field("file"),
            field("value"),
            e.get("count").and_then(Value::as_u64),
        ) else {
            return Err("each entry needs code, file, value and count".into());
        };
        if !Code::from_id(&code).is_some_and(|c| {
            c.id().starts_with("P04") && c != Code::UnparsedSource && c != Code::StaleBaseline
        }) || count == 0
        {
            return Err(format!(
                "entry for `{file}` names a code that cannot be baselined, or a zero count"
            ));
        }
        out.counts.insert((code, file, value), count);
    }
    Ok(out)
}

/// One entry per line, sorted, so a change shows as a one-line diff.
pub fn to_text(b: &Baseline) -> String {
    let lines: Vec<String> = b
        .counts
        .iter()
        .map(|((code, file, value), count)| {
            format!(
                "    {}",
                json!({ "code": code, "file": file, "value": value, "count": count })
            )
        })
        .collect();
    format!(
        "{{\n  \"version\": 1,\n  \"entries\": [\n{}\n  ]\n}}\n",
        lines.join(",\n")
    )
    .replace("[\n\n  ]", "[]")
}

pub fn key(f: &Finding) -> Key {
    (
        f.diag.code.id().to_string(),
        f.path.clone(),
        f.value.clone(),
    )
}

pub fn of(findings: &[Finding]) -> Baseline {
    let mut b = Baseline::default();
    for f in findings {
        *b.counts.entry(key(f)).or_default() += 1;
    }
    b
}

/// The findings the baseline does not cover, plus one diagnostic per stale entry.
pub fn apply(findings: Vec<Finding>, b: &Baseline, file: FileId, text: &str) -> Vec<Diagnostic> {
    let seen = of(&findings);
    let mut out = Vec::new();
    for f in findings {
        let k = key(&f);
        let allowed = b.counts.get(&k).copied().unwrap_or(0);
        let n = seen.counts[&k];
        if n > allowed {
            let mut d = f.diag;
            if allowed > 0 {
                d.message = format!("{} ({n} sites; the baseline allows {allowed})", d.message);
            }
            out.push(d);
        }
    }
    for (k, allowed) in &b.counts {
        let now = seen.counts.get(k).copied().unwrap_or(0);
        if now < *allowed {
            let (code, path, value) = k;
            let msg = format!(
                "the baseline allows {allowed} `{code}` sites of `{value}` in `{path}`, but {now} remain"
            );
            out.push(
                Diagnostic::error(
                    Code::StaleBaseline,
                    msg,
                    Label::new(file, locate(text, k), "lower this count"),
                )
                .with_hint("run `portolan baseline` to record the lower count, and commit it"),
            );
        }
    }
    out
}

fn locate(text: &str, (code, file, value): &Key) -> Span {
    let needles = [
        format!("\"code\":{}", json!(code)),
        format!("\"file\":{}", json!(file)),
        format!("\"value\":{}", json!(value)),
    ];
    text.lines()
        .scan(0usize, |at, line| {
            let start = *at;
            *at += line.len() + 1;
            Some((start, line))
        })
        .find(|(_, line)| {
            let line = line.replace(' ', "");
            needles.iter().all(|n| line.contains(n.as_str()))
        })
        .map_or(Span::new(0, 0), |(start, line)| {
            Span::new(
                start + line.len() - line.trim_start().len(),
                start + line.len(),
            )
        })
}
