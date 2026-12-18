//! One failing edit per diagnostic code. The clean example is every code's passing case.

mod declarations;
mod profiles_and_sources;

use crate::corpus::Edit;
use portolan_syntax::Code;

const T: &str = "portolan.toml";
const C: &str = "ports/common.ports";
const S: &str = "ports/storage.ports";
const PAY: &str = "ports/payments.ports";
const R: &str = "ports/relay.ports";
const PR: &str = "profiles/production.toml";
const EDGE: &str = "suites/edge/cases.json";
const LEAK: &str = "src/leak.rs";

pub type Case = (Code, &'static [Edit]);

/// Every case, in code order.
pub fn all() -> impl Iterator<Item = &'static Case> {
    declarations::CASES
        .iter()
        .chain(profiles_and_sources::CASES)
}
