//! Interpreting literal text: durations, numbers, and name-case conversion for profile values.

/// `250ms`, `30s`, `15m`, `24h`, `7d` in milliseconds.
pub fn duration_ms(text: &str) -> Option<u64> {
    let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = &text[digits.len()..];
    let n: u64 = digits.replace('_', "").parse().ok()?;
    let scale = match unit {
        "ms" => 1,
        "s" => 1_000,
        "m" => 60_000,
        "h" => 3_600_000,
        "d" => 86_400_000,
        _ => return None,
    };
    n.checked_mul(scale)
}

/// The shortest exact spelling of a duration: 30000 becomes `30s`.
pub fn format_ms(ms: u64) -> String {
    for (unit, scale) in [
        ("d", 86_400_000),
        ("h", 3_600_000),
        ("m", 60_000),
        ("s", 1_000),
    ] {
        if ms >= scale && ms.is_multiple_of(scale) {
            return format!("{}{unit}", ms / scale);
        }
    }
    format!("{ms}ms")
}

pub fn unsigned(text: &str) -> Option<u64> {
    text.replace('_', "").parse().ok()
}

pub fn float(text: &str) -> Option<f64> {
    text.replace('_', "").parse().ok()
}

/// How an enum variant is written in a profile: `PairingShard` becomes `pairing_shard`.
pub fn snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else if c == '-' {
            out.push('_');
        } else {
            out.push(c);
        }
    }
    out
}
