//! A save folder's slots as a run's page lists them: each one's label,
//! play time and when it was saved.

use std::path::Path;

use ounce_formats::Save;
use serde::Serialize;

use super::progress::PLAY_TIME;
use crate::savefile;

/// One slot of a save folder that holds a save.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "SaveSlot")]
pub struct Slot {
    /// Its folder's number: `slot_02` is 2.
    pub slot: u8,
    /// `Slot N`. The game's `caption.sav` holds the save's map, its date
    /// and a picture, but no name for the file.
    pub label: String,
    /// Time played in seconds, when the save holds it.
    pub played: Option<u32>,
    /// When it was saved, in Unix seconds.
    pub saved: u64,
}

/// Every slot under the save folder `dir` holding a save, by number. A
/// slot that can't be read is listed with no play time.
pub fn slots_in(dir: &Path) -> Vec<Slot> {
    let numbers = savefile::slots(dir).unwrap_or_default();
    (numbers.into_iter())
        .map(|slot| {
            let path = savefile::slot_file(dir, slot);
            let played = (std::fs::read(&path).ok())
                .and_then(|b| Save::parse(b).ok())
                .and_then(|save| play_time(&save));
            let saved = (std::fs::metadata(&path).and_then(|m| m.modified()).ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            Slot {
                slot,
                label: format!("Slot {slot}"),
                played,
                saved,
            }
        })
        .collect()
}

/// `save`'s play time in seconds.
fn play_time(save: &Save) -> Option<u32> {
    save.get(PLAY_TIME).and_then(|e| save.scalar(e))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Writes slot `n` under `dir` as a save that played `secs`.
    pub(in crate::playthroughs) fn played(dir: &Path, n: u8, secs: u32) {
        let path = savefile::slot_file(dir, n);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, Save::fixture(&[(0, 2), (PLAY_TIME, secs)])).unwrap();
    }

    #[test]
    fn a_folders_slots_list_their_play_time_and_an_unreadable_one_lists_none() {
        let dir = scratch::dir("zootr-slots-list");
        played(&dir, 2, 7_246);
        played(&dir, 0, 117);
        std::fs::create_dir_all(dir.join("slot_04")).unwrap();
        std::fs::write(dir.join("slot_04/progress.sav"), "broken").unwrap();
        std::fs::create_dir_all(dir.join("slot_05")).unwrap();
        let slots = slots_in(&dir);
        let seen: Vec<_> = (slots.iter())
            .map(|s| (s.slot, s.label.as_str(), s.played))
            .collect();
        assert_eq!(
            seen,
            [
                (0, "Slot 0", Some(117)),
                (2, "Slot 2", Some(7_246)),
                (4, "Slot 4", None)
            ]
        );
        assert!(slots.iter().all(|s| s.saved > 0));
        assert!(slots_in(&dir.join("gone")).is_empty());
    }
}
