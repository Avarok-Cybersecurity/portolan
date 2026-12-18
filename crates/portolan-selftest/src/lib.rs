//! `portolan --self-test`: the example project must check clean, and for every diagnostic code
//! one edit of it must make that code fire. A build whose checks were weakened fails here.

pub mod cases;
pub mod corpus;

use portolan_check::CheckInputs;
use portolan_project::check;
use portolan_syntax::Code;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The clean example produced diagnostics.
    BaseNotClean(Vec<Code>),
    /// No case exercises this code.
    Uncovered(Code),
    /// An edit no longer applies to the example: the corpus is stale.
    EditDidNotApply(Code),
    /// The edit applied, and the code did not fire.
    NotDetected(Code, Vec<Code>),
}

fn codes(tree: &portolan_project::MemTree) -> Vec<Code> {
    let inputs = CheckInputs {
        today: corpus::TODAY.to_string(),
        ready: BTreeSet::new(),
    };
    check(tree, &inputs).diags.iter().map(|d| d.code).collect()
}

/// Every failure; empty means every code is detected.
pub fn run() -> Vec<Failure> {
    let mut out = Vec::new();
    let base = codes(&corpus::shop());
    if !base.is_empty() {
        out.push(Failure::BaseNotClean(base));
    }
    for code in Code::ALL {
        if !cases::all().any(|(c, _)| c == code) {
            out.push(Failure::Uncovered(*code));
        }
    }
    for (code, edits) in cases::all() {
        let mut tree = corpus::shop();
        if !edits.iter().all(|e| corpus::apply(&mut tree, *e)) {
            out.push(Failure::EditDidNotApply(*code));
            continue;
        }
        let fired = codes(&tree);
        if !fired.contains(code) {
            out.push(Failure::NotDetected(*code, fired));
        }
    }
    out
}
