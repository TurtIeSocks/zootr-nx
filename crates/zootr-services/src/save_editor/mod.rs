//! The save editor: a slot's save as the pending edits would leave it, the
//! views the app shows of it, and writing it. Nothing is kept between
//! calls. Each one reads the slot again and applies the edits it's given,
//! so the views always show the file as it is now.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context, Result, ensure};
use ounce_formats::Save;
use serde::{Deserialize, Serialize};

use zootr_edits::inventory::{Cell, Intent, Inventory, Placement, TrackerOptions};
use zootr_edits::{presets, start_edits};
use zootr_game::gamedata::GameData;
use zootr_game::savefile::{self, Change, Edit};
use zootr_ids::pouch::{Pouch, Texts};

use crate::history::History;
use crate::playthroughs::Runs;

mod flags;
pub mod goals;
pub mod new_game;
mod slots;
mod status;

pub use flags::{FlagGroup, FlagQuery, FlagRow, FlagsView, flags};
pub use slots::{SlotRow, Stat, slots};
pub use status::{StatusChoice, StatusField, StatusGroup, status};

/// What's waiting to be saved: the presets turned on, then single edits
/// on top of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Pending {
    pub presets: Vec<String>,
    pub edits: Vec<Edit>,
}

/// A slot's save as read, and as the pending edits leave it.
pub struct Opened {
    pub path: PathBuf,
    /// When the file was last written. A save written since a view was
    /// read is stale.
    pub stamp: u64,
    pub original: Save,
    pub edited: Save,
}

impl Opened {
    /// Every element the pending edits change.
    pub fn changes(&self, gd: &GameData) -> Vec<Change> {
        savefile::diff(gd, &self.original, &self.edited, |_| true)
    }

    /// The hash of every value the pending edits change.
    pub fn staged(&self, gd: &GameData) -> HashSet<u32> {
        self.changes(gd).into_iter().map(|c| c.hash).collect()
    }
}

/// The Items tab: the grid and the Status panel, as the pending edits
/// leave the save.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ItemsView {
    /// The tracker's default layout.
    pub sections: Vec<Placement>,
    pub cells: Vec<Cell>,
    /// How many each counted cell can hold, in `cells`' order.
    pub caps: Vec<Option<i32>>,
    /// Whether a pending edit changes each cell.
    pub staged: Vec<bool>,
    pub status: Vec<StatusField>,
    /// Which of the starting inventory's givers gives each cell, by index,
    /// in `cells`' order: a setting's item a click leaves alone. Empty on
    /// the Save page.
    pub locked: Vec<Option<u32>>,
    /// Why each cell the settings keep out is locked, for the `locked`
    /// indexes past the givers. Empty on the Save page.
    pub bars: Vec<String>,
}

/// The Items tab for `opened`, read with the grid `inv`.
pub fn items(gd: &GameData, inv: &Inventory, pouch: &Pouch, opened: &Opened) -> ItemsView {
    let inv = inv.read(&opened.edited);
    let staged = opened.staged(gd);
    ItemsView {
        staged: (inv.cell_hashes(pouch).iter())
            .map(|hs| hs.iter().any(|h| staged.contains(h)))
            .collect(),
        status: status(gd, pouch, &opened.edited),
        ..grid(&inv, pouch, &opened.edited)
    }
}

/// The grid alone, as `inv` was last loaded, with `texts` naming each
/// group's bag: nothing staged and no Status panel. The dev panel's Items
/// tab draws it on the running game.
pub fn grid(inv: &Inventory, pouch: &Pouch, texts: &impl Texts) -> ItemsView {
    let cells = inv.cells();
    ItemsView {
        sections: TrackerOptions::default().sections,
        caps: inv.caps(pouch, texts),
        staged: vec![false; cells.len()],
        cells,
        status: Vec::new(),
        locked: Vec::new(),
        bars: Vec::new(),
    }
}

/// What's pending, cut to the edits that change the save, and how many
/// things they change.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Staged {
    /// `pending`'s edits that leave a value other than the presets do. A
    /// cell clicked back to where it was drops out.
    pub edits: Vec<Edit>,
    /// A grid cell counts once however many values its click wrote, and
    /// any other value once.
    pub count: u32,
}

/// `pending` as it should be kept for slot `slot` under `dir`.
pub fn stage(
    gd: &GameData,
    inv: &Inventory,
    pouch: &Pouch,
    dir: &Path,
    slot: u8,
    pending: &Pending,
) -> Result<Staged> {
    let presets = Pending {
        presets: pending.presets.clone(),
        edits: Vec::new(),
    };
    let before = open(gd, dir, slot, &presets)?.edited;
    let after = open(gd, dir, slot, pending)?.edited;
    let changed: HashSet<u32> = (savefile::diff(gd, &before, &after, |_| true).into_iter())
        .map(|c| c.hash)
        .collect();
    let cells = inv.cell_hashes(pouch);
    // Each change's owner: the first cell that holds it, else the value.
    let owners: HashSet<Result<usize, u32>> = (changed.iter())
        .map(|h| cells.iter().position(|c| c.contains(h)).ok_or(*h))
        .collect();
    Ok(Staged {
        edits: (pending.edits.iter())
            .filter(|e| changed.contains(&e.hash))
            .cloned()
            .collect(),
        count: owners.len() as u32,
    })
}

/// The edits a click on cell `at` makes, on top of what's pending.
pub fn click(
    inv: &Inventory,
    pouch: &Pouch,
    opened: &Opened,
    at: usize,
    intent: Intent,
) -> Result<Vec<Edit>> {
    inv.read(&opened.edited)
        .edits(pouch, &opened.edited, at, intent)
}

/// Slot `slot` under `dir`, with `pending` applied in memory.
pub fn open(gd: &GameData, dir: &Path, slot: u8, pending: &Pending) -> Result<Opened> {
    let path = savefile::slot_file(dir, slot);
    let stamp = stamp(&path)?;
    let original = savefile::load(&path)?;
    let mut edited = Save::parse(original.bytes().to_vec())?;
    let from_presets: Vec<Edit> = presets::for_save(&pending.presets, &[])?
        .iter()
        .map(|e| Edit::parse(e))
        .collect::<Result<_>>()?;
    savefile::apply(gd, &mut edited, &from_presets)?;
    savefile::apply(gd, &mut edited, &pending.edits)?;
    Ok(Opened {
        path,
        stamp,
        original,
        edited,
    })
}

/// When the file at `path` was last written, in milliseconds.
pub fn stamp(path: &Path) -> Result<u64> {
    let time = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .with_context(|| format!("reading {}", path.display()))?;
    Ok(time.duration_since(UNIX_EPOCH)?.as_millis() as u64)
}

/// The slot under `dir` that Continue loads, the one written last, read,
/// with its [`stamp`]. None when the folder holds no save, or isn't there.
pub fn last(dir: &Path) -> Result<Option<(u64, Save)>> {
    if !dir.is_dir() {
        return Ok(None);
    }
    let Some(path) = savefile::newest(dir)? else {
        return Ok(None);
    };
    Ok(Some((stamp(&path)?, savefile::load(&path)?)))
}

/// Write `pending` to slot `slot`, keeping a backup of the old file.
/// Refuses when the file changed since `stamp`, the stamp of the view the
/// edits were made on. Returns each change as `name: old -> new` and the
/// backup.
pub fn write(
    gd: &GameData,
    dir: &Path,
    slot: u8,
    pending: &Pending,
    stamp: u64,
) -> Result<(Vec<String>, PathBuf)> {
    let opened = open(gd, dir, slot, pending)?;
    ensure!(
        opened.stamp == stamp,
        "The game wrote this slot since it was read. Reload it to see what changed"
    );
    let log = (opened.changes(gd).iter())
        .map(|c| format!("{}: {}", c.name, c.change))
        .collect();
    let backup = savefile::write(&opened.path, &opened.edited)?;
    Ok((log, backup))
}

/// `pouch` as the seed a save plays deals it: run `run`'s seed, else the
/// installed one, so what every new game of it holds shows held. With
/// neither, the game's own table.
pub fn dealt(pouch: &Pouch, run: Option<&str>) -> Result<Pouch> {
    let history = History::load()?;
    let entry = match run {
        Some(id) => (Runs::load()?.get(id)?.seed_id()).and_then(|s| history.get(s).ok()),
        None => history.installed_entry().ok(),
    };
    match entry {
        Some(e) => start_edits::seeded(pouch.clone(), &e.settings),
        None => Ok(pouch.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::murmur3;

    /// A save folder holding slot 0 with Bool 11 false and Int 22 at 5.
    fn folder(name: &str) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-save-editor-{name}"));
        let path = savefile::slot_file(&dir, 0);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, Save::fixture(&[(0, 0), (11, 0), (0, 2), (22, 5)])).unwrap();
        dir
    }

    fn pending(edits: &[(u32, &str)]) -> Pending {
        Pending {
            presets: vec![],
            edits: edits.iter().map(|&(h, v)| Edit::new(h, v)).collect(),
        }
    }

    #[test]
    fn open_applies_the_pending_edits_and_says_what_they_change() {
        let dir = folder("open");
        let gd = GameData::default();
        let opened = open(&gd, &dir, 0, &pending(&[(11, "true"), (22, "5")])).unwrap();
        let changed: Vec<u32> = opened.changes(&gd).iter().map(|c| c.hash).collect();
        assert_eq!(changed, [11]);
        assert_eq!(
            opened.original.scalar(opened.original.get(11).unwrap()),
            Some(0)
        );
    }

    #[test]
    fn stage_drops_what_changes_nothing() {
        let dir = folder("stage");
        let gd = GameData::default();
        let (inv, pouch) = (Inventory::default(), Pouch::default());
        let staged = stage(
            &gd,
            &inv,
            &pouch,
            &dir,
            0,
            &pending(&[(11, "true"), (22, "5")]),
        );
        let staged = staged.unwrap();
        assert_eq!(staged.edits, [Edit::new(11, "true")]);
        assert_eq!(staged.count, 1);
        let back = pending(&[(11, "true"), (22, "9"), (11, "false"), (22, "5")]);
        let none = stage(&gd, &inv, &pouch, &dir, 0, &back).unwrap();
        assert_eq!((none.edits.len(), none.count), (0, 0));
    }

    #[test]
    fn write_keeps_a_backup_and_refuses_a_stale_view() {
        let dir = folder("write");
        let gd = GameData::default();
        let path = savefile::slot_file(&dir, 0);
        let edits = pending(&[(22, "9")]);
        assert!(write(&gd, &dir, 0, &edits, stamp(&path).unwrap() + 1).is_err());
        let (log, backup) = write(&gd, &dir, 0, &edits, stamp(&path).unwrap()).unwrap();
        assert_eq!(log, ["#00000016: 5 -> 9"]);
        assert!(backup.exists());
        let saved = savefile::load(&path).unwrap();
        assert_eq!(saved.scalar(saved.get(22).unwrap()), Some(9));
        assert!(open(&gd, &dir, 0, &pending(&[(murmur3(b"Nope"), "1")])).is_err());
    }

    #[test]
    fn last_reads_the_slot_continue_loads_and_none_without_a_save() {
        let dir = folder("last");
        let (stamp, save) = last(&dir).unwrap().unwrap();
        assert_eq!(stamp, super::stamp(&savefile::slot_file(&dir, 0)).unwrap());
        assert_eq!(save.scalar(save.get(22).unwrap()), Some(5));
        assert!(last(&dir.join("gone")).unwrap().is_none());
        std::fs::remove_dir_all(dir.join("slot_00")).unwrap();
        assert!(last(&dir).unwrap().is_none());
    }
}
