//! Deployment files rendered from profiles. Pure: it receives the files' current text and
//! returns the text they should have, or the drift between the two.

mod emit;
mod resolve;
pub mod spec;
mod yaml;

pub use emit::text;
pub use resolve::Job;

use portolan_check::ptree::PNode;
use portolan_model::Model;
use portolan_syntax::{Code, Diagnostic, FileId, Label, Span};
use toml_edit::{DocumentMut, Item};

/// The render jobs of a project, each resolved against its profile.
pub fn jobs(
    config: &PNode,
    config_file: FileId,
    model: &Model,
    profiles: &[(String, PNode)],
    diags: &mut Vec<Diagnostic>,
) -> Vec<Job> {
    spec::specs(config, config_file, diags)
        .iter()
        .filter_map(|s| resolve::resolve(s, profiles, model, config_file, diags))
        .collect()
}

/// Where a rendered file differs from what its profile gives, reported at the declaration
/// (the render spec in portolan.toml), never at the output.
pub fn compare(job: &Job, existing: Option<&str>, config_file: FileId) -> Vec<Diagnostic> {
    let file = &job.spec.file;
    let drift = |at: Span, msg: String| {
        Diagnostic::error(Code::OutputDrift, msg, Label::new(config_file, at, "declared here"))
            .with_hint("run `portolan render` and commit the result; change values in the profile, never in the output")
    };
    let Some(existing) = existing else {
        return vec![drift(job.spec.at, format!("`{file}` does not exist"))];
    };
    if job.spec.mode == spec::Mode::File {
        return match text(job, None) {
            Ok(t) if t == existing => Vec::new(),
            Ok(_) => vec![drift(
                job.spec.at,
                format!(
                    "`{file}` is not what profile `{}` renders",
                    job.spec.profile
                ),
            )],
            Err(e) => vec![drift(job.spec.at, e)],
        };
    }
    let doc: DocumentMut = match existing.parse() {
        Ok(d) => d,
        Err(e) => {
            return vec![drift(
                job.spec.at,
                format!("`{file}` is not valid TOML: {e}"),
            )];
        }
    };
    let mut out = Vec::new();
    for (k, want) in &job.values {
        let mut at: Option<&Item> = Some(doc.as_item());
        for part in &k.out {
            at = at.and_then(|i| i.get(part.as_str()));
        }
        let have = at.and_then(emit::toml_json);
        if have.as_ref() != Some(want) {
            let shown = have.map_or_else(|| "missing".to_string(), |h| h.to_string());
            out.push(drift(
                k.at,
                format!(
                    "`{}` in `{file}` is {shown}; profile `{}` gives {want}",
                    k.out.join("."),
                    job.spec.profile
                ),
            ));
        }
    }
    out
}
