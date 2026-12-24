//! Writing a save's files, and putting them back (draw the logic spec,
//! part 5).

use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};

use super::Files;
use crate::rules::data;
use crate::rules::set::write_checked;

/// Writes each file of `after` that isn't as `before` has it under
/// `dir`, only if the whole tree still loads. Returns their paths.
pub fn save(dir: &Path, before: &Files, after: &Files) -> Result<Vec<PathBuf>> {
    let changed: Vec<usize> = (0..after.len())
        .filter(|&i| before.get(i) != Some(&after[i]))
        .collect();
    write_checked(dir, after, &changed)
}

/// What puts a save's files back: every file as it was before, and after.
pub struct Undo {
    pub before: Files,
    pub after: Files,
}

impl Undo {
    /// Puts the files back under `dir`, refused once any of them changed
    /// again. Returns their paths.
    pub fn put_back(&self, dir: &Path) -> Result<Vec<PathBuf>> {
        ensure!(
            data::read(dir)? == self.after,
            "The logic files changed since, and undoing this would lose that"
        );
        save(dir, &self.after, &self.before)
    }
}
