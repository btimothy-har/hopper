use crate::{Random, SystemRandom};
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

/// A temporary folder that only this person can read, and that is gone when this is.
pub struct PrivateFolder(PathBuf);

impl PrivateFolder {
    pub fn new() -> io::Result<Self> {
        Self::below(&std::env::temp_dir(), "hopper")
    }

    /// `name` is for a person who finds one that a killed program left.
    pub(crate) fn below(parent: &Path, name: &str) -> io::Result<Self> {
        let path = parent.join(format!("{name}-{:016x}", SystemRandom.bits()));
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Puts a file into it and answers with its path.
    pub fn write(&self, name: &str, text: &str) -> io::Result<String> {
        let path = self.0.join(name);
        fs::write(&path, text)?;
        Ok(path.display().to_string())
    }
}

impl Drop for PrivateFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
