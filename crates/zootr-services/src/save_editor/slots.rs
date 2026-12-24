//! The slot picker's rows: each slot holding a save, newest first, with a
//! short summary read from it.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Save;
use serde::Serialize;

use super::stamp;
use zootr_edits::inventory::{Cell, Glyph, Inventory, STATS};
use zootr_game::known::item;
use zootr_game::saved::{CHILDHOOD, MAX_HEARTS, RUPEES};
use zootr_game::savefile;
use zootr_ids::grid::Section;

/// One slot holding a save.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SlotRow {
    pub slot: u8,
    /// When the save was last written, in milliseconds.
    pub stamp: u64,
    /// The slot Continue loads: the one written last.
    pub continues: bool,
    pub child: Option<bool>,
    /// The three stones and six medallions, each held or not.
    pub stones: Vec<Cell>,
    pub medallions: Vec<Cell>,
    /// Hearts, songs, Gold Skulltulas and rupees, each the save holds.
    pub stats: Vec<Stat>,
    /// Why the save couldn't be read, leaving the summary out.
    pub error: Option<String>,
}

/// A number a row shows beside its icon.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Stat {
    pub label: String,
    pub icon: String,
    /// What it draws with game art off.
    pub glyph: Glyph,
    /// In `per`ths of what the row shows, as a status field counts.
    pub value: i32,
    pub per: i32,
}

/// Every slot under `dir`, newest first, summarised with the grid `inv`.
pub fn slots(inv: &Inventory, dir: &Path) -> Result<Vec<SlotRow>> {
    let mut rows: Vec<SlotRow> = (savefile::slots(dir)?.into_iter())
        .map(|slot| row(inv, dir, slot))
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.stamp));
    let saved: Vec<_> = rows.iter().map(|r| (r.slot, r.stamp / 1000)).collect();
    let continues = savefile::latest(&saved, |slot| savefile::played(dir, slot));
    for row in &mut rows {
        row.continues = continues == Some(row.slot);
    }
    Ok(rows)
}

/// Slot `slot`'s row, with why it couldn't be read in place of its summary.
fn row(inv: &Inventory, dir: &Path, slot: u8) -> SlotRow {
    let path = savefile::slot_file(dir, slot);
    let mut row = SlotRow {
        slot,
        stamp: stamp(&path).unwrap_or(0),
        continues: false,
        child: None,
        stones: Vec::new(),
        medallions: Vec::new(),
        stats: Vec::new(),
        error: None,
    };
    match savefile::load(&path) {
        Ok(save) => summarise(&mut row, inv, &save),
        Err(e) => row.error = Some(zootr_game::plain::shown(&e)),
    }
    row
}

/// Fills `row` with what `save` holds.
fn summarise(row: &mut SlotRow, inv: &Inventory, save: &Save) {
    row.child = savefile::read(save, CHILDHOOD);
    let cells = inv.read(save).cells();
    let of = |section| {
        cells
            .iter()
            .filter(|c| c.section == section)
            .cloned()
            .collect()
    };
    row.stones = of(Section::Stones);
    row.medallions = of(Section::Medallions);
    let songs = (cells.iter())
        .filter(|c| c.section == Section::Songs && c.tier > 0)
        .count();
    let tokens = (cells.iter())
        .find(|c| c.icon == item::TOKEN_GOLD.get())
        .and_then(|c| c.count);
    // In STATS' order.
    let values = [
        savefile::read(save, MAX_HEARTS),
        Some(songs as i32),
        tokens,
        savefile::read(save, RUPEES),
    ];
    row.stats = (STATS.iter().zip(values))
        .filter_map(|(&(label, icon, glyph, per), value)| {
            Some(Stat {
                label: label.into(),
                icon: icon.get().into(),
                glyph,
                value: value?,
                per,
            })
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_put_the_newest_first_and_mark_it_as_continue() {
        let dir = scratch::dir("zootr-slot-rows");
        // Each slot written a minute after the last, so the order doesn't
        // hang on the filesystem's clock.
        let start = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        let saves = [
            (
                0u8,
                Save::fixture(&[(0, 2), (MAX_HEARTS.id(), 12), (RUPEES.id(), 99)]),
            ),
            (
                2,
                Save::fixture(&[(0, 2), (MAX_HEARTS.id(), 28), (RUPEES.id(), 99)]),
            ),
            (5, b"nope".to_vec()),
        ];
        for (minute, (slot, bytes)) in saves.into_iter().enumerate() {
            let path = savefile::slot_file(&dir, slot);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            let at = start + std::time::Duration::from_secs(60 * minute as u64);
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(at).unwrap();
        }

        let rows = slots(&Inventory::default(), &dir).unwrap();
        let order: Vec<u8> = rows.iter().map(|r| r.slot).collect();
        assert_eq!(order, [5, 2, 0]);
        assert!(rows[0].continues && !rows[1].continues);
        assert!(rows[0].error.is_some());
        let stat = |label| {
            rows[1]
                .stats
                .iter()
                .find(|s| s.label == label)
                .map(|s| s.value)
        };
        assert_eq!(stat("Hearts"), Some(28));
        assert_eq!(stat("Rupees"), Some(99));
    }
}
