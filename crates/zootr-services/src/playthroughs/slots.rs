//! A save folder's slots as a run's page lists them: each one's label,
//! play time and when it was saved, and the one its progress reads: the
//! latest, the one written last, since the game's autosave moves from
//! slot to slot. Any other is only viewed, on the run's page, for as long
//! as it stays open.

use std::path::{Path, PathBuf};

use anyhow::Result;
use ounce_formats::Save;
use serde::Serialize;

use super::{Config, Runs};
use zootr_game::saved::PLAY_TIME;
use zootr_game::savefile;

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
    (saved_in(dir).into_iter())
        .map(|(slot, saved)| Slot {
            slot,
            label: format!("Slot {slot}"),
            played: (std::fs::read(savefile::slot_file(dir, slot)).ok())
                .and_then(|b| Save::parse(b).ok())
                .and_then(|save| play_time(&save)),
            saved,
        })
        .collect()
}

/// Each slot under `dir` holding a save, by number, with when it was
/// saved in Unix seconds: the file times alone, no save read.
fn saved_in(dir: &Path) -> Vec<(u8, u64)> {
    let numbers = savefile::slots(dir).unwrap_or_default();
    (numbers.into_iter())
        .map(|slot| {
            let modified =
                std::fs::metadata(savefile::slot_file(dir, slot)).and_then(|m| m.modified());
            let saved = (modified.ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            (slot, saved)
        })
        .collect()
}

/// [`shown`] among the slots under `dir`, reading saves only when it must:
/// the latest is found from file times, and play time settles only a tie.
/// The tracker asks on every read, and parsing every slot cost more than
/// the rest of finding the run.
fn shown_in(dir: &Path, view: Option<u8>) -> Option<u8> {
    let saved = saved_in(dir);
    if let Some(view) = view
        && saved.iter().any(|(slot, _)| *slot == view)
    {
        return Some(view);
    }
    let newest = saved.iter().map(|(_, at)| *at).max()?;
    match saved.iter().filter(|(_, at)| *at == newest).count() {
        1 => saved
            .iter()
            .find(|(_, at)| *at == newest)
            .map(|(slot, _)| *slot),
        _ => shown(&slots_in(dir), view),
    }
}

/// The slot progress reads among `slots`: `view` while it holds a save,
/// else the latest, the one written last (played longest on a tie).
pub fn shown(slots: &[Slot], view: Option<u8>) -> Option<u8> {
    if let Some(view) = view
        && slots.iter().any(|s| s.slot == view)
    {
        return Some(view);
    }
    (slots.iter())
        .max_by_key(|s| (s.saved, s.played))
        .map(|s| s.slot)
}

impl Runs {
    /// Run `id`'s slots, in its save folder as it is now
    /// ([`Runs::save_now`]).
    pub fn slots(&self, config: &Config, id: &str) -> Result<Vec<Slot>> {
        Ok(slots_in(&self.save_now(config, id)?))
    }

    /// The slot file run `id`'s progress and trackers read ([`shown`]):
    /// `view` while it holds a save, else the latest. None before its
    /// first save.
    pub fn shown_file(
        &self,
        config: &Config,
        id: &str,
        view: Option<u8>,
    ) -> Result<Option<(u8, PathBuf)>> {
        let dir = self.save_now(config, id)?;
        let shown = shown_in(&dir, view);
        Ok(shown.map(|slot| (slot, savefile::slot_file(&dir, slot))))
    }

    /// The save run `id`'s progress reads ([`Runs::shown_file`]), with its
    /// slot and its stamp ([`crate::save_editor::stamp`]). None before its
    /// first save.
    pub fn shown_save(
        &self,
        config: &Config,
        id: &str,
        view: Option<u8>,
    ) -> Result<Option<(u8, u64, Save)>> {
        let Some((slot, path)) = self.shown_file(config, id, view)? else {
            return Ok(None);
        };
        let stamp = crate::save_editor::stamp(&path)?;
        Ok(Some((slot, stamp, savefile::load(&path)?)))
    }
}

/// `save`'s play time in seconds.
fn play_time(save: &Save) -> Option<u32> {
    savefile::read(save, PLAY_TIME)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The bytes of a save that played `secs`, under the UInts' heading.
    pub(in crate::playthroughs) fn saved_after(secs: u32) -> Vec<u8> {
        Save::fixture(&[(0, 20), (PLAY_TIME.id(), secs)])
    }

    /// Writes slot `n` under `dir` as a save that played `secs`.
    pub(in crate::playthroughs) fn played(dir: &Path, n: u8, secs: u32) {
        let path = savefile::slot_file(dir, n);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, saved_after(secs)).unwrap();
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
    fn progress_reads_the_latest_slot_as_the_autosave_moves() {
        // The autosave wrote slot 2, then slot 5: slot 5 is the latest.
        let slots = [
            at(0, Some(6_505), 100),
            at(2, Some(6_641), 200),
            at(5, Some(7_246), 300),
        ];
        assert_eq!(shown(&slots, None), Some(5));
        let tie = [at(1, Some(60), 200), at(3, Some(90), 200)];
        assert_eq!(shown(&tie, None), Some(3), "the longer played of a tie");
        assert_eq!(shown(&[at(4, None, 900)], None), Some(4), "unreadable");
        assert_eq!(shown(&[], None), None);
    }

    #[test]
    fn the_latest_from_file_times_matches_the_one_listed() {
        let dir = scratch::dir("zootr-slots-times");
        played(&dir, 5, 7_246);
        std::thread::sleep(std::time::Duration::from_millis(1_100));
        played(&dir, 2, 6_641);
        assert_eq!(shown_in(&dir, None), shown(&slots_in(&dir), None));
        assert_eq!(shown_in(&dir, None), Some(2), "the one written last");
        assert_eq!(shown_in(&dir, Some(5)), Some(5));
        assert_eq!(shown_in(&dir, Some(3)), Some(2), "an empty slot's view");
        let tie = scratch::dir("zootr-slots-times-tie");
        played(&tie, 1, 60);
        played(&tie, 3, 90);
        let same = |n| {
            std::fs::File::options()
                .write(true)
                .open(savefile::slot_file(&tie, n))
        };
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);
        same(1).unwrap().set_modified(at).unwrap();
        same(3).unwrap().set_modified(at).unwrap();
        assert_eq!(shown_in(&tie, None), Some(3), "play time settles a tie");
        assert_eq!(
            shown_in(&scratch::dir("zootr-slots-times-none"), None),
            None
        );
    }

    #[test]
    fn a_viewed_slot_wins_while_it_holds_a_save() {
        let slots = [at(0, Some(117), 900), at(5, Some(7_246), 300)];
        assert_eq!(shown(&slots, Some(5)), Some(5));
        assert_eq!(shown(&slots, Some(3)), Some(0), "an empty slot's view");
    }

    #[test]
    fn a_runs_progress_reads_its_latest_slot_or_the_one_viewed() {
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
        assert!(
            runs.shown_save(&config, &id, None).unwrap().is_none(),
            "none yet"
        );
        let save = runs.save_dir(runs.get(&id).unwrap());
        played(&save, 5, 7_246);
        std::thread::sleep(std::time::Duration::from_millis(1_100));
        played(&save, 0, 7_300);
        let (slot, _, read) = runs.shown_save(&config, &id, None).unwrap().unwrap();
        assert_eq!((slot, play_time(&read)), (0, Some(7_300)));
        assert_eq!(runs.slots(&config, &id).unwrap().len(), 2);
        let (slot, _, read) = runs.shown_save(&config, &id, Some(5)).unwrap().unwrap();
        assert_eq!((slot, play_time(&read)), (5, Some(7_246)));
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
