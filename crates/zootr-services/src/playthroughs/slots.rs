//! A save folder's slots as a run's page lists them: each one's label,
//! play time and when it was saved, and the one its progress reads: the
//! latest, the one written last, since the game's autosave moves from
//! slot to slot. Any other is only viewed, on the run's page, for as long
//! as it stays open.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;

use super::{Config, Runs};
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
    (savefile::saved(dir).unwrap_or_default().into_iter())
        .map(|(slot, saved)| Slot {
            slot,
            label: format!("Slot {slot}"),
            played: savefile::played(dir, slot),
            saved,
        })
        .collect()
}

/// [`shown`] among the slots under `dir`, reading saves only when it must:
/// the latest is found from file times, and play time settles only a tie.
/// The tracker asks on every read, and parsing every slot cost more than
/// the rest of finding the run.
pub(super) fn shown_in(dir: &Path, view: Option<u8>) -> Option<u8> {
    let saved = savefile::saved(dir).unwrap_or_default();
    if let Some(view) = view
        && saved.iter().any(|(slot, _)| *slot == view)
    {
        return Some(view);
    }
    savefile::latest(&saved, |slot| savefile::played(dir, slot))
}

/// The slot progress reads among `slots`: `view` while it holds a save,
/// else the latest, the one written last (played longest on a tie).
pub fn shown(slots: &[Slot], view: Option<u8>) -> Option<u8> {
    if let Some(view) = view
        && slots.iter().any(|s| s.slot == view)
    {
        return Some(view);
    }
    let saved: Vec<_> = slots.iter().map(|s| (s.slot, s.saved)).collect();
    savefile::latest(&saved, |n| slots.iter().find(|s| s.slot == n)?.played)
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
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use ounce_formats::Save;
    use zootr_game::saved::PLAY_TIME;

    /// `save`'s play time in seconds.
    fn play_time(save: &Save) -> Option<u32> {
        savefile::read(save, PLAY_TIME)
    }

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

    /// Dates slot `n` under `dir` as written `at` seconds into a made-up
    /// day.
    pub(in crate::playthroughs) fn saved_at(dir: &Path, n: u8, at: u64) {
        let slot = savefile::slot_file(dir, n);
        let file = std::fs::File::options().write(true).open(slot).unwrap();
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000 + at);
        file.set_modified(at).unwrap();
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
        saved_at(&dir, 5, 0);
        played(&dir, 2, 6_641);
        saved_at(&dir, 2, 1);
        assert_eq!(shown_in(&dir, None), shown(&slots_in(&dir), None));
        assert_eq!(shown_in(&dir, None), Some(2), "the one written last");
        assert_eq!(shown_in(&dir, Some(5)), Some(5));
        assert_eq!(shown_in(&dir, Some(3)), Some(2), "an empty slot's view");
        let tie = scratch::dir("zootr-slots-times-tie");
        played(&tie, 1, 60);
        played(&tie, 3, 90);
        saved_at(&tie, 1, 0);
        saved_at(&tie, 3, 0);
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
        let shown = |runs: &Runs, view| {
            let (slot, path) = runs.shown_file(&config, &id, view).unwrap()?;
            Some((slot, play_time(&savefile::load(&path).unwrap())))
        };
        assert_eq!(shown(&runs, None), None, "none yet");
        let save = runs.save_dir(runs.get(&id).unwrap());
        played(&save, 5, 7_246);
        saved_at(&save, 5, 0);
        played(&save, 0, 7_300);
        saved_at(&save, 0, 1);
        assert_eq!(shown(&runs, None), Some((0, Some(7_300))));
        assert_eq!(runs.slots(&config, &id).unwrap().len(), 2);
        assert_eq!(shown(&runs, Some(5)), Some((5, Some(7_246))));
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
