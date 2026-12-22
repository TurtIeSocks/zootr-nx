//! Where the macro's answers come from: the dump, or the lock on a machine
//! with none.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::{Dump, Lock, Placements, Quests};

/// The committed lock, from the workspace's root.
pub const LOCK: &str = "crates/oot-api/oot-api.lock";

/// The workspace `from` is in: the nearest folder up that has the lock.
pub fn root(from: &Path) -> Result<PathBuf> {
    (from.ancestors())
        .find(|dir| dir.join(LOCK).is_file())
        .map(Path::to_owned)
        .with_context(|| format!("no {LOCK} in {} or above it", from.display()))
}

/// The dump, or the lock standing in for it.
pub enum Source {
    Dump(Box<Dump>),
    Lock(Lock),
}

impl Source {
    /// The dump at `dump` under the workspace's `root`, else the lock. A
    /// dump that is there but can't be read is an error, never the lock.
    pub fn open(root: &Path, dump: &str) -> Result<Self> {
        let dump = root.join(dump);
        if dump.try_exists()? {
            return Ok(Self::Dump(Box::new(Dump::open(&dump)?)));
        }
        let text = std::fs::read_to_string(root.join(LOCK)).context(LOCK)?;
        Ok(Self::Lock(Lock::parse(&text).context(LOCK)?))
    }

    /// Each quest: the game's every one, or the lock's.
    pub fn quests(&self) -> Result<Quests> {
        match self {
            Self::Dump(dump) => dump.quests(),
            Self::Lock(lock) => Ok(lock.quests.clone()),
        }
    }

    /// Every placement in the game. `None` from the lock, which can't say.
    pub fn placements(&self) -> Result<Option<Placements>> {
        match self {
            Self::Dump(dump) => dump.placements().map(Some),
            Self::Lock(_) => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture;

    /// A workspace whose lock holds one quest, and its dump if `with`.
    fn workspace(name: &str, with: Option<&[u8]>) -> scratch::Scratch {
        let root = scratch::dir(name);
        std::fs::create_dir_all(root.join("crates/oot-api/src")).unwrap();
        std::fs::create_dir_all(root.join("dump")).unwrap();
        std::fs::write(root.join(LOCK), "quest SageOfFake ab 7\n").unwrap();
        if let Some(bytes) = with {
            std::fs::write(root.join("dump/oot.nup"), bytes).unwrap();
        }
        root
    }

    #[test]
    fn the_root_is_the_nearest_folder_up_with_the_lock() {
        let ws = workspace("source-root", None);
        assert_eq!(root(&ws.join("crates/oot-api/src")).unwrap(), *ws);
        let err = root(Path::new("/")).unwrap_err().to_string();
        assert_eq!(err, "no crates/oot-api/oot-api.lock in / or above it");
    }

    #[test]
    fn without_a_dump_the_lock_answers_and_knows_no_placement() {
        let ws = workspace("source-lock", None);
        let source = Source::open(&ws, "dump/oot.nup").unwrap();
        assert_eq!(source.quests().unwrap()["SageOfFake"].steps.len(), 1);
        assert_eq!(source.placements().unwrap(), None);
    }

    #[test]
    fn with_a_dump_the_game_answers_and_the_lock_is_not_read() {
        let bytes = std::fs::read(&*fixture::dump("source-bytes")).unwrap();
        let ws = workspace("source-dump", Some(&bytes));
        std::fs::write(ws.join(LOCK), "<<<<<<< HEAD\n").unwrap();
        let source = Source::open(&ws, "dump/oot.nup").unwrap();
        assert_eq!(source.quests().unwrap().len(), 2);
        assert_eq!(source.placements().unwrap().unwrap().len(), 3);
    }

    #[test]
    fn a_dump_that_cannot_be_read_is_an_error_not_the_lock() {
        let ws = workspace("source-bad", Some(b"not a package"));
        assert!(Source::open(&ws, "dump/oot.nup").is_err());
    }
}
