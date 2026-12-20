//! What derive returns: a scope's room files and what it couldn't place.

use super::Segment;
use crate::rules::rooms;

/// One scope's derived files, by path under the data root, and what
/// derive couldn't place.
#[derive(Default)]
pub struct Derived {
    /// Its place's folder under the data root, which derive's files are
    /// the derived files of.
    pub place: String,
    pub files: Vec<(String, String)>,
    /// Leaves whose derived files stay as they are: those a zones place
    /// leaves out (`zones-skip`).
    pub kept: Vec<String>,
    /// Whether its files were written, to drive logic, or are a report.
    pub written: bool,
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
    /// Each bean ride derive linked, from its soil's part to the part
    /// Link gets off in, by their keys: derive's own, before a confirmed
    /// link stands in for it.
    pub bean_rides: Vec<(String, String)>,
}

/// A jump or hover link at its narrowest gap.
pub struct Jump {
    pub via: rooms::Via,
    pub from: u32,
    pub to: u32,
    pub width: f32,
    pub at: Segment,
}
