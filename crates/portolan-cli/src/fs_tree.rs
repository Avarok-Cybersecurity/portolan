//! The filesystem as a [`SourceTree`], rooted at the project directory.

use portolan_project::SourceTree;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct FsTree {
    pub root: PathBuf,
}

impl SourceTree for FsTree {
    fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.root.join(path)).ok()
    }

    fn list(&self, dir: &str) -> Vec<String> {
        let mut out = Vec::new();
        walk(&self.root, &self.root.join(dir), &mut out);
        out.sort();
        out
    }

    fn exists(&self, path: &str) -> bool {
        self.root.join(path).exists()
    }

    fn list_except(&self, dir: &str, skip: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut out = Vec::new();
        walk_except(&self.root, &self.root.join(dir), skip, &mut out);
        out.sort();
        out
    }
}

/// A walk that never enters a skipped directory (`node_modules` is never read, only named).
fn walk_except(root: &Path, dir: &Path, skip: &dyn Fn(&str) -> bool, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let Ok(rel) = p.strip_prefix(root) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if skip(&rel) {
            continue;
        }
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            walk_except(root, &p, skip, out);
        } else if e.file_type().is_ok_and(|t| t.is_file()) {
            out.push(rel);
        }
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// Today's UTC date as `YYYY-MM-DD` (the Clock port's only adapter).
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    #[test]
    fn civil_dates() {
        assert_eq!(super::civil(0), (1970, 1, 1));
        assert_eq!(super::civil(20_805), (2026, 12, 18));
        assert_eq!(super::civil(11_016), (2000, 2, 29));
    }
}
