//! `[[render]]` entries of portolan.toml.

use portolan_check::ptree::{PNode, PVal};
use portolan_syntax::{Code, Diagnostic, FileId, Label, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Toml,
    Json,
    Yaml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// portolan writes the whole file.
    File,
    /// portolan owns only the listed keys of a hand-written TOML file.
    Keys,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A profile path: `ports.object-store.params.bucket`.
    Path(Vec<String>),
    /// `union(provides.<key>)`, or joined into one string with `union(provides.<key>, "<sep>")`.
    Union { key: String, sep: Option<String> },
    /// `text(<path>)`: a scalar as a string, for files whose values are all strings.
    Text(Vec<String>),
    /// `join(<path>, "<sep>")`: a list of scalars as one string.
    Join { path: Vec<String>, sep: String },
    /// `json(<path>)`: the value as compact JSON text.
    Json(Vec<String>),
    /// `format("https://{environment.apex}")`: a string with profile scalars filled in.
    Format(String),
}

#[derive(Debug, Clone)]
pub struct KeySpec {
    pub out: Vec<String>,
    pub source: Source,
    /// The mapping's line in portolan.toml: where drift in this key is reported.
    pub at: Span,
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub profile: String,
    pub file: String,
    pub format: Format,
    pub mode: Mode,
    pub keys: Vec<KeySpec>,
    /// The `file = ...` entry: where whole-file drift is reported.
    pub at: Span,
}

const KEYS: [&str; 5] = ["profile", "file", "format", "mode", "keys"];

pub fn specs(root: &PNode, file: FileId, diags: &mut Vec<Diagnostic>) -> Vec<Spec> {
    let items = match root.get("render").map(|r| &r.val) {
        None => return Vec::new(),
        Some(PVal::Array(items)) => items,
        Some(_) => {
            diags.push(err(
                file,
                root.get("render").map_or(Span::new(0, 0), |r| r.span),
                "`render` must be an array of tables: `[[render]]`",
            ));
            return Vec::new();
        }
    };
    items
        .iter()
        .filter_map(|item| one(item, file, diags))
        .collect()
}

fn one(item: &PNode, file: FileId, diags: &mut Vec<Diagnostic>) -> Option<Spec> {
    let before = diags.len();
    for (k, ks, _) in item.entries() {
        if !KEYS.contains(&k.as_str()) {
            diags.push(err(file, *ks, &format!("`{k}` is not a render key")));
        }
    }
    let text = |k: &str, diags: &mut Vec<Diagnostic>| match item.get(k).and_then(PNode::as_str) {
        Some(s) => s.to_string(),
        None => {
            diags.push(err(
                file,
                item.span,
                &format!("each `[[render]]` needs `{k}`, a string"),
            ));
            String::new()
        }
    };
    let profile = text("profile", diags);
    let path = text("file", diags);
    let format = match text("format", diags).as_str() {
        "toml" => Some(Format::Toml),
        "json" => Some(Format::Json),
        "yaml" => Some(Format::Yaml),
        _ => None,
    };
    let mode = match text("mode", diags).as_str() {
        "file" => Some(Mode::File),
        "keys" => Some(Mode::Keys),
        _ => None,
    };
    let at = item
        .entry("file")
        .map_or(item.span, |(ks, v)| ks.to(v.span));
    if format.is_none() || mode.is_none() {
        diags.push(err(
            file,
            item.span,
            "`format` is toml, json or yaml; `mode` is file or keys",
        ));
    }
    if mode == Some(Mode::Keys) && format != Some(Format::Toml) {
        diags.push(err(
            file,
            at,
            "keys mode edits TOML only; render JSON and YAML as whole files",
        ));
    }
    let mut keys = Vec::new();
    match item.get("keys") {
        Some(k) if matches!(k.val, PVal::Table(_)) && !k.entries().is_empty() => {
            for (out, ks, src) in k.entries() {
                match src.as_str().and_then(source) {
                    Some(source) => keys.push(KeySpec { out: out.split('.').map(str::to_string).collect(), source, at: ks.to(src.span) }),
                    None => diags.push(err(file, src.span, "a source is a profile path, `union(provides.<key>[, \"<sep>\"])`, `text(<path>)`, `join(<path>, \"<sep>\")`, `json(<path>)` or `format(\"…{<path>}…\")`")),
                }
            }
        }
        _ => diags.push(err(
            file,
            item.span,
            "`keys` must map at least one output key to a source",
        )),
    }
    let (Some(format), Some(mode), true) = (format, mode, diags.len() == before) else {
        return None;
    };
    Some(Spec {
        profile,
        file: path,
        format,
        mode,
        keys,
        at,
    })
}

fn source(text: &str) -> Option<Source> {
    let re =
        regex::Regex::new(r#"^union\(provides\.([a-z][a-z0-9_]*)(?:,\s*"([^"]*)")?\)$"#).ok()?;
    if let Some(c) = re.captures(text) {
        return Some(Source::Union {
            key: c[1].to_string(),
            sep: c.get(2).map(|m| m.as_str().to_string()),
        });
    }
    let call = regex::Regex::new(r#"^(text|join|json|format)\((.*)\)$"#).ok()?;
    if let Some(c) = call.captures(text) {
        let args = &c[2];
        return match &c[1] {
            "text" => path(args).map(Source::Text),
            "json" => path(args).map(Source::Json),
            "format" => quoted(args).map(|t| Source::Format(t.to_string())),
            _ => {
                let (p, sep) = args.split_once(',')?;
                Some(Source::Join {
                    path: path(p.trim())?,
                    sep: quoted(sep.trim())?.to_string(),
                })
            }
        };
    }
    path(text).map(Source::Path)
}

fn quoted(text: &str) -> Option<&str> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains('"')).then_some(inner)
}

fn path(text: &str) -> Option<Vec<String>> {
    let parts: Vec<String> = text.split('.').map(str::to_string).collect();
    parts
        .iter()
        .all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
        .then_some(parts)
}

fn err(file: FileId, span: Span, msg: &str) -> Diagnostic {
    Diagnostic::error(Code::BadRenderSpec, msg, Label::new(file, span, "here"))
}
