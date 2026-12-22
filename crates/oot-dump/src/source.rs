//! Where the macros' answers come from: the dump, or the lock on a machine
//! with none.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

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
    Dump {
        dump: Box<Dump>,
        placed: OnceLock<Placements>,
    },
    Lock(Lock),
}

impl Source {
    /// The dump at `dump` under the workspace's `root`, else the lock. A
    /// dump that is there but can't be read is an error, never the lock.
    pub fn open(root: &Path, dump: &str) -> Result<Self> {
        let dump = root.join(dump);
        if dump.try_exists()? {
            let (dump, placed) = (Box::new(Dump::open(&dump)?), OnceLock::new());
            return Ok(Self::Dump { dump, placed });
        }
        let text = std::fs::read_to_string(root.join(LOCK)).context(LOCK)?;
        Ok(Self::Lock(Lock::parse(&text).context(LOCK)?))
    }

    /// Each quest: the game's every one, or the lock's.
    pub fn quests(&self) -> Result<Quests> {
        match self {
            Self::Dump { dump, .. } => dump.quests(),
            Self::Lock(lock) => Ok(lock.quests.clone()),
        }
    }

    /// The actor placed as `hash`, by its name's hash.
    pub fn actor(&self, hash: u64) -> Result<u64> {
        let (placed, miss) = match self {
            Self::Dump { dump, placed } => {
                if placed.get().is_none() {
                    let _ = placed.set(dump.placements()?);
                }
                (placed.get().context("set above")?, "the game")
            }
            Self::Lock(lock) => (
                &lock.placements,
                "oot-api.lock: run `zootr api lock` on a machine with the dump",
            ),
        };
        let actor = placed.get(&hash).copied();
        actor.with_context(|| format!("placement {hash} isn't in {miss}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixture, hash};

    /// A workspace whose lock holds one placement, and its dump if `with`.
    fn workspace(name: &str, with: Option<&[u8]>) -> scratch::Scratch {
        let root = scratch::dir(name);
        std::fs::create_dir_all(root.join("crates/oot-api/src")).unwrap();
        std::fs::create_dir_all(root.join("dump")).unwrap();
        std::fs::write(root.join(LOCK), "placement 7 00000000000000ff\n").unwrap();
        if let Some(bytes) = with {
            std::fs::write(root.join("dump/oot.nup"), bytes).unwrap();
        }
        root
    }

    fn error(source: &Source, hash: u64) -> String {
        source.actor(hash).unwrap_err().to_string()
    }

    #[test]
    fn the_root_is_the_nearest_folder_up_with_the_lock() {
        let ws = workspace("source-root", None);
        assert_eq!(root(&ws.join("crates/oot-api/src")).unwrap(), *ws);
        let err = root(Path::new("/")).unwrap_err().to_string();
        assert_eq!(err, "no crates/oot-api/oot-api.lock in / or above it");
    }

    #[test]
    fn without_a_dump_the_lock_answers_and_its_misses_name_the_fix() {
        let ws = workspace("source-lock", None);
        let source = Source::open(&ws, "dump/oot.nup").unwrap();
        assert_eq!(source.actor(7).unwrap(), 0xff);
        assert_eq!(
            error(&source, 335),
            "placement 335 isn't in oot-api.lock: run `zootr api lock` on a machine with the dump"
        );
    }

    #[test]
    fn with_a_dump_the_game_answers_and_the_lock_is_not_read() {
        let bytes = std::fs::read(&*fixture::dump("source-bytes")).unwrap();
        let ws = workspace("source-dump", Some(&bytes));
        std::fs::write(ws.join(LOCK), "<<<<<<< HEAD\n").unwrap();
        let source = Source::open(&ws, "dump/oot.nup").unwrap();
        assert_eq!(source.actor(335).unwrap(), hash("Enemy_FakeThief"));
        assert_eq!(source.quests().unwrap().len(), 2);
        assert_eq!(error(&source, 7), "placement 7 isn't in the game");
    }

    #[test]
    fn a_dump_that_cannot_be_read_is_an_error_not_the_lock() {
        let ws = workspace("source-bad", Some(b"not a package"));
        assert!(Source::open(&ws, "dump/oot.nup").is_err());
    }
}
