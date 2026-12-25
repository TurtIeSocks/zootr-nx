//! The game's quests and our names for its placements, for `oot-api`'s build
//! script ([`api`]), and the names of its items, maps, flags and so on for
//! `zootr-game`'s ([`known`]).
//!
//! The quests come from the player's dump ([`Dump`]), or from the committed
//! lock ([`Lock`]) on a machine with none: [`Source`] picks. The lock holds
//! only what our source uses ([`uses`]), and names in words only what our
//! source already names. The game's names have a lock of their own the same
//! way. The names of checks and placements ([`names`]) are ours, and need
//! neither. What each check holds is a table we commit ([`ChecksLock`]).
//! `zootr api lock` writes all three.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub mod api;
mod code;
mod dump;
#[cfg(test)]
mod fixture;
mod held;
pub mod known;
mod lock;
pub mod names;
mod script;
mod source;
mod typed;
pub mod uses;

pub use code::in_word;
pub use dump::{Dump, TITLE, UPDATE};
pub use held::{CHECKS_LOCK, ChecksLock, Held};
pub use lock::Lock;
pub use source::{Given, LOCK, OOT_DUMP, OOT_LOCK, Source, dump_at, lock_at, nup_at, root};
pub use typed::typed;

/// What GameData calls a quest's saved step: this, then the quest.
pub const SAVED: &str = "Step_";

/// Each quest, by the name our code gives it (`ident`).
pub type Quests = BTreeMap<String, Quest>;

/// The hash of each placement.
pub type Placements = BTreeSet<u64>;

/// A quest and its steps, in the game's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quest {
    /// The game's name for it, as [`hash`] makes it.
    pub name: u64,
    pub steps: Vec<Step>,
}

/// One step of a quest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// What the save holds at this step.
    pub saved: u32,
    /// The game's name for it. The lock has none for a step we don't use.
    pub name: Option<String>,
}

/// FNV-1a over the name's bytes: how our source writes a game name.
pub const fn hash(name: &str) -> u64 {
    ounce_formats::fnv1a64(name.as_bytes())
}

/// What our code calls the quest `name`: the game's name with no
/// underscores, which the name guard would take for the game's own.
pub(crate) fn ident(name: &str) -> String {
    name.replace('_', "")
}

/// Write each `(path, text)` of `files` under `root`, making its folders.
#[cfg(test)]
pub(crate) fn write_all(root: &Path, files: &[(&str, &str)]) {
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// Every file under the folder `dir` of the workspace at `root`, by its path
/// from there, sorted. A folder `enter` turns down is left out, and a `dir`
/// that isn't there has none. A link is never followed.
pub fn files(
    root: &Path,
    dir: &str,
    enter: impl Fn(&str) -> bool,
) -> Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    let top = root.join(dir);
    let mut folders = Vec::new();
    if top.is_dir() {
        folders.push((dir.to_owned(), top));
    }
    while let Some((dir, at)) = folders.pop() {
        for entry in std::fs::read_dir(at).with_context(|| format!("reading {dir}"))? {
            let entry = entry?;
            let rel = format!("{dir}/{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type()?;
            if kind.is_dir() && enter(&rel) {
                folders.push((rel, entry.path()));
            } else if kind.is_file() {
                found.push((rel, entry.path()));
            }
        }
    }
    found.sort();
    Ok(found)
}
