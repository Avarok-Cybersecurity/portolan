//! Path globs for `scan.exclude`: `*` within one segment, `**` across any number of segments.

/// `path` matches `pattern`, or lies inside a directory that does.
pub fn excluded(patterns: &[String], path: &str) -> bool {
    let segs: Vec<&str> = path.split('/').collect();
    patterns.iter().any(|p| {
        let pat: Vec<&str> = p.split('/').collect();
        (1..=segs.len()).any(|n| matches(&pat, &segs[..n]))
    })
}

fn matches(pat: &[&str], segs: &[&str]) -> bool {
    match (pat.first(), segs.first()) {
        (None, None) => true,
        (Some(&"**"), _) => {
            matches(&pat[1..], segs) || (!segs.is_empty() && matches(pat, &segs[1..]))
        }
        (Some(p), Some(s)) => segment(p, s) && matches(&pat[1..], &segs[1..]),
        _ => false,
    }
}

fn segment(pat: &str, s: &str) -> bool {
    match pat.split_once('*') {
        None => pat == s,
        Some((head, tail)) => {
            s.len() >= head.len()
                && s.starts_with(head)
                && (0..=s.len() - head.len()).any(|i| {
                    s.is_char_boundary(head.len() + i) && segment(tail, &s[head.len() + i..])
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::excluded;

    fn ex(p: &[&str], path: &str) -> bool {
        excluded(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>(), path)
    }

    #[test]
    fn directories_files_and_wildcards() {
        assert!(ex(&["**/node_modules"], "ui/node_modules/react/index.js"));
        assert!(ex(&["**/node_modules"], "node_modules"));
        assert!(!ex(&["**/node_modules"], "ui/src/node_modules_list.ts"));
        assert!(ex(&["**/*.test.ts"], "ui/src/a/b.test.ts"));
        assert!(!ex(&["**/*.test.ts"], "ui/src/a/b.ts"));
        assert!(ex(&["target"], "target/debug/x.rs"));
        assert!(!ex(&["target"], "crates/target/x.rs"));
        assert!(ex(&["crates/*/tests"], "crates/kernel/tests/a.rs"));
        assert!(ex(&["**/fixtures/**"], "a/fixtures/b/c.ts"));
    }
}
