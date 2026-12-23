//! How far a run has got, read from its last save: its checks, dungeon
//! rewards, songs and time played, for its Play page, its row and the
//! sidebar.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use ounce_formats::Save;
use serde::Serialize;

use crate::history::Mark;
use zootr_edits::inventory::Cell;
use zootr_game::gamedata::GameData;
use zootr_ids::grid::Section;
use zootr_seed::generate::Spot;
use zootr_seed::tracker::{self, Tracker};

/// GameData's play time in seconds, a UInt known only by its hash.
pub const PLAY_TIME: u32 = 0xe573f564;

/// A run's progress.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Progress {
    /// Checks done, as the Checks page counts them: checked, got by hand
    /// or skipped.
    pub found: u32,
    /// The seed's checks, less those it left out as impossible and those
    /// the player's exclusion list holds to filler.
    pub total: u32,
    /// Stones and medallions held, of nine.
    pub rewards: u32,
    /// Songs held, of thirteen.
    pub songs: u32,
    /// Time played in seconds, when the save holds it.
    pub played: Option<u32>,
}

/// The progress `save` holds of a seed with `spots`, which the player
/// marked `marks`. The rewards and songs are read off `cells`, the
/// inventory grid's from the same save: none are counted without them.
pub fn progress(
    gd: &GameData,
    spots: &[Spot],
    marks: &BTreeMap<u64, Mark>,
    cells: &[Cell],
    save: &Save,
) -> Result<Progress> {
    let mut checks = Tracker::new(gd, spots)?;
    checks.load(tracker::in_save(save));
    Ok(counted(spots, checks.checked(), marks, cells, save))
}

/// [`progress`], where the tracker found `checked`.
fn counted(
    spots: &[Spot],
    checked: &BTreeSet<u64>,
    marks: &BTreeMap<u64, Mark>,
    cells: &[Cell],
    save: &Save,
) -> Progress {
    let shown = || spots.iter().filter(|s| !s.impossible && !s.excluded);
    let done = |s: &&Spot| {
        checked.contains(&s.hash) || matches!(marks.get(&s.hash), Some(Mark::Got | Mark::Skipped))
    };
    let held = |sections: &[Section]| {
        (cells.iter())
            .filter(|c| sections.contains(&c.section) && c.tier > 0 && !c.hidden)
            .count() as u32
    };
    Progress {
        found: shown().filter(done).count() as u32,
        total: shown().count() as u32,
        rewards: held(&[Section::Stones, Section::Medallions]),
        songs: held(&[Section::Songs]),
        played: save.get(PLAY_TIME).and_then(|e| save.scalar(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_edits::inventory::Glyph;

    fn spot(hash: u64, impossible: bool) -> Spot {
        Spot {
            hash,
            impossible,
            ..Default::default()
        }
    }

    fn cell(section: Section, tier: u8, hidden: bool) -> Cell {
        Cell {
            section,
            label: String::new(),
            icon: String::new(),
            glyph: Glyph::Song,
            tier,
            tiers: 1,
            count: None,
            row: None,
            hidden,
        }
    }

    #[test]
    fn progress_counts_checks_done_rewards_songs_and_the_saves_play_time() {
        let spots = [
            spot(1, false),
            spot(2, false),
            spot(3, false),
            spot(4, false),
            spot(5, true),
            Spot {
                excluded: true,
                ..spot(6, false)
            },
        ];
        // An excluded check still ticks, and counts toward neither side.
        let checked = BTreeSet::from([1, 5, 6]);
        let marks = BTreeMap::from([
            (2, Mark::Got),
            (3, Mark::Skipped),
            (
                4,
                Mark::Note {
                    text: "later".into(),
                },
            ),
        ]);
        let cells = [
            cell(Section::Stones, 1, false),
            cell(Section::Stones, 0, false),
            cell(Section::Medallions, 1, false),
            cell(Section::Songs, 1, false),
            cell(Section::Songs, 1, false),
            cell(Section::Songs, 1, true),
            cell(Section::Inventory, 1, false),
        ];
        let save = Save::parse(Save::fixture(&[(0, 2), (PLAY_TIME, 11_520)])).unwrap();
        assert_eq!(
            counted(&spots, &checked, &marks, &cells, &save),
            Progress {
                found: 3,
                total: 4,
                rewards: 2,
                songs: 2,
                played: Some(11_520),
            }
        );
    }

    #[test]
    fn a_save_without_play_time_says_so() {
        let save = Save::parse(Save::fixture(&[(0, 2)])).unwrap();
        let none = counted(&[], &BTreeSet::new(), &BTreeMap::new(), &[], &save);
        assert_eq!(none.played, None);
        assert_eq!((none.found, none.total), (0, 0));
    }
}
