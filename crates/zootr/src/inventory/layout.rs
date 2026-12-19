//! How the tracker lays the grid out: its sections, where each sits and
//! how wide it draws.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::{GRID, KEPT, ROWS};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Section {
    Inventory,
    Trade,
    Masks,
    Equipment,
    Upgrades,
    Quest,
    Songs,
    Stones,
    Medallions,
    Souls,
    DoorKeys,
    Dungeons,
    /// The bosses a goal can ask beaten: the goal builder's alone, never
    /// in the tracker's layout ([`Section::ALL`]).
    Bosses,
}

impl Section {
    pub const ALL: [Section; 12] = [
        Section::Inventory,
        Section::Trade,
        Section::Masks,
        Section::Equipment,
        Section::Upgrades,
        Section::Quest,
        Section::Songs,
        Section::Stones,
        Section::Medallions,
        Section::Souls,
        Section::DoorKeys,
        Section::Dungeons,
    ];

    /// Icons per row until the user changes it.
    fn width(self) -> u8 {
        match self {
            Section::Equipment | Section::Stones => 3,
            Section::Masks | Section::Dungeons | Section::Bosses => 4,
            Section::Upgrades | Section::Quest | Section::Souls => 5,
            Section::Inventory | Section::Songs | Section::Medallions | Section::Trade => 6,
            Section::DoorKeys => 8,
        }
    }

    /// The widths it can take. A row of Dungeons is one dungeon, so it
    /// stays as wide as a row.
    fn widths(self) -> RangeInclusive<u8> {
        match self {
            Section::Dungeons => KEPT.len() as u8..=KEPT.len() as u8,
            _ => 1..=self.slots() as u8,
        }
    }

    fn slots(self) -> usize {
        match self {
            Section::Dungeons => ROWS * KEPT.len(),
            Section::Bosses => 8,
            _ => GRID.iter().filter(|s| s.section == self).count(),
        }
    }
}

/// How many columns the grid's sections can sit in: one each, so any
/// section can have a column of its own.
pub const COLUMNS: u8 = Section::ALL.len() as u8;

/// The most pixels between sections the grid takes.
pub const MAX_GAP: u8 = 24;

/// Where a section sits in the grid and how wide it draws.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Placement {
    pub section: Section,
    /// 1 to `COLUMNS`.
    pub column: u8,
    /// Icons per row.
    pub width: u8,
    pub shown: bool,
}

impl Placement {
    fn new(section: Section) -> Self {
        Self {
            section,
            column: 1,
            width: section.width(),
            shown: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum IconSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// How the grid looks, in the tab and the pop out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct TrackerOptions {
    pub size: IconSize,
    /// A CSS color.
    pub background: String,
    /// The CSS color, alpha included, laid over a missing item's icon.
    /// `None` follows the background, which matches a faded icon.
    pub missing: Option<String>,
    /// Each section draws its title above it.
    pub titles: bool,
    /// Pixels between sections and between columns, up to [`MAX_GAP`].
    pub gap: u8,
    /// Every section once. The order within a column is the draw order.
    pub sections: Vec<Placement>,
}

impl Default for TrackerOptions {
    fn default() -> Self {
        Self {
            size: IconSize::default(),
            background: "#18181b".into(),
            missing: None,
            titles: true,
            gap: 12,
            sections: Section::ALL.map(Placement::new).into(),
        }
    }
}

impl TrackerOptions {
    /// Every section exactly once and in range, so an older config or a
    /// section added later still draws. The columns shown are numbered
    /// from 1 with no gaps, so every move right shows a change.
    pub fn tidy(mut self) -> Self {
        let mut seen = vec![];
        self.sections.retain(|p| {
            let new = !seen.contains(&p.section);
            seen.push(p.section);
            new
        });
        let missing = Section::ALL.into_iter().filter(|s| !seen.contains(s));
        self.sections.extend(missing.map(Placement::new));
        self.gap = self.gap.min(MAX_GAP);
        let shown: BTreeSet<u8> = (self.sections.iter())
            .filter(|p| p.shown)
            .map(|p| p.column)
            .collect();
        // A hidden section takes the next column shown, or the last.
        let rank = |c: u8| {
            shown
                .iter()
                .position(|&s| s >= c)
                .unwrap_or(shown.len().max(1) - 1)
        };
        for p in &mut self.sections {
            p.column = (rank(p.column) as u8 + 1).clamp(1, COLUMNS);
            let widths = p.section.widths();
            p.width = p.width.clamp(*widths.start(), *widths.end());
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_keeps_order_and_fills_what_is_missing() {
        let songs = Placement {
            column: 9,
            width: 0,
            ..Placement::new(Section::Songs)
        };
        let options = TrackerOptions {
            sections: vec![songs, songs],
            ..TrackerOptions::default()
        }
        .tidy();
        assert_eq!(options.sections.len(), Section::ALL.len());
        assert_eq!(options.sections[0].section, Section::Songs);
        assert_eq!(
            (options.sections[0].column, options.sections[0].width),
            (2, 1)
        );
        assert_eq!(options.sections[1], Placement::new(Section::Inventory));
    }

    #[test]
    fn widths_never_pass_a_sections_slots() {
        let wide = Placement {
            width: 99,
            ..Placement::new(Section::Stones)
        };
        let options = TrackerOptions {
            sections: vec![wide],
            ..TrackerOptions::default()
        }
        .tidy();
        assert_eq!(options.sections[0].width, 3);
    }

    #[test]
    fn dungeons_stay_one_row_per_dungeon_wide() {
        let widths = [1, 9].map(|width| Placement {
            width,
            ..Placement::new(Section::Dungeons)
        });
        for p in widths {
            let options = TrackerOptions {
                sections: vec![p],
                ..TrackerOptions::default()
            }
            .tidy();
            assert_eq!(options.sections[0].width as usize, KEPT.len());
        }
    }

    #[test]
    fn columns_shown_close_their_gaps() {
        let at = |section, column, shown| Placement {
            column,
            shown,
            ..Placement::new(section)
        };
        let options = TrackerOptions {
            sections: vec![
                at(Section::Inventory, 1, true),
                at(Section::Songs, 4, true),
                at(Section::Quest, 3, false),
                at(Section::Trade, 9, false),
            ],
            ..TrackerOptions::default()
        }
        .tidy();
        let columns: Vec<_> = options.sections[..4].iter().map(|p| p.column).collect();
        assert_eq!(columns, [1, 2, 2, 2]);
    }

    #[test]
    fn the_gap_stops_at_its_most() {
        let wide = TrackerOptions {
            gap: 99,
            ..TrackerOptions::default()
        };
        assert_eq!(wide.tidy().gap, MAX_GAP);
    }

    #[test]
    fn an_older_config_follows_the_background() {
        let old: TrackerOptions = serde_json::from_str(r##"{"background":"#ff00ff"}"##).unwrap();
        assert_eq!(old.missing, None);
        assert!(old.titles);
        assert_eq!(old.gap, 12);
        assert_eq!(old.background, "#ff00ff");
    }

    #[test]
    fn default_widths_fit() {
        for s in Section::ALL {
            assert!(s.widths().contains(&s.width()), "{s:?}");
        }
    }
}
