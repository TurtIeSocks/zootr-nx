//! Which run a tracker view shows, and where it reads what Link has: the
//! live game while the run is the one playing, else its last save. A boot
//! an agent started always reads its last save.

use std::borrow::Cow;
use std::path::PathBuf;

use ounce_formats::Save;
use zootr::boots::{self, Boot};
use zootr::config::{Config, Target};
use zootr::history::{Entry, History};
use zootr::playthroughs::{self, Runs};
use zootr::savefile;

use crate::runs;

/// Which seed a tracker view shows.
#[derive(Clone, Debug, serde::Deserialize, specta::Type)]
// One TS name for it: the recorder has a `Source` too.
#[serde(rename = "SeedSource")]
pub(crate) enum Source {
    /// The run playing, else the run played last.
    Installed,
    /// A run, by id.
    Run(String),
    /// A game an agent started, by its folder's name. Read-only.
    Boot(String),
    /// The bench seed, never installed ([`crate::bench`]).
    Bench,
}

impl From<Option<String>> for Source {
    fn from(run: Option<String>) -> Self {
        run.map_or(Source::Installed, Source::Run)
    }
}

/// A run or a boot as a tracker view reads it.
pub(crate) struct Tracked {
    /// The run's id, or `boot/` and the boot's, which no run has.
    pub(crate) run: String,
    /// Its seed's History id, once generated.
    pub(crate) seed: Option<u32>,
    /// It's the one playing, so the live game is ahead of its save.
    pub(crate) playing: bool,
    /// It's a boot, which shows only what its save holds.
    pub(crate) boot: bool,
    /// The slot file its progress shows ([`Runs::shown_file`]): the one its
    /// page views, else the latest. None before its first save.
    shown: Option<PathBuf>,
}

impl Tracked {
    /// The save its progress shows, with its stamp. None before the first.
    pub(crate) fn last_save(&self) -> anyhow::Result<Option<(u64, Save)>> {
        let Some(path) = &self.shown else {
            return Ok(None);
        };
        let stamp = zootr::save_editor::stamp(path)?;
        Ok(Some((stamp, zootr::savefile::load(path)?)))
    }

    /// When that save was written, which a tracker built from it is kept
    /// under: picking another slot reads another file, so another stamp.
    pub(crate) fn save_stamp(&self) -> Option<u64> {
        zootr::save_editor::stamp(self.shown.as_ref()?).ok()
    }

    /// Seed `id`'s History entry as its tracker reads it. A boot's leaves
    /// out what the player did on the same seed: their marks, door guesses,
    /// check times and stones read.
    pub(crate) fn entry<'a>(
        &self,
        history: &'a History,
        id: u32,
    ) -> anyhow::Result<Cow<'a, Entry>> {
        let entry = history.get(id)?;
        Ok(match self.boot {
            true => Cow::Owned(Entry {
                marks: Default::default(),
                picks: Default::default(),
                ticks: Default::default(),
                read: Default::default(),
                ..entry.clone()
            }),
            false => Cow::Borrowed(entry),
        })
    }
}

/// `source`'s tracker, by `history`, which the caller has loaded for its
/// own use too. The bench seed has no run, so it gives the installed
/// seed's. None when no run has been played.
pub(crate) fn tracked(source: &Source, history: &History) -> anyhow::Result<Option<Tracked>> {
    let run = match source {
        Source::Boot(id) => return Ok(Some(of_boot(&boots::get(id)?, history))),
        Source::Run(id) => Some(id.as_str()),
        Source::Installed | Source::Bench => None,
    };
    let config = Config::load()?;
    tracked_in(
        &runs::loaded()?,
        &config,
        history,
        run,
        crate::running::running,
        crate::run_saves::viewing,
    )
}

/// `boot`'s tracker, from its latest slot.
fn of_boot(boot: &Boot, history: &History) -> Tracked {
    let slot = playthroughs::shown(&playthroughs::slots_in(&boot.save), None);
    Tracked {
        run: format!("boot/{}", boot.id),
        seed: (boot.record.as_ref())
            .and_then(|r| r.seed)
            .filter(|&seed| history.get(seed).is_ok()),
        playing: false,
        boot: true,
        shown: slot.map(|slot| savefile::slot_file(&boot.save, slot)),
    }
}

/// [`tracked`]'s run `run`, or with none named the run playing, else the
/// run played last, with `running` saying which targets' games run and `view`
/// which slot a run's page views in place of its latest.
fn tracked_in(
    runs: &Runs,
    config: &Config,
    history: &History,
    run: Option<&str>,
    running: impl Fn(&Target) -> bool,
    view: impl Fn(&str) -> Option<u8>,
) -> anyhow::Result<Option<Tracked>> {
    let played = || {
        (runs.runs.iter())
            .filter(|r| r.played.is_some())
            .max_by_key(|r| r.played)
    };
    let id = match run {
        Some(id) => id.to_owned(),
        None => match runs.playing_now(config, history, &running).or_else(played) {
            Some(run) => run.id.clone(),
            None => return Ok(None),
        },
    };
    Ok(Some(Tracked {
        seed: runs.get(&id)?.seed_id(),
        playing: runs.playing(config, history, &id, &running)?,
        boot: false,
        shown: runs
            .shown_file(config, &id, view(&id))?
            .map(|(_, path)| path),
        run: id,
    }))
}

/// The run playing now and its seed's History id, if any run plays.
pub(crate) fn playing() -> anyhow::Result<Option<(String, Option<u32>)>> {
    let config = Config::load()?;
    let history = History::load()?;
    let runs = runs::loaded()?;
    let run = runs.playing_now(&config, &history, crate::running::running);
    Ok(run.map(|r| (r.id.clone(), r.seed_id())))
}

#[cfg(test)]
mod tests {
    use zootr::boots::Record;
    use zootr::generate::Extras;
    use zootr::history::Mark;
    use zootr::playthroughs::{Kind, PLAY_TIME, stamp_of};

    use super::*;

    /// A config with one target whose mod and save folders are in `dir`.
    fn config(dir: &std::path::Path) -> Config {
        let target = serde_json::json!({
            "name": "FakeTarget",
            "app": "/nowhere",
            "mod_dir": dir.join("mods"),
        });
        Config {
            targets: vec![serde_json::from_value(target).unwrap()],
            ..Default::default()
        }
    }

    /// History holding one seed, its report empty.
    fn history() -> (History, u32) {
        let report = serde_json::json!({
            "seed": "7", "spots": [], "defaults": [], "actors": 0, "files": 0,
        });
        let mut history = History::default();
        let report = serde_json::from_value(report).unwrap();
        let id = (history.add(
            Default::default(),
            Extras::default(),
            Default::default(),
            report,
        ))
        .id;
        (history, id)
    }

    /// Two runs on the target: `a` pointing at `seed`, then `b`, played
    /// after it.
    fn runs(dir: &std::path::Path, config: &Config, seed: u32) -> (Runs, String, String) {
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let mut make = || {
            let made = runs.create(config, "FakeTarget", "", "", Kind::Standard);
            made.unwrap().id.clone()
        };
        let (a, b) = (make(), make());
        let run = runs.get_mut(&a).unwrap();
        (run.seed, run.played) = (Some(seed.to_string()), Some(2));
        runs.get_mut(&b).unwrap().played = Some(3);
        (runs, a, b)
    }

    #[test]
    fn a_run_not_playing_reads_its_own_save() {
        let dir = scratch::dir("zootr-app-tracked-save");
        let config = config(&dir);
        let (history, seed) = history();
        let (runs, a, _) = runs(&dir, &config, seed);
        let own = runs.save_dir(runs.get(&a).unwrap());
        let slot = zootr::savefile::slot_file(&own, 0);
        std::fs::create_dir_all(slot.parent().unwrap()).unwrap();
        std::fs::write(&slot, Save::fixture(&[(0, 2), (22, 5)])).unwrap();
        // Its game runs, but its seed isn't in the mod.
        let shown = tracked_in(&runs, &config, &history, Some(&a), |_| true, |_| None);
        let shown = shown.unwrap().unwrap();
        assert!(!shown.playing);
        assert_eq!(shown.seed, Some(seed));
        let (stamp, save) = shown.last_save().unwrap().unwrap();
        assert_eq!(save.scalar(save.get(22).unwrap()), Some(5));
        assert_eq!(shown.save_stamp(), Some(stamp));
    }

    #[test]
    fn a_run_not_playing_reads_its_latest_slot_or_the_one_viewed() {
        let dir = scratch::dir("zootr-app-tracked-slot");
        let config = config(&dir);
        let (history, seed) = history();
        let (runs, a, _) = runs(&dir, &config, seed);
        let own = runs.save_dir(runs.get(&a).unwrap());
        // The autosave wrote slot 3, then moved on to slot 0.
        for (n, secs) in [(3, 7000), (0, 7100)] {
            let slot = zootr::savefile::slot_file(&own, n);
            std::fs::create_dir_all(slot.parent().unwrap()).unwrap();
            std::fs::write(&slot, Save::fixture(&[(0, 2), (PLAY_TIME, secs)])).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1_100));
        }
        let read = |view: Option<u8>| {
            let shown = tracked_in(&runs, &config, &history, Some(&a), |_| false, |_| view);
            let (_, save) = shown.unwrap().unwrap().last_save().unwrap().unwrap();
            save.scalar(save.get(PLAY_TIME).unwrap())
        };
        assert_eq!(read(None), Some(7100));
        assert_eq!(read(Some(3)), Some(7000));
    }

    #[test]
    fn a_boot_reads_its_latest_slot_and_none_of_the_players_marks() {
        let dir = scratch::dir("zootr-app-tracked-boot");
        let (mut history, seed) = history();
        history.mark(seed, 7, Some(Mark::Got)).unwrap();
        history.tick(seed, &[7], &[], 100).unwrap();
        let entry = history.entries.iter_mut().find(|e| e.id == seed).unwrap();
        entry.picks.insert("FakeDoor".into(), "FakeDungeon".into());
        entry.read.insert("FakeStone".into());
        let save = dir.join("save");
        for (n, secs) in [(3, 7000), (0, 7100)] {
            let slot = savefile::slot_file(&save, n);
            std::fs::create_dir_all(slot.parent().unwrap()).unwrap();
            std::fs::write(&slot, Save::fixture(&[(0, 2), (PLAY_TIME, secs)])).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1_100));
        }
        let boot = |seed| Boot {
            id: "fake-boot".into(),
            save: save.clone(),
            record: Some(Record {
                seed: Some(seed),
                target: "FakeTarget".into(),
                session: String::new(),
                from: None,
                started: 1,
            }),
        };
        let shown = of_boot(&boot(seed), &history);
        assert!(!shown.playing);
        assert_eq!(shown.seed, Some(seed));
        let (_, read) = shown.last_save().unwrap().unwrap();
        assert_eq!(read.scalar(read.get(PLAY_TIME).unwrap()), Some(7100));
        let entry = shown.entry(&history, seed).unwrap();
        assert!(entry.marks.is_empty() && entry.ticks.is_empty());
        assert!(entry.picks.is_empty() && entry.read.is_empty());
        let gone = of_boot(&boot(seed + 1), &history);
        assert_eq!(gone.seed, None, "History dropped its seed");
    }

    #[test]
    fn the_run_playing_reads_live_and_is_the_one_followed() {
        let dir = scratch::dir("zootr-app-tracked-live");
        let config = config(&dir);
        let (history, seed) = history();
        let (runs, a, b) = runs(&dir, &config, seed);
        let mods = &config.targets[0].mod_dir;
        std::fs::create_dir_all(mods).unwrap();
        let stamp = format!("build\nromfs\n{}", stamp_of(history.get(seed).unwrap()));
        std::fs::write(mods.join(zootr::generate::STAMP), stamp).unwrap();
        let shown = |run, running: bool| {
            tracked_in(&runs, &config, &history, run, |_| running, |_| None)
                .unwrap()
                .unwrap()
        };
        assert!(shown(Some(&a), true).playing);
        assert!(!shown(Some(&a), false).playing, "its game closed");
        assert!(!shown(Some(&b), true).playing, "another run's seed is in");
        assert_eq!(shown(None, true).run, a, "the run playing");
        assert_eq!(shown(None, false).run, b, "the run played last");
    }
}
