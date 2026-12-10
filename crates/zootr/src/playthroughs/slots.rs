//! A save folder's slots as a run's page lists them: each one's label,
//! play time and when it was saved, and the one its progress reads: the
//! run's pick, else the one played longest. The newest isn't it: a new
//! file autosaves into a slot of its own, as a game started by mistake.

use std::path::{Path, PathBuf};

use anyhow::Result;
use ounce_formats::Save;
use serde::Serialize;

use super::progress::PLAY_TIME;
use super::{Config, Runs};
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

/// The slot progress reads among `slots`: `pick` while it holds a save,
/// else the one played longest, the newest of those played as long.
pub fn shown(slots: &[Slot], pick: Option<u8>) -> Option<u8> {
    if let Some(pick) = pick
        && slots.iter().any(|s| s.slot == pick)
    {
        return Some(pick);
    }
    (slots.iter())
        .max_by_key(|s| (s.played, s.saved))
        .map(|s| s.slot)
}

impl Runs {
    /// Run `id`'s slots, in its save folder as it is now
    /// ([`Runs::save_now`]).
    pub fn slots(&self, config: &Config, id: &str) -> Result<Vec<Slot>> {
        Ok(slots_in(&self.save_now(config, id)?))
    }

    /// Picks the slot run `id`'s progress reads: none for the one played
    /// longest.
    pub fn pick_slot(&mut self, id: &str, slot: Option<u8>) -> Result<()> {
        self.get_mut(id)?.slot = slot;
        Ok(())
    }

    /// The slot file run `id`'s progress and trackers read ([`shown`]),
    /// with its slot. None before its first save.
    pub fn shown_file(&self, config: &Config, id: &str) -> Result<Option<(u8, PathBuf)>> {
        let dir = self.save_now(config, id)?;
        let shown = shown(&slots_in(&dir), self.get(id)?.slot);
        Ok(shown.map(|slot| (slot, savefile::slot_file(&dir, slot))))
    }

    /// The save run `id`'s progress reads ([`Runs::shown_file`]), with its
    /// slot and its stamp ([`crate::save_editor::stamp`]). None before its
    /// first save.
    pub fn shown_save(&self, config: &Config, id: &str) -> Result<Option<(u8, u64, Save)>> {
        let Some((slot, path)) = self.shown_file(config, id)? else {
            return Ok(None);
        };
        let stamp = crate::save_editor::stamp(&path)?;
        Ok(Some((slot, stamp, savefile::load(&path)?)))
    }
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

    /// A slot `n` played `played`, saved `saved`.
    fn at(n: u8, played: Option<u32>, saved: u64) -> Slot {
        Slot {
            slot: n,
            label: format!("Slot {n}"),
            played,
            saved,
        }
    }

    #[test]
    fn progress_reads_the_slot_played_longest_not_the_newest() {
        // As on 2026-12-10: two hours in slot 5, a new file in slots 0 and 4.
        let slots = [
            at(0, Some(117), 900),
            at(2, Some(6_641), 100),
            at(4, Some(11), 800),
            at(5, Some(7_246), 300),
        ];
        assert_eq!(shown(&slots, None), Some(5));
        let tie = [at(1, Some(60), 100), at(3, Some(60), 200), at(4, None, 900)];
        assert_eq!(shown(&tie, None), Some(3), "the newest of a tie");
        assert_eq!(shown(&[at(4, None, 900)], None), Some(4), "unreadable");
        assert_eq!(shown(&[], None), None);
    }

    #[test]
    fn a_saved_pick_wins_while_its_slot_holds_a_save() {
        let slots = [at(0, Some(117), 900), at(5, Some(7_246), 300)];
        assert_eq!(shown(&slots, Some(0)), Some(0));
        assert_eq!(shown(&slots, Some(3)), Some(5), "an empty slot's pick");
    }

    #[test]
    fn a_runs_pick_is_kept_in_the_index_and_its_progress_reads_it() {
        use super::super::Kind;
        let dir = scratch::dir("zootr-slots-pick");
        let config = Config {
            targets: vec![crate::config::tests::target("FakeTarget", None)],
            ..Default::default()
        };
        let mut runs = Runs::empty(&dir);
        let id = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        assert!(runs.shown_save(&config, &id).unwrap().is_none(), "none yet");
        let save = runs.save_dir(runs.get(&id).unwrap());
        played(&save, 0, 117);
        played(&save, 5, 7_246);
        let (slot, _, read) = runs.shown_save(&config, &id).unwrap().unwrap();
        assert_eq!((slot, play_time(&read)), (5, Some(7_246)));
        assert_eq!(runs.slots(&config, &id).unwrap().len(), 2);
        runs.save().unwrap();
        let index = std::fs::read_to_string(dir.join(super::super::INDEX)).unwrap();
        assert!(!index.contains("\"slot\""), "no pick, no field: {index}");
        runs.pick_slot(&id, Some(0)).unwrap();
        runs.save().unwrap();
        let back = Runs::load_from(&dir).unwrap();
        assert_eq!(back.get(&id).unwrap().slot, Some(0));
        let (slot, _, read) = back.shown_save(&config, &id).unwrap().unwrap();
        assert_eq!((slot, play_time(&read)), (0, Some(117)));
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
