#![no_main]

use libfuzzer_sys::fuzz_target;
use portolan_syntax::{FileId, fmt, parse};

fuzz_target!(|data: &[u8]| {
    let Ok(src) = std::str::from_utf8(data) else {
        return;
    };
    let parsed = parse(src, FileId(0));
    if parsed.diagnostics.is_empty() {
        let once = fmt::format(src).expect("a file that parses cleanly formats");
        let twice = fmt::format(&once).expect("formatted output parses cleanly");
        assert_eq!(once, twice, "the formatter must be idempotent");
    }
});
