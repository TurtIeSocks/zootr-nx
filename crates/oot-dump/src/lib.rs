//! The game's quests and our names for its placements, for `oot-api`'s macro
//! and for `zootr api lock`.
//!
//! The quests come from the player's dump ([`Dump`]), or from the committed
//! lock ([`Lock`]) on a machine with none: [`Source`] picks. The lock holds
//! only what our source uses ([`uses`]), and names in words only what our
//! source already names. The names of checks and placements ([`names`]) are
//! ours, and need neither.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

mod code;
mod dump;
#[cfg(test)]
mod fixture;
mod lock;
pub mod names;
mod source;
mod typed;
pub mod uses;

pub use dump::{Dump, TITLE, UPDATE};
pub use lock::Lock;
pub use source::{LOCK, Source, root};
pub use typed::typed;

/// What GameData calls a quest's saved step: this, then the quest.
pub const SAVED: &str = "Step_";

/// Each quest, by the name our code gives it ([`ident`]).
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
    let bytes = name.as_bytes();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    h
}

/// What our code calls the quest `name`: the game's name with no
/// underscores, which the name guard would take for the game's own.
pub fn ident(name: &str) -> String {
    name.replace('_', "")
}

/// Every file under the folder `dir` of the workspace at `root`, by its path
/// from there, sorted. A folder `enter` turns down is left out, and a `dir`
/// that isn't there has none.
fn files(root: &Path, dir: &str, enter: impl Fn(&str) -> bool) -> Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_owned()];
    while let Some(dir) = folders.pop() {
        let at = root.join(&dir);
        if !at.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(at).with_context(|| format!("reading {dir}"))? {
            let entry = entry?;
            let rel = format!("{dir}/{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type()?;
            if kind.is_dir() && enter(&rel) {
                folders.push(rel);
            } else if kind.is_file() {
                found.push((rel, entry.path()));
            }
        }
    }
    found.sort();
    Ok(found)
}
