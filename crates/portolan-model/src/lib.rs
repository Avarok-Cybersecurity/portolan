//! Resolves parsed `.ports` files into the [`Model`]: names, types, privacy classes, operation
//! requirements, telemetry declarations, adapters, profile sections and rules. Pure.

mod adapters;
mod ctx;
mod decls;
mod facts;
mod ir;
mod ir_port;
pub mod lit;
mod observe;
mod port_parts;
mod ports;
mod reqs;
pub mod rules;
mod types;

pub use ir::*;

use portolan_syntax::ast::{File, Item};
use portolan_syntax::{Code, Diagnostic, FileId, SourceMap};

/// Inputs that change what is acceptable. Explicit: the tool has no built-in budgets.
#[derive(Debug, Clone)]
pub struct ModelOptions {
    /// The most label combinations one metric may have.
    pub max_series_per_metric: u64,
}

pub fn build(
    map: &SourceMap,
    files: &[(FileId, File)],
    opts: &ModelOptions,
) -> (Model, Vec<Diagnostic>) {
    let mut ctx = ctx::Ctx::new(files);
    let mut model = Model {
        types: decls::lower_types(&mut ctx),
        ..Model::default()
    };
    for (fid, file) in files {
        let Some(package) = ctx.file_packages.get(fid).cloned() else {
            continue;
        };
        for item in &file.items {
            let Item::Port(p) = item else { continue };
            let port = ports::lower_port(&mut ctx, *fid, &package, p, opts);
            if let Some(prev) = model.ports.get(&port.name) {
                ctx.duplicate(&format!("port {}", port.name), port.loc, prev.loc);
                continue;
            }
            model.ports.insert(port.name.clone(), port);
        }
    }
    let mut sections_seen = None;
    for (fid, file) in files {
        for item in &file.items {
            match item {
                Item::Adapter(a) => {
                    let Some(ad) =
                        adapters::lower_adapter(&mut ctx, *fid, a, &model.ports, &model.types)
                    else {
                        continue;
                    };
                    if let Some(prev) = model.adapters.get(&ad.name) {
                        ctx.duplicate(&format!("adapter {}", ad.name), ad.loc, prev.loc);
                        continue;
                    }
                    model.adapters.insert(ad.name.clone(), ad);
                }
                Item::Sections(s) => {
                    let loc = ir::Loc {
                        file: *fid,
                        span: s.span,
                    };
                    if let Some(prev) = sections_seen {
                        ctx.duplicate("profile sections", loc, prev);
                        continue;
                    }
                    sections_seen = Some(loc);
                    model.sections =
                        decls::lower_fields(&mut ctx, *fid, &s.fields, "profile sections");
                }
                _ => {}
            }
        }
    }
    for (fid, file) in files {
        for item in &file.items {
            if let Item::Rules(r) = item {
                let lowered = rules::lower_rules(&mut ctx, map, *fid, r, &model.sections);
                model.rules.extend(lowered);
            }
        }
    }
    (model, dedup(ctx.diags))
}

/// A type used in several places may be reported once per use; keep one of each.
fn dedup(mut diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut seen = std::collections::HashSet::new();
    diags.retain(|d| seen.insert((d.code, d.primary.file, d.primary.span, d.message.clone())));
    diags.sort_by_key(|d| (d.primary.file, d.primary.span.start, d.code));
    diags
}

/// Convenience for single-code assertions in tests and the self-test.
pub fn codes(diags: &[Diagnostic]) -> Vec<Code> {
    diags.iter().map(|d| d.code).collect()
}
