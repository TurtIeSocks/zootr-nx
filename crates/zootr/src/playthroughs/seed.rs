//! A run's seed: what a new one builds with, the save a reroll wipes, and
//! the seed it has in new colors and audio.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail, ensure};

use super::{Kind, Playthrough, Runs, State, carry, find};
use crate::config::{Config, Target};
use crate::generate::Extras;
use crate::history::History;
use crate::settings::Settings;

/// The folder a reroll moves a run's save to, in the run's folder.
pub(super) const WIPED: &str = "save-wiped";

/// What a run's seed builds with.
#[derive(Debug, Clone)]
pub struct Build {
    pub seed: u64,
    pub settings: Settings,
    pub extras: Extras,
    /// The settings and plando came from a share code, not the run's
    /// draft: [`Runs::adopt`] puts them in the draft once it's built.
    pub shared: bool,
}

impl Runs {
    /// What run `id`'s next seed builds with ([`Runs::build`]). Refused
    /// once the run has started.
    pub fn to_generate(&self, config: &Config, id: &str, seed: Option<&str>) -> Result<Build> {
        let run = self.get(id)?;
        ensure!(
            run.state() != State::Started,
            "{} has started: reroll it for a new seed",
            run.name
        );
        self.build(config, run, seed)
    }

    /// What a reroll of run `id` builds with: a new seed, or `seed` (a
    /// number or a share code, as [`Runs::to_generate`] reads it), from
    /// the same draft. Changes nothing: the save is wiped only once that
    /// seed is built ([`Runs::rerolled`]). Refused as [`Runs::rerolled`]
    /// is.
    pub fn to_reroll(&self, config: &Config, id: &str, seed: Option<&str>) -> Result<Build> {
        let run = self.get(id)?;
        rerolls(config, run)?;
        self.build(config, run, seed)
    }

    /// What `run`'s next seed builds with: its draft, for its target's
    /// game version. A blank `seed` draws one. A share code brings its
    /// seed, if it names one, its settings and its plando; the draft's
    /// mods and tab stay. An Archipelago run's seed and settings are its
    /// file's.
    fn build(&self, config: &Config, run: &Playthrough, seed: Option<&str>) -> Result<Build> {
        let target = find(config, &run.target)?;
        let draft = &run.draft;
        let extras = Extras {
            release: target.release,
            ..draft.extras()
        };
        let mut shared = false;
        let (seed, settings, extras) = match &run.kind {
            Kind::Standard => match seed.map(str::trim).filter(|s| crate::share::is_code(s)) {
                Some(code) => {
                    let code = crate::share::decode(code)?;
                    shared = true;
                    let extras = Extras {
                        release: extras.release,
                        overlays: extras.overlays,
                        no_randomizer_tab: extras.no_randomizer_tab,
                        ..code.extras
                    };
                    let seed = code.seed.unwrap_or_else(crate::generate::time_seed);
                    (seed, code.settings, extras)
                }
                None => (number(seed)?, draft.settings.clone(), extras),
            },
            Kind::Ap { file } => {
                ensure!(
                    !file.as_os_str().is_empty(),
                    "{}'s Archipelago file wasn't kept: make a new run from it",
                    run.name
                );
                let ap = crate::ap::ApSeed::read(file)?;
                // The file's placements stand in for the plando.
                let extras = Extras {
                    place: Default::default(),
                    ..extras
                };
                (
                    ap.seed,
                    ap.full_settings(),
                    Extras {
                        ap: Some(ap),
                        ..extras
                    },
                )
            }
        };
        let extras = extras.styled(draft.drafts(), seed)?;
        Ok(Build {
            seed,
            settings,
            extras,
            shared,
        })
    }

    /// Puts what a share code built with in run `id`'s draft, so the run's
    /// settings read as its seed's. A build from the draft changes
    /// nothing. Done once the seed is built, which a started run's
    /// [`Runs::save_draft`] wouldn't take.
    pub fn adopt(&mut self, id: &str, build: &Build) -> Result<()> {
        if build.shared {
            let run = self.get_mut(id)?;
            run.draft.settings = build.settings.clone();
            run.draft.place = build.extras.place.clone();
        }
        Ok(())
    }

    /// Points run `id` at its new seed, History entry `seed`, and forgets
    /// the one it had in `history` (which the caller saves) unless another
    /// run points at it.
    pub fn generated(&mut self, id: &str, seed: u32, history: &mut History) -> Result<()> {
        let run = self.get_mut(id)?;
        ensure!(
            run.state() != State::Started,
            "{} has started: reroll it for a new seed",
            run.name
        );
        let old = run.seed_id();
        run.seed = Some(seed.to_string());
        match old.filter(|&old| old != seed) {
            Some(old) => self.forget_seed(old, history),
            None => Ok(()),
        }
    }

    /// Finishes a reroll of run `id` once its new seed, History entry
    /// `seed`, is built: the save moves to `save-wiped` in the run's
    /// folder, in place of the last reroll's, a fresh save keeps only the
    /// options and account, and the run points at the new seed, no longer
    /// started. A save on loan in a target's folder is wiped there too
    /// ([`Runs::rewrite_save`]). Refused while its target's game runs, and for an
    /// Archipelago run, whose seed is the multiworld's.
    pub fn rerolled(
        &mut self,
        config: &Config,
        id: &str,
        seed: u32,
        history: &mut History,
    ) -> Result<()> {
        rerolls(config, self.get(id)?)?;
        // The new seed first: a reroll refused there wipes nothing.
        let run = self.get_mut(id)?;
        (run.started, run.launches) = (None, 0);
        self.generated(id, seed, history)?;
        self.rewrite_save(config, id, |runs| {
            let run = runs.get(id)?;
            let (save, wiped) = (runs.save_dir(run), runs.folder(run)?.join(WIPED));
            replace(&save, &wiped)?;
            std::fs::create_dir_all(&save).with_context(|| format!("making {}", save.display()))?;
            carry(&wiped, &save)
        })
    }

    /// What run `id`'s seed builds with in the colors and audio of its
    /// draft, with that seed's History id. Everything else is the seed's
    /// own: its settings, plando and mods.
    pub fn to_restyle(&self, id: &str, history: &History) -> Result<(u32, Build)> {
        let run = self.get(id)?;
        let entry = (run.seed_id())
            .with_context(|| format!("{} has no seed yet", run.name))
            .and_then(|seed| history.get(seed))?;
        let seed = entry.brief.seed;
        let extras = entry.extras.clone().styled(run.draft.drafts(), seed)?;
        let build = Build {
            seed,
            settings: entry.settings.clone(),
            extras,
            shared: false,
        };
        Ok((entry.id, build))
    }
}

/// Refuses a reroll of `run`: an Archipelago run's, or one whose target's
/// game runs, or the game of a target sharing its save folder.
fn rerolls(config: &Config, run: &Playthrough) -> Result<()> {
    ensure!(
        run.kind == Kind::Standard,
        "{}'s seed is its Archipelago file's: make a new run for another",
        run.name
    );
    let target = find(config, &run.target)?;
    match super::swap::busy(config, target, &Target::running) {
        Some(busy) => bail!("Close the game first: {} is running", busy.name),
        None => Ok(()),
    }
}

/// Moves the folder `from` to `to`, in place of what `to` held. `to` is
/// set aside first and put back when the move fails. Nothing to move
/// leaves `to` as it was.
fn replace(from: &Path, to: &Path) -> Result<()> {
    if !from.exists() {
        return Ok(());
    }
    let aside = to.with_extension("old");
    gone(&aside)?;
    let had = to.exists();
    if had {
        std::fs::rename(to, &aside).with_context(|| format!("moving {}", to.display()))?;
    }
    if let Err(e) = std::fs::rename(from, to) {
        if had {
            std::fs::rename(&aside, to).ok();
        }
        return Err(e).with_context(|| format!("moving {} to {}", from.display(), to.display()));
    }
    gone(&aside)
}

/// Removes the folder `dir`, done when it's not there.
fn gone(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", dir.display()))
        }
        _ => Ok(()),
    }
}

/// `text` as a seed number, a new one when blank.
fn number(text: Option<&str>) -> Result<u64> {
    match text.map(str::trim) {
        None | Some("") => Ok(crate::generate::time_seed()),
        Some(s) => s.parse().map_err(|_| anyhow!("A seed is a whole number")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Draft;
    use crate::config::tests::target;
    use crate::game::Release;

    /// One target, `FakeTarget` on 1.1.1, its save folder `saves`.
    fn config(saves: Option<&Path>) -> Config {
        Config {
            targets: vec![crate::config::Target {
                release: Some(Release::V111),
                ..target("FakeTarget", saves.and_then(Path::to_str))
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_run_generates_from_its_draft_until_it_has_started() {
        let dir = scratch::dir("zootr-runs-generate");
        let config = config(None);
        let mut runs = Runs::empty(&dir);
        let id = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        let draft = Draft {
            settings: Settings::from([("chests".into(), true.into())]),
            no_randomizer_tab: true,
            ..Default::default()
        };
        runs.save_draft(&id, draft.clone()).unwrap();
        let build = runs.to_generate(&config, &id, Some(" 5 ")).unwrap();
        assert_eq!((build.seed, &build.settings), (5, &draft.settings));
        assert_eq!(build.extras.release, Some(Release::V111), "its target's");
        assert!(build.extras.no_randomizer_tab, "its draft's tab");
        assert!(runs.to_generate(&config, &id, Some("ZR2-AAAA")).is_err());
        let code = crate::share::encode(7, &draft.settings, &Default::default());
        let build = runs.to_generate(&config, &id, Some(&code)).unwrap();
        assert_eq!(build.seed, 7, "a share code's seed");
        assert!(runs.to_generate(&config, &id, Some("five")).is_err());
        runs.get_mut(&id).unwrap().seed = Some("1".into());
        runs.to_generate(&config, &id, None).unwrap();
        runs.get_mut(&id).unwrap().started = Some(1);
        let err = runs.to_generate(&config, &id, None).unwrap_err();
        assert!(err.to_string().contains("reroll"), "{err}");
    }

    #[test]
    fn a_share_code_builds_with_its_seed_settings_and_plando_and_the_drafts_mods() {
        let dir = scratch::dir("zootr-runs-share");
        let config = config(None);
        let mut runs = Runs::empty(&dir);
        let id = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        let draft = Draft {
            settings: Settings::from([("chests".into(), false.into())]),
            no_randomizer_tab: true,
            ..Default::default()
        };
        runs.save_draft(&id, draft.clone()).unwrap();
        let shared = Settings::from([("chests".into(), true.into())]);
        let extras = Extras {
            place: [(7, "FakeItem".to_string())].into(),
            ..Default::default()
        };
        let code = crate::share::encode(31, &shared, &extras);
        let build = runs.to_generate(&config, &id, Some(&code)).unwrap();
        assert_eq!((build.seed, &build.settings), (31, &shared));
        assert_eq!(build.extras.place, extras.place, "its plando");
        assert!(build.extras.no_randomizer_tab, "this machine's tab");
        assert_eq!(build.extras.release, Some(Release::V111), "its target's");
        assert!(build.shared);
        let build = runs.to_generate(&config, &id, Some("31")).unwrap();
        assert_eq!((build.seed, &build.settings), (31, &draft.settings));
        assert!(!build.shared, "a number keeps the draft");
        let code = crate::share::encode_settings(&shared, &Default::default());
        let build = runs.to_generate(&config, &id, Some(&code)).unwrap();
        assert_eq!(&build.settings, &shared, "a code with no seed");
        assert!(build.shared);
        let drawn = runs.to_generate(&config, &id, Some(&code)).unwrap().seed;
        assert!(drawn > 0, "a new seed is drawn");
        runs.adopt(&id, &build).unwrap();
        let run = runs.get(&id).unwrap();
        assert_eq!(run.draft.settings, shared, "the run's draft follows");
        assert!(run.draft.no_randomizer_tab, "and keeps its other parts");
    }

    #[test]
    fn a_reroll_takes_a_number_a_share_code_or_draws() {
        let dir = scratch::dir("zootr-runs-reroll-seed");
        let (config, runs, _history, id) = started(&dir);
        assert_eq!(runs.to_reroll(&config, &id, Some(" 9 ")).unwrap().seed, 9);
        let shared = Settings::from([("chests".into(), true.into())]);
        let code = crate::share::encode(12, &shared, &Default::default());
        let build = runs.to_reroll(&config, &id, Some(&code)).unwrap();
        assert_eq!((build.seed, &build.settings), (12, &shared));
        assert!(runs.to_reroll(&config, &id, Some("nine")).is_err());
        assert!(runs.to_reroll(&config, &id, None).unwrap().seed > 0);
        assert!(runs.get(&id).unwrap().started.is_some(), "changes nothing");
    }

    #[test]
    fn a_new_seed_replaces_the_runs_last_unless_another_run_has_it() {
        let dir = scratch::dir("zootr-runs-generated");
        let config = config(None);
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let mut history = History::load_from(dir.join("history")).unwrap();
        let mut seed = |n| {
            let report = crate::history::tests::report(n);
            (history.add(
                Default::default(),
                Default::default(),
                Default::default(),
                report,
            ))
            .id
        };
        let (one, two, three) = (seed(1), seed(2), seed(3));
        let mut new = || {
            (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
                .unwrap()
                .id
                .clone()
        };
        let (a, b) = (new(), new());
        runs.generated(&a, one, &mut history).unwrap();
        runs.generated(&b, one, &mut history).unwrap();
        runs.generated(&a, two, &mut history).unwrap();
        assert!(history.get(one).is_ok(), "b still has it");
        runs.generated(&a, three, &mut history).unwrap();
        assert!(history.get(two).is_err(), "nothing has it");
        assert_eq!(runs.get(&a).unwrap().seed.as_deref(), Some("3"));
        runs.get_mut(&a).unwrap().started = Some(1);
        assert!(runs.generated(&a, two, &mut history).is_err());
    }

    /// A reroll as the app does it: what it builds with, then the build,
    /// whose History id is `built`, then the save wiped.
    fn reroll(
        runs: &mut Runs,
        config: &Config,
        id: &str,
        history: &mut History,
        built: Result<u32>,
    ) -> Result<()> {
        runs.to_reroll(config, id, None)?;
        runs.rerolled(config, id, built?, history)
    }

    /// A started run on a target whose save folder holds the options, its
    /// own save holding a slot that says `played`, its seed History's
    /// first entry.
    fn started(dir: &Path) -> (Config, Runs, History, String) {
        let saves = dir.join("target-saves");
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("option.sav"), "options").unwrap();
        let config = config(Some(&saves));
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let mut history = History::load_from(dir.join("history")).unwrap();
        let id = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        let seed = entry(&mut history, 1);
        slot(&runs.save_dir(runs.get(&id).unwrap()), "played");
        let run = runs.get_mut(&id).unwrap();
        (run.seed, run.started) = (Some(seed.to_string()), Some(1));
        (config, runs, history, id)
    }

    fn slot(at: &Path, text: &str) {
        std::fs::create_dir_all(at.join("slot_00")).unwrap();
        std::fs::write(at.join("slot_00/progress.sav"), text).unwrap();
    }

    fn read(at: &Path) -> std::io::Result<String> {
        std::fs::read_to_string(at.join("slot_00/progress.sav"))
    }

    /// A History entry for seed `n`.
    fn entry(history: &mut History, n: u64) -> u32 {
        let report = crate::history::tests::report(n);
        (history.add(
            Default::default(),
            Default::default(),
            Default::default(),
            report,
        ))
        .id
    }

    #[test]
    fn a_reroll_moves_the_save_to_save_wiped_and_keeps_only_the_last() {
        let dir = scratch::dir("zootr-runs-reroll");
        let (config, mut runs, mut history, id) = started(&dir);
        let run = runs.get(&id).unwrap().clone();
        let (save, wiped) = (runs.save_dir(&run), runs.folder(&run).unwrap().join(WIPED));
        runs.get_mut(&id).unwrap().launches = 3;
        let two = entry(&mut history, 2);
        reroll(&mut runs, &config, &id, &mut history, Ok(two)).unwrap();
        assert_eq!(read(&wiped).unwrap(), "played");
        assert!(read(&save).is_err(), "a fresh save");
        let options = std::fs::read_to_string(save.join("option.sav")).unwrap();
        assert_eq!(options, "options", "the options carry over");
        let run = runs.get(&id).unwrap();
        assert_eq!(
            (run.state(), run.seed.as_deref(), run.launches),
            (State::Ready, Some("2"), 0)
        );
        assert!(history.get(1).is_err(), "the old seed goes");
        slot(&save, "second");
        runs.get_mut(&id).unwrap().started = Some(2);
        let three = entry(&mut history, 3);
        reroll(&mut runs, &config, &id, &mut history, Ok(three)).unwrap();
        assert_eq!(read(&wiped).unwrap(), "second", "the last one only");
        assert!(!wiped.with_extension("old").exists());
        runs.get_mut(&id).unwrap().kind = Kind::Ap {
            file: "/fake/seed.apznx".into(),
        };
        slot(&save, "third");
        assert!(runs.to_reroll(&config, &id, None).is_err());
        let four = entry(&mut history, 4);
        assert!(runs.rerolled(&config, &id, four, &mut history).is_err());
        assert_eq!(read(&save).unwrap(), "third", "an Archipelago run's stays");
    }

    #[test]
    fn a_reroll_whose_build_fails_leaves_the_run_as_it_was() {
        let dir = scratch::dir("zootr-runs-reroll-fails");
        let (config, mut runs, mut history, id) = started(&dir);
        let before = runs.get(&id).unwrap().clone();
        let built = runs.to_reroll(&config, &id, None).unwrap();
        assert_eq!(
            built.settings, before.draft.settings,
            "a started run builds"
        );
        let failed = reroll(&mut runs, &config, &id, &mut history, Err(anyhow!("broke")));
        assert_eq!(failed.unwrap_err().to_string(), "broke");
        assert_eq!(runs.get(&id).unwrap(), &before);
        let save = runs.save_dir(&before);
        assert_eq!(read(&save).unwrap(), "played");
        assert!(!runs.folder(&before).unwrap().join(WIPED).exists());
        assert!(history.get(1).is_ok(), "its seed stays");
    }

    #[test]
    fn a_restyle_takes_the_drafts_looks_and_leaves_the_seeds_settings() {
        let dir = scratch::dir("zootr-runs-restyle");
        let config = config(None);
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let mut history = History::load_from(dir.join("history")).unwrap();
        let settings = Settings::from([("chests".into(), true.into())]);
        let extras = Extras {
            place: [(7, "FakeItem".to_string())].into(),
            overlays: vec!["/fake/mod".into()],
            ..Default::default()
        };
        let report = crate::history::tests::report(9);
        let seed = (history.add(settings.clone(), extras.clone(), Default::default(), report)).id;
        let id = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        assert!(runs.to_restyle(&id, &history).is_err(), "no seed yet");
        let run = runs.get_mut(&id).unwrap();
        run.seed = Some(seed.to_string());
        run.started = Some(1);
        run.draft.colors = [(
            "hair".to_string(),
            crate::colors::Pick::Mode(crate::colors::Mode::Random),
        )]
        .into();
        run.draft.settings = Settings::from([("chests".into(), false.into())]);
        let (entry, build) = runs.to_restyle(&id, &history).unwrap();
        assert_eq!((entry, build.seed), (seed, 9));
        assert_eq!(build.settings, settings, "the seed's settings");
        let kept = &history.get(seed).unwrap().extras;
        assert_eq!(build.extras.cosmetic_free(), kept.cosmetic_free());
        assert_eq!(build.extras.place, extras.place, "the seed's plando");
        assert_eq!(build.extras.overlays, extras.overlays, "the seed's mods");
        assert!(
            build.extras.colors.contains_key("hair"),
            "the draft's colors"
        );
    }
}
