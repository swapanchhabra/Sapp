//! Finding module files (SPEC §5.11), shared by both engines.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// Folders searched after the importing file's own folder.
pub fn search_path() -> Vec<PathBuf> {
    std::env::var_os("SAPP_PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default()
}

/// Finds `a/b/c.sapp` for the dotted path `[a, b, c]`, trying the NFC and
/// NFD spellings of each part (macOS file systems store NFD).
pub fn find(importer_dir: &Path, path: &[String]) -> Option<PathBuf> {
    let mut dirs = vec![importer_dir.to_path_buf()];
    dirs.extend(search_path());
    for dir in dirs {
        for form in [Form::Nfc, Form::Nfd] {
            let mut p = dir.clone();
            let last = path.len().saturating_sub(1);
            for (i, part) in path.iter().enumerate() {
                let part = form.apply(part);
                if i == last {
                    p.push(format!("{part}.sapp"));
                } else {
                    p.push(part);
                }
            }
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

#[derive(Clone, Copy)]
enum Form {
    Nfc,
    Nfd,
}

impl Form {
    fn apply(self, s: &str) -> String {
        match self {
            Form::Nfc => s.nfc().collect(),
            Form::Nfd => s.nfd().collect(),
        }
    }
}

/// Loaded modules by canonical file path, and the ones still loading.
pub struct Cache<M> {
    /// Finished or partially loaded modules.
    pub loaded: HashMap<PathBuf, M>,
}

impl<M> Default for Cache<M> {
    fn default() -> Self {
        Cache {
            loaded: HashMap::new(),
        }
    }
}

impl<M: Clone> Cache<M> {
    /// The module for a canonical path, if loaded (or loading).
    pub fn get(&self, p: &Path) -> Option<M> {
        self.loaded.get(p).cloned()
    }
}

/// Canonical form of a path for the cache.
pub fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}
