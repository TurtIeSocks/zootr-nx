//! What derive returns: a scope's room files and what it couldn't place.

use super::Segment;
use crate::rules::rooms;

/// One dungeon's room files, by path under `logic/`, and what derive
/// couldn't place.
pub struct Derived {
    pub files: Vec<(String, String)>,
    pub faces: usize,
    /// Faces no named placement reaches.
    pub unplaced: usize,
    /// Rooms the game numbers that got no floor.
    pub floorless: Vec<u32>,
    /// Checks in no room, by hash.
    pub roomless: Vec<u64>,
    /// Exits in no room, by name in words.
    pub exitless: Vec<String>,
    /// Each jump and hover link, at its narrowest: where a playtest settles it.
    pub jumps: Vec<Jump>,
    /// What a confirmed entry and the level disagree on, short of an error.
    pub warnings: Vec<String>,
    /// The quest-gated placements derive paid a word for: checks, and
    /// obstacles a link may meet.
    pub quest_gates: usize,
    /// The bean rides derive linked, one per landing in another part.
    pub bean_links: usize,
}

/// A jump or hover link at its narrowest gap.
pub struct Jump {
    pub via: rooms::Via,
    pub from: u32,
    pub to: u32,
    pub width: f32,
    pub at: Segment,
}
