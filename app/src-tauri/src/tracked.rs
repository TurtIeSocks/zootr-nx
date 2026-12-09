//! Which run a tracker view shows, and where it reads what Link has: the
//! live game while the run is the one playing, else its last save.

use std::path::PathBuf;

use ounce_formats::Save;
use zootr::config::{Config, Target};
use zootr::history::History;
use zootr::playthroughs::Runs;

use crate::runs;

/// A run as a tracker view reads it.
pub(crate) struct Tracked {
    pub(crate) run: String,
    /// Its seed's History id, once generated.
    pub(crate) seed: Option<u32>,
    /// It's the one playing, so the live game is ahead of its save.
    pub(crate) playing: bool,
    /// Where its save is now ([`Runs::save_now`]).
    save: PathBuf,
}

impl Tracked {
    /// Its last save, with its stamp. None before the first.
    pub(crate) fn last_save(&self) -> anyhow::Result<Option<(u64, Save)>> {
        zootr::save_editor::last(&self.save)
    }

    /// When its last save was written, which a tracker built from it is
    /// kept under.
    pub(crate) fn save_stamp(&self) -> Option<u64> {
        let newest = zootr::savefile::newest(&self.save).ok()??;
        zootr::save_editor::stamp(&newest).ok()
    }
}

/// Run `run`'s tracker, or with none named the run playing, else the run
/// played last. None when there's no such run.
pub(crate) fn tracked(run: Option<&str>) -> anyhow::Result<Option<Tracked>> {
    let config = Config::load()?;
    let history = History::load()?;
    tracked_in(&runs::loaded()?, &config, &history, run, Target::running)
}

/// [`tracked`], with `running` saying which targets' games run.
fn tracked_in(
    runs: &Runs,
    config: &Config,
    history: &History,
    run: Option<&str>,
    running: impl Fn(&Target) -> bool,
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
        save: runs.save_now(config, &id)?,
        run: id,
    }))
}

/// The run playing now and its seed's History id, if any run plays.
pub(crate) fn playing() -> anyhow::Result<Option<(String, Option<u32>)>> {
    let config = Config::load()?;
    let history = History::load()?;
    let runs = runs::loaded()?;
    let run = runs.playing_now(&config, &history, Target::running);
    Ok(run.map(|r| (r.id.clone(), r.seed_id())))
}

#[cfg(test)]
mod tests {
    use zootr::generate::Extras;
    use zootr::playthroughs::{Kind, stamp_of};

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
        let shown = tracked_in(&runs, &config, &history, Some(&a), |_| true);
        let shown = shown.unwrap().unwrap();
        assert!(!shown.playing);
        assert_eq!(shown.seed, Some(seed));
        let (stamp, save) = shown.last_save().unwrap().unwrap();
        assert_eq!(save.scalar(save.get(22).unwrap()), Some(5));
        assert_eq!(shown.save_stamp(), Some(stamp));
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
        std::fs::write(mods.join(zootr::config::STAMP), stamp).unwrap();
        let shown = |run, running: bool| {
            tracked_in(&runs, &config, &history, run, |_| running)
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
