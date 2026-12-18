//! Which number literals are well formed: `1_000`, `0.9999`, and whole durations `30s`.

const UNITS: [(&str, u64); 5] = [
    ("ms", 1),
    ("s", 1_000),
    ("m", 60_000),
    ("h", 3_600_000),
    ("d", 86_400_000),
];

/// Why `text` is not a number, if it is not one.
pub fn problem(text: &str) -> Option<&'static str> {
    let body = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = &text[body.len()..];
    let scale = match unit {
        "" => None,
        u => match UNITS.iter().find(|(name, _)| *name == u) {
            Some((_, scale)) => Some(*scale),
            None => return Some("has an unknown suffix"),
        },
    };
    if body.ends_with('_') || body.contains("__") || body.contains("_.") || body.contains("._") {
        return Some("has a misplaced `_` separator");
    }
    let plain = body.replace('_', "");
    if plain.contains('.') {
        return match (scale, plain.parse::<f64>()) {
            (Some(_), _) => Some("is a fractional duration; use a smaller unit"),
            (None, Ok(f)) if f.is_finite() => None,
            _ => Some("is out of range"),
        };
    }
    match (plain.parse::<u64>(), scale) {
        (Ok(n), Some(scale)) if n.checked_mul(scale).is_none() => Some("is out of range"),
        (Ok(_), _) => None,
        (Err(_), _) => Some("is out of range"),
    }
}

#[cfg(test)]
mod tests {
    use super::problem;

    #[test]
    fn well_formed_numbers() {
        for ok in [
            "0",
            "1_000",
            "0.9999",
            "30s",
            "250ms",
            "7d",
            "18446744073709551615",
        ] {
            assert_eq!(problem(ok), None, "{ok}");
        }
    }

    #[test]
    fn malformed_numbers() {
        for bad in [
            "1x",
            "1_0x",
            "10sec",
            "1.5s",
            "1__0",
            "1_",
            "18446744073709551616",
            "999999999999999999d",
        ] {
            assert!(problem(bad).is_some(), "{bad}");
        }
    }
}
