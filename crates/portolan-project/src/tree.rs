//! The only way the pipelines see files. The CLI implements it over the filesystem; the
//! self-test and the browser build implement it over memory.

use std::collections::BTreeMap;

/// Paths are relative to the project root and use `/`.
pub trait SourceTree {
    fn read(&self, path: &str) -> Option<String>;
    /// Every file under `dir`, recursively, sorted.
    fn list(&self, dir: &str) -> Vec<String>;
    /// A file or a directory exists at `path`.
    fn exists(&self, path: &str) -> bool;
}

/// An in-memory tree.
#[derive(Debug, Clone, Default)]
pub struct MemTree {
    pub files: BTreeMap<String, String>,
}

impl MemTree {
    pub fn with(mut self, path: &str, text: &str) -> Self {
        self.files.insert(path.to_string(), text.to_string());
        self
    }
}

impl SourceTree for MemTree {
    fn read(&self, path: &str) -> Option<String> {
        self.files.get(path).cloned()
    }

    fn list(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{}/", dir.trim_end_matches('/'));
        self.files
            .keys()
            .filter(|p| p.starts_with(&prefix) || *p == dir)
            .cloned()
            .collect()
    }

    fn exists(&self, path: &str) -> bool {
        let prefix = format!("{}/", path.trim_end_matches('/'));
        self.files
            .keys()
            .any(|p| p == path || p.starts_with(&prefix))
    }
}
