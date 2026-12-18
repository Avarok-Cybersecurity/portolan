//! The render step: `[[render]]` jobs, their drift (part of `check`) and their output text.

use crate::{Loaded, SourceTree};
use portolan_check::ptree::{self, PNode};
use portolan_render::{Job, compare, jobs, text};
use portolan_syntax::Diagnostic;

fn profiles(l: &Loaded) -> Vec<(String, PNode)> {
    l.profile_files
        .iter()
        .filter_map(|f| ptree::parse(&l.map.get(*f).text).ok())
        .filter_map(|root| {
            root.get("name")
                .and_then(PNode::as_str)
                .map(str::to_string)
                .map(|n| (n, root))
        })
        .collect()
}

fn planned(l: &Loaded, diags: &mut Vec<Diagnostic>) -> Vec<Job> {
    jobs(&l.config.root, l.config_file, &l.model, &profiles(l), diags)
}

/// Spec problems and every rendered file that differs from its profile.
pub fn drift(tree: &dyn SourceTree, l: &Loaded) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for job in planned(l, &mut diags) {
        diags.extend(compare(
            &job,
            tree.read(&job.spec.file).as_deref(),
            l.config_file,
        ));
    }
    diags
}

/// `portolan render`: each file and the text it should have.
pub fn outputs(
    tree: &dyn SourceTree,
    l: &Loaded,
) -> Result<Vec<(String, String)>, Vec<Diagnostic>> {
    let mut diags = Vec::new();
    let jobs = planned(l, &mut diags);
    if !diags.is_empty() {
        return Err(diags);
    }
    let mut out = Vec::new();
    for job in jobs {
        match text(&job, tree.read(&job.spec.file).as_deref()) {
            Ok(t) => out.push((job.spec.file.clone(), t)),
            Err(e) => diags.push(Diagnostic::error(
                portolan_syntax::Code::BadRenderSpec,
                format!("`{}`: {e}", job.spec.file),
                portolan_syntax::Label::new(l.config_file, job.spec.at, "declared here"),
            )),
        }
    }
    if diags.is_empty() {
        Ok(out)
    } else {
        Err(diags)
    }
}
