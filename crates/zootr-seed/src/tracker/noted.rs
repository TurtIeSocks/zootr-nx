//! What the player keeps on a seed's checks, as the tracker's rows show it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// A check the player set aside, got by hand, or a note on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind")]
pub enum Mark {
    Skipped,
    Note {
        text: String,
    },
    /// Got by hand: checked, for logic too, though no flag in the game
    /// shows it.
    Got,
}

/// What a seed's history entry has for its rows.
#[derive(Clone, Copy)]
pub struct Noted<'a> {
    /// The marks, by spot.
    pub marks: &'a BTreeMap<u64, Mark>,
    /// The guesses at shuffled doors: door id to dungeon id.
    pub picks: &'a BTreeMap<String, String>,
    /// When each spot was first seen checked, in Unix seconds.
    pub ticks: &'a BTreeMap<u64, u32>,
    /// The gossip stones read by a click, by name.
    pub read: &'a BTreeSet<String>,
}

impl Noted<'_> {
    /// A seed nothing is noted on.
    pub const NONE: Noted<'static> = Noted {
        marks: &BTreeMap::new(),
        picks: &BTreeMap::new(),
        ticks: &BTreeMap::new(),
        read: &BTreeSet::new(),
    };
}
