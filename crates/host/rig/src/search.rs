//! Looks for words in files.

use std::path::{Path, PathBuf};

/// The files below this folder that hold any of these. Names them, and never says what is in them.
pub fn files_with(folder: &Path, words: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let entry = entry.expect("one");
        let kind = entry.file_type().expect("its type");
        if kind.is_dir() {
            found.extend(files_with(&entry.path(), words));
        } else if kind.is_file() {
            // One that went meanwhile holds nothing.
            let bytes = std::fs::read(entry.path()).unwrap_or_default();
            let holds = |word: &&str| {
                bytes
                    .windows(word.len())
                    .any(|part| part == word.as_bytes())
            };
            if words.iter().any(holds) {
                found.push(entry.path());
            }
        }
    }
    found
}
