//! Where a build's answers come from: the dump, or the lock on a machine with
//! none.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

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

/// The environment variable that says where the dump is, in a project of your
/// own or a build that's to do without one ([`dump_at`]).
pub const OOT_DUMP: &str = "OOT_DUMP";

/// A dump's file, as a folder of one has it.
const NUP: &str = "oot.nup";

/// The package `path` means: the `oot.nup` in a folder that has one, or `path`
/// itself.
pub fn nup_at(path: &Path) -> PathBuf {
    let inside = path.join(NUP);
    if inside.is_file() {
        return inside;
    }
    path.to_owned()
}

/// The dump a build reads, by what [`OOT_DUMP`] says. Unset, it's the
/// `dump/oot.nup` of the workspace at `root`, if there is one. Empty, it's
/// none. Else it's the package at that path ([`nup_at`]), and one that isn't
/// there is an error, never none.
pub fn dump_at(root: &Path, says: Option<&OsStr>) -> Result<Option<PathBuf>> {
    let Some(says) = says else {
        let ours = root.join("dump").join(NUP);
        return Ok(ours.try_exists()?.then_some(ours));
    };
    if says.is_empty() {
        return Ok(None);
    }
    let nup = nup_at(Path::new(says));
    let shown = nup.display();
    ensure!(
        nup.is_absolute(),
        "{OOT_DUMP} is {shown}, which each crate would look for in its own folder: write the \
         whole path, or `relative = true` beside it in .cargo/config.toml"
    );
    ensure!(
        nup.is_file(),
        "{OOT_DUMP} is {shown}: there's no such file, nor a folder with an {NUP} in it"
    );
    Ok(Some(nup))
}

/// The dump, or the lock standing in for it.
pub enum Source {
    Dump(Box<Dump>),
    Lock(Lock),
}

impl Source {
    /// The dump at `dump`, or without one the lock of the workspace at
    /// `root`. A dump that can't be read is an error, never the lock.
    pub fn open(root: &Path, dump: Option<&Path>) -> Result<Self> {
        if let Some(dump) = dump {
            return Ok(Self::Dump(Box::new(Dump::open(dump)?)));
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
    use crate::{fixture, write_all};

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
        let source = Source::open(&ws, None).unwrap();
        assert_eq!(source.quests().unwrap()["SageOfFake"].steps.len(), 1);
        assert_eq!(source.placements().unwrap(), None);
    }

    #[test]
    fn with_a_dump_the_game_answers_and_the_lock_is_not_read() {
        let ws = workspace("source-dump", None);
        std::fs::write(ws.join(LOCK), "<<<<<<< HEAD\n").unwrap();
        let source = Source::open(&ws, Some(&fixture::dump("source-bytes"))).unwrap();
        assert_eq!(source.quests().unwrap().len(), 2);
        assert_eq!(source.placements().unwrap().unwrap().len(), 3);
    }

    #[test]
    fn a_dump_that_cannot_be_read_is_an_error_not_the_lock() {
        let ws = workspace("source-bad", Some(b"not a package"));
        let dump = dump_at(&ws, None).unwrap();
        assert!(Source::open(&ws, dump.as_deref()).is_err());
    }

    #[test]
    fn unset_the_dump_is_the_workspaces_if_it_has_one() {
        let ws = workspace("dump-unset", None);
        assert_eq!(dump_at(&ws, None).unwrap(), None);
        let ws = workspace("dump-ours", Some(b"a dump"));
        assert_eq!(dump_at(&ws, None).unwrap(), Some(ws.join("dump/oot.nup")));
    }

    #[test]
    fn empty_is_no_dump_where_the_workspace_has_one() {
        let ws = workspace("dump-empty", Some(b"a dump"));
        assert_eq!(dump_at(&ws, Some("".as_ref())).unwrap(), None);
    }

    #[test]
    fn a_path_is_a_package_or_a_folder_that_holds_one() {
        let (ws, theirs) = (workspace("dump-path", None), scratch::dir("dump-theirs"));
        write_all(&theirs, &[("oot.nup", "a dump"), ("other.nup", "another")]);
        let at = |path: &Path| dump_at(&ws, Some(path.as_ref()));
        for (path, dump) in [("", "oot.nup"), ("other.nup", "other.nup")] {
            assert_eq!(at(&theirs.join(path)).unwrap(), Some(theirs.join(dump)));
        }
        let err = at(&theirs.join("none.nup")).unwrap_err().to_string();
        assert!(err.contains("none.nup: there's no such file"), "{err}");
        assert!(at(&ws).is_err(), "a folder with no oot.nup in it");
    }

    #[test]
    fn a_path_from_nowhere_in_particular_is_refused() {
        let ws = workspace("dump-relative", Some(b"a dump"));
        let err = dump_at(&ws, Some("dump/oot.nup".as_ref())).unwrap_err();
        assert!(err.to_string().contains("relative = true"), "{err}");
    }
}
