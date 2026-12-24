//! The run that's playing: its target's game runs, and the target's mod
//! stamp is the run's seed in the run's looks. A stamp no run matches is
//! another seed's mod. A run that isn't playing reads its last save.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use super::loans::Loans;
use super::swap::{busy, swapped};
use super::{Playthrough, Runs};
use crate::config::{Config, Target};
use crate::history::{Entry, History};
use zootr_seed::generate::{Stamp, seed_stamp, stamped_seed};

/// What a target's mod holds, by its stamp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holds {
    /// No stamp: no seed, or one installed before stamps.
    Nothing,
    /// Run `id`'s seed, in its looks.
    Run(String),
    /// A seed in looks no run has.
    Foreign,
}

/// Seed `entry`'s stamp as its install wrote it: [`seed_stamp`].
pub fn stamp_of(entry: &Entry) -> String {
    seed_stamp(entry.brief.seed, &entry.settings, &entry.extras)
}

/// A save file to write.
pub struct ToWrite {
    pub path: PathBuf,
    pub lent: Option<Lent>,
}

/// A run's save in a target's swap folder: an edit there is that run's, and
/// goes back to it with the folder.
pub struct Lent {
    pub folder: PathBuf,
    /// The run, by id and by name.
    pub run: String,
    pub name: String,
}

/// Slot `slot`'s save ([`Config::save_file`]), to write ([`writable`]).
pub fn to_write(slot: &str) -> Result<ToWrite> {
    writable(&Config::load()?, Config::save_file(slot)?)
}

/// The save at `path`, to write: refused while a game that plays it runs,
/// or will copy over it.
pub fn writable(config: &Config, path: PathBuf) -> Result<ToWrite> {
    Runs::load_from(&super::dir()?)?.may_write(config, path, Target::running)
}

impl Runs {
    /// [`writable`], with `running` saying which games run.
    fn may_write(
        &self,
        config: &Config,
        path: PathBuf,
        running: impl Fn(&Target) -> bool,
    ) -> Result<ToWrite> {
        let holds = |t: &&Target| t.save_dir.as_deref().is_some_and(|d| within(&path, d));
        let targets: Vec<_> = config.targets.iter().filter(holds).collect();
        let mut up = (targets.iter().find(|t| running(t))).map(|t| t.name.clone());
        let own = |run: &&Playthrough| within(&path, &self.save_dir(run));
        for run in self.runs.iter().filter(own) {
            if up.is_none() {
                up = self.playing_own(config, run, &running)?;
            }
        }
        if let Some(up) = up {
            bail!("Close the game first: {up} is running");
        }
        let mut lent = None;
        for dir in targets.iter().filter_map(|t| t.save_dir.as_deref()) {
            if let Some(run) = self.lent_at(config, dir)? {
                lent = Some(Lent {
                    folder: dir.to_owned(),
                    run: run.id.clone(),
                    name: run.name.clone(),
                });
                break;
            }
        }
        Ok(ToWrite { path, lent })
    }

    /// The running game that has `run`'s own save folder open, its target
    /// taking a save path, or will copy over it, having the run on loan.
    pub(in crate::playthroughs) fn playing_own(
        &self,
        config: &Config,
        run: &Playthrough,
        running: &impl Fn(&Target) -> bool,
    ) -> Result<Option<String>> {
        let takes = config.named(&run.target).ok().filter(|t| t.takes_save());
        if let Some(up) = takes.and_then(|t| busy(config, t, running)) {
            return Ok(Some(up.name.clone()));
        }
        self.on_loan(config, run, running)
    }

    /// What `target`'s mod holds: the run whose seed it is, among the runs
    /// on a target with its mod folder, the one played last when several
    /// are.
    pub fn holding(&self, config: &Config, history: &History, target: &Target) -> Holds {
        let Some(stamp) = stamped_seed(&target.mod_dir) else {
            return Holds::Nothing;
        };
        let here = |run: &&Playthrough| {
            config
                .named(&run.target)
                .is_ok_and(|t| t.mod_dir == target.mod_dir)
        };
        let stamped = |run: &&Playthrough| {
            (run.seed_id())
                .and_then(|id| history.get(id).ok())
                .is_some_and(|entry| stamp_of(entry) == stamp)
        };
        // A seed's stamp is costly, so the run played last is asked first.
        let mut held: Vec<_> = self.runs.iter().filter(here).collect();
        held.sort_by_key(|run| run.played);
        match held.into_iter().rev().find(stamped) {
            Some(run) => Holds::Run(run.id.clone()),
            None => Holds::Foreign,
        }
    }

    /// The version of zootr that built the install on run `id`'s target,
    /// while it holds the run's seed in the run's looks. None for another
    /// seed or none, and for a stamp from before stamps kept it.
    pub fn built_by(&self, config: &Config, history: &History, id: &str) -> Result<Option<String>> {
        let run = self.get(id)?;
        let target = config.named(&run.target)?;
        let entry = run.seed_id().and_then(|seed| history.get(seed).ok());
        let Some(entry) = entry else {
            return Ok(None);
        };
        let stamp = Stamp::read(&target.mod_dir).filter(|s| s.seed == stamp_of(entry));
        Ok(stamp.and_then(|s| s.version))
    }

    /// Whether run `id` is the one playing: its target's game runs, as
    /// `running` says, with the run's seed in its mod.
    pub fn playing(
        &self,
        config: &Config,
        history: &History,
        id: &str,
        running: impl Fn(&Target) -> bool,
    ) -> Result<bool> {
        let run = self.get(id)?;
        let target = config.named(&run.target)?;
        Ok(running(target) && self.holding(config, history, target) == Holds::Run(run.id.clone()))
    }

    /// The run playing on any target, as `running` says.
    pub fn playing_now(
        &self,
        config: &Config,
        history: &History,
        running: impl Fn(&Target) -> bool,
    ) -> Option<&Playthrough> {
        (config.targets.iter())
            .filter(|t| running(t))
            .find_map(|t| match self.holding(config, history, t) {
                Holds::Run(id) => self.get(&id).ok(),
                _ => None,
            })
    }

    /// The swap targets whose game `running` says runs, each with the run
    /// whose save its folder holds: the games to watch, so their save goes
    /// back to its run when they quit ([`Runs::returned`]).
    pub fn lent_running(
        &self,
        config: &Config,
        running: impl Fn(&Target) -> bool,
    ) -> Result<Vec<(Target, String)>> {
        Ok((self.loaned(config)?.into_iter())
            .filter(|(target, _)| running(target))
            .map(|(target, run)| (target.clone(), run.id.clone()))
            .collect())
    }

    /// The run whose save swap folder `folder` holds now: an edit there is
    /// that run's, copied back to it with the folder ([`Runs::save_now`]).
    pub fn lent_at(&self, config: &Config, folder: &Path) -> Result<Option<&Playthrough>> {
        Ok((self.loaned(config)?.into_iter())
            .find(|(target, _)| target.save_dir.as_deref() == Some(folder))
            .map(|(_, run)| run))
    }

    /// Each swap target whose folder a filled loan lends to a run there
    /// is, with that run.
    fn loaned<'c>(&self, config: &'c Config) -> Result<Vec<(&'c Target, &Playthrough)>> {
        let loans = Loans::read(&self.dir)?;
        Ok((loans.all())
            .filter_map(|(name, loan)| {
                let target = config.named(name).ok()?;
                loan.holds(swapped(target)?).then_some(())?;
                Some((target, self.get(&loan.run).ok()?))
            })
            .collect())
    }
}

/// Whether `path` is in folder `dir`, as named or as both are through links.
fn within(path: &Path, dir: &Path) -> bool {
    path.starts_with(dir) || real(path).starts_with(real(dir))
}

/// `path` with its links followed, as far as it's there.
fn real(path: &Path) -> PathBuf {
    let followed = |at: &Path| {
        let real = std::fs::canonicalize(at).ok()?;
        Some(real.join(path.strip_prefix(at).ok()?))
    };
    (path.ancestors().find_map(followed)).unwrap_or_else(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::config::tests::target;
    use crate::playthroughs::Kind;
    use zootr_game::savefile;
    use zootr_seed::generate::Extras;

    /// A config with one target whose mod folder is under `dir`.
    fn config(dir: &Path) -> Config {
        Config {
            targets: vec![Target {
                mod_dir: dir.join("mods"),
                ..target("FakeTarget", None)
            }],
            ..Default::default()
        }
    }

    /// History in `dir` holding a seed with `extras`, and its id.
    fn seeded(history: &mut History, extras: Extras) -> u32 {
        let report = zootr_seed::generate::fixture::report(7);
        history
            .add(Default::default(), extras, Default::default(), report)
            .id
    }

    /// A run on the target, pointing at seed `seed`.
    fn run(runs: &mut Runs, config: &Config, seed: u32) -> String {
        let made = runs.create(config, "FakeTarget", "", "", Kind::Standard);
        let id = made.unwrap().id.clone();
        runs.get_mut(&id).unwrap().seed = Some(seed.to_string());
        id
    }

    /// Writes the stamp an install of `entry` writes into `target`.
    fn stamp(target: &Target, entry: &Entry) {
        std::fs::create_dir_all(&target.mod_dir).unwrap();
        let key = format!("fake build\n/fake/romfs\n{}", stamp_of(entry));
        std::fs::write(target.mod_dir.join(zootr_seed::generate::STAMP), key).unwrap();
    }

    fn looks() -> Extras {
        Extras {
            colors: zootr_cosmetics::colors::Colors::from([(
                "FakePalette".into(),
                zootr_cosmetics::colors::Picked {
                    hex: "#102030".into(),
                    split: vec![],
                },
            )]),
            ..Default::default()
        }
    }

    #[test]
    fn a_seed_kept_in_history_stamps_as_its_install_did() {
        let dir = scratch::dir("zootr-runs-stamp-kept");
        let mut history = History::load_from(dir.join("history")).unwrap();
        let built = looks();
        let id = seeded(&mut history, built.clone());
        history.save().unwrap();
        let history = History::load_from(dir.join("history")).unwrap();
        let entry = history.get(id).unwrap();
        assert_eq!(stamp_of(entry), seed_stamp(7, &Default::default(), &built));
    }

    #[test]
    fn a_stamp_names_the_run_whose_seed_and_looks_it_is() {
        let dir = scratch::dir("zootr-runs-stamp-match");
        let config = config(&dir);
        let on = &config.targets[0];
        let mut history = History::load_from(dir.join("history")).unwrap();
        let plain = seeded(&mut history, Extras::default());
        let styled = seeded(&mut history, looks());
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let a = run(&mut runs, &config, plain);
        let b = run(&mut runs, &config, styled);
        assert_eq!(runs.holding(&config, &history, on), Holds::Nothing);
        stamp(on, history.get(plain).unwrap());
        assert_eq!(runs.holding(&config, &history, on), Holds::Run(a.clone()));
        // The same seed in other looks is the other run's.
        stamp(on, history.get(styled).unwrap());
        assert_eq!(runs.holding(&config, &history, on), Holds::Run(b));
        runs.get_mut(&a).unwrap().seed = None;
        stamp(on, history.get(plain).unwrap());
        assert_eq!(runs.holding(&config, &history, on), Holds::Foreign);
    }

    /// A target holding the run's seed names the version that built it.
    /// Another seed, or a stamp from before versions, names none.
    #[test]
    fn a_target_holding_a_runs_seed_names_the_version_that_built_it() {
        let dir = scratch::dir("zootr-runs-built-by");
        let config = config(&dir);
        let on = &config.targets[0];
        let mut history = History::load_from(dir.join("history")).unwrap();
        let seed = seeded(&mut history, Extras::default());
        let other = seeded(&mut history, looks());
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let id = run(&mut runs, &config, seed);
        let built_by = |runs: &Runs| runs.built_by(&config, &history, &id).unwrap();
        assert_eq!(built_by(&runs), None, "nothing installed");
        let versioned = |entry: &Entry| format!("version 0.0.1\n{}", stamp_of(entry));
        std::fs::create_dir_all(&on.mod_dir).unwrap();
        let at = on.mod_dir.join(zootr_seed::generate::STAMP);
        std::fs::write(&at, versioned(history.get(seed).unwrap())).unwrap();
        assert_eq!(built_by(&runs).as_deref(), Some("0.0.1"));
        std::fs::write(&at, versioned(history.get(other).unwrap())).unwrap();
        assert_eq!(built_by(&runs), None, "another seed");
        stamp(on, history.get(seed).unwrap());
        assert_eq!(built_by(&runs), None, "a stamp from before versions");
    }

    #[test]
    fn a_run_plays_while_its_game_runs_with_its_seed_in() {
        let dir = scratch::dir("zootr-runs-playing");
        let config = config(&dir);
        let on = &config.targets[0];
        let mut history = History::load_from(dir.join("history")).unwrap();
        let seed = seeded(&mut history, Extras::default());
        let other = seeded(&mut history, looks());
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let id = run(&mut runs, &config, seed);
        stamp(on, history.get(seed).unwrap());
        assert!(runs.playing(&config, &history, &id, |_| true).unwrap());
        assert!(!runs.playing(&config, &history, &id, |_| false).unwrap());
        assert_eq!(
            runs.playing_now(&config, &history, |_| true).map(|r| &r.id),
            Some(&id)
        );
        // Another seed in the mod: its game runs, but not this run.
        stamp(on, history.get(other).unwrap());
        assert!(!runs.playing(&config, &history, &id, |_| true).unwrap());
        assert!(runs.playing_now(&config, &history, |_| true).is_none());
    }

    #[test]
    fn a_running_swap_target_names_the_run_its_folder_holds() {
        use crate::playthroughs::swap::tests::{idle, lend, new, setup};
        let dir = scratch::dir("zootr-runs-lent-running");
        let (config, mut runs, _) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        assert!(runs.lent_running(&config, |_| true).unwrap().is_empty());
        lend(&mut runs, &config, &a).unwrap();
        let lent = runs.lent_running(&config, |_| true).unwrap();
        let named: Vec<_> = lent.iter().map(|(t, id)| (t.name.as_str(), id)).collect();
        assert_eq!(named, [("FakeTarget", &a)]);
        assert!(runs.lent_running(&config, idle).unwrap().is_empty());
        runs.runs.retain(|r| r.id != a);
        let gone = runs.lent_running(&config, |_| true).unwrap();
        assert!(
            gone.is_empty(),
            "a deleted run's folder is set aside, not watched"
        );
    }

    /// Runs on a swap target in `FakeTarget`'s folder, beside another
    /// target with a folder of its own.
    fn two(dir: &Path) -> (Config, Runs, PathBuf) {
        let (mut config, runs, folder) = crate::playthroughs::swap::tests::setup(dir);
        let other = target("FakeOther", dir.join("other").to_str());
        config.targets.push(other);
        (config, runs, folder)
    }

    /// Why `path` can't be written while only `up`'s game runs.
    fn refused(runs: &Runs, config: &Config, path: &Path, up: &str) -> Option<String> {
        let save = runs.may_write(config, path.to_owned(), |t| t.name == up);
        save.err().map(|e| e.to_string())
    }

    const UP: Option<&str> = Some("Close the game first: FakeTarget is running");

    /// The paths the app's editor writes: the installed game's slot, and a
    /// run's where its save is now.
    #[test]
    fn only_a_game_that_plays_a_save_keeps_it_from_a_write() {
        use crate::playthroughs::swap::tests::{lend, new, save};
        let dir = scratch::dir("zootr-write-other-game");
        let (config, mut runs, _) = two(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        let b = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        let installed = savefile::slot_file(&config.save_dir().unwrap(), 0);
        let lent = savefile::slot_file(&runs.save_now(&config, &a).unwrap(), 0);
        // Its own copy, which the game's save is copied over once it quits.
        let kept = savefile::slot_file(&save(&runs, &a), 0);
        for path in [&installed, &lent, &kept] {
            assert_eq!(refused(&runs, &config, path, "FakeOther"), None);
            assert_eq!(refused(&runs, &config, path, "FakeTarget").as_deref(), UP);
        }
        // No game has the folder of a run that isn't lent.
        let unlent = savefile::slot_file(&runs.save_now(&config, &b).unwrap(), 0);
        assert_eq!(refused(&runs, &config, &unlent, "FakeTarget"), None);
    }

    #[test]
    fn a_runs_own_folder_is_refused_while_the_game_that_takes_it_runs() {
        use crate::playthroughs::swap::tests::new;
        let dir = scratch::dir("zootr-write-own-folder");
        let (mut config, mut runs, _) = two(&dir);
        config.targets[0].env = vec!["SAVES={save}".into()];
        let a = new(&mut runs, &config, "FakeTarget");
        let own = savefile::slot_file(&runs.save_now(&config, &a).unwrap(), 0);
        assert_eq!(refused(&runs, &config, &own, "FakeOther"), None);
        assert_eq!(refused(&runs, &config, &own, "FakeTarget").as_deref(), UP);
    }

    /// Moved or deleted, the run would no longer keep the folder its game
    /// has open from a write.
    #[test]
    fn a_run_stays_as_it_is_while_a_game_has_its_own_folder() {
        use crate::playthroughs::Edit;
        use crate::playthroughs::swap::tests::new;
        let dir = scratch::dir("zootr-write-moved");
        let (mut config, mut runs, _) = two(&dir);
        config.targets[0].env = vec!["SAVES={save}".into()];
        let mut history = History::load_from(dir.join("history")).unwrap();
        let a = new(&mut runs, &config, "FakeTarget");
        let edit = || Edit {
            target: "FakeOther",
            ..Default::default()
        };
        let up = |t: &Target| t.name == "FakeTarget";
        let moved = runs.update(&config, &a, edit(), up).map(drop);
        let deleted = runs.delete(&config, &a, &mut history, up);
        for refused in [moved, deleted] {
            let why = refused.unwrap_err().to_string();
            assert!(why.ends_with("is playing on FakeTarget: close the game first"));
        }
        assert!(runs.get(&a).is_ok_and(|run| run.target == "FakeTarget"));
        let other = |t: &Target| t.name == "FakeOther";
        runs.update(&config, &a, edit(), other).unwrap();
        assert_eq!(runs.get(&a).unwrap().target, "FakeOther");
    }

    /// A slot can itself be a link out of the game's folder.
    #[cfg(unix)]
    #[test]
    fn a_slot_kept_elsewhere_is_still_the_games() {
        let dir = scratch::dir("zootr-write-slot-link");
        let (config, runs, folder) = two(&dir);
        let slot = savefile::slot_file(&folder, 3);
        let kept = dir.join("kept.sav");
        std::fs::write(&kept, "").unwrap();
        std::fs::create_dir_all(slot.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&kept, &slot).unwrap();
        assert_eq!(refused(&runs, &config, &slot, "FakeTarget").as_deref(), UP);
    }

    /// One side names the folder by a link, the other as it is, at a slot
    /// the game hasn't made yet.
    #[cfg(unix)]
    #[test]
    fn a_save_folder_is_one_through_a_link_and_before_the_file_is_there() {
        let dir = scratch::dir("zootr-write-linked");
        let (mut config, runs, folder) = two(&dir);
        let link = dir.join("link");
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        let by_link = savefile::slot_file(&link, 3);
        assert_eq!(
            refused(&runs, &config, &by_link, "FakeTarget").as_deref(),
            UP
        );
        config.targets[0].save_dir = Some(link);
        let real = savefile::slot_file(&folder, 3);
        assert_eq!(refused(&runs, &config, &real, "FakeTarget").as_deref(), UP);
    }

    #[test]
    fn a_swap_folder_lent_to_a_run_holds_that_runs_save() {
        use crate::playthroughs::swap::tests::{lend, new, setup};
        let dir = scratch::dir("zootr-runs-lent-at");
        let (config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        assert!(runs.lent_at(&config, &folder).unwrap().is_none());
        lend(&mut runs, &config, &a).unwrap();
        let held = runs.lent_at(&config, &folder).unwrap().map(|r| &r.id);
        assert_eq!(held, Some(&a));
        assert_eq!(runs.save_now(&config, &a).unwrap(), folder);
        assert!(
            runs.lent_at(&config, &dir).unwrap().is_none(),
            "another folder"
        );
        // Its target plays from another folder now, which holds no run's.
        let mut moved = config.clone();
        moved.targets[0].save_dir = Some(dir.join("moved"));
        let at = runs.lent_at(&moved, &dir.join("moved")).unwrap();
        assert!(at.is_none());
        assert!(runs.lent_running(&moved, |_| true).unwrap().is_empty());
    }
}
