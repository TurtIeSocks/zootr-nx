//! A run's seed: what a new one builds with, the save a seed change
//! wipes, and the seed it has in new colors and audio.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail, ensure};

use super::snapshots::Why;
use super::{CARRIED, Kind, Playthrough, Runs, State, find};
use crate::config::{Config, Target};
use crate::history::History;
use crate::kept;
use zootr_ids::settings::Settings;
use zootr_seed::generate::Extras;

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
            Kind::Standard => match seed
                .map(str::trim)
                .filter(|s| zootr_seed::share::is_code(s))
            {
                Some(code) => {
                    let code = zootr_seed::share::decode(code)?;
                    shared = true;
                    let extras = Extras {
                        release: extras.release,
                        overlays: extras.overlays,
                        music_folders: extras.music_folders,
                        n64_rom: extras.n64_rom,
                        no_randomizer_tab: extras.no_randomizer_tab,
                        ..code.extras
                    };
                    let seed = code.seed.unwrap_or_else(zootr_game::rng::time_seed);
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
                let ap = zootr_ap::ApSeed::read(file)?;
                // The file's placements stand in for the plando.
                let extras = Extras {
                    place: Default::default(),
                    exclude: Default::default(),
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
            run.draft.exclude = build.extras.exclude.clone();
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
    /// `seed`, is built: the save is snapshotted, the run points at the new
    /// seed, no longer started, then the save is emptied but for the
    /// options and account ([`Runs::wipe_save`]). Refused while its
    /// target's game runs, and for an Archipelago run, whose seed is the
    /// multiworld's.
    pub fn rerolled(
        &mut self,
        config: &Config,
        id: &str,
        seed: u32,
        history: &mut History,
    ) -> Result<()> {
        rerolls(config, self.get(id)?)?;
        // The snapshot first: a reroll that can't take one changes nothing.
        self.snapshot_unpruned(config, id, Why::Seed)?;
        let run = self.get_mut(id)?;
        (run.started, run.launches) = (None, 0);
        self.generated(id, seed, history)?;
        self.empty_save(config, id)
    }

    /// Wipes run `id`'s save for a new seed: a snapshot of it first, which
    /// a failure to take stops the wipe at, then its save folder emptied
    /// but for the options and account, as a new run's, wherever it is
    /// ([`Runs::rewrite_save`]). Refused while a game using its save
    /// folder runs.
    pub fn wipe_save(&mut self, config: &Config, id: &str) -> Result<()> {
        let target = find(config, &self.get(id)?.target)?;
        if let Some(busy) = super::swap::busy(config, target, &Target::running) {
            bail!("Close the game first: {} is running", busy.name);
        }
        self.snapshot_unpruned(config, id, Why::Seed)?;
        self.empty_save(config, id)
    }

    /// Empties run `id`'s save folder but for the options and account, then
    /// prunes its snapshots.
    fn empty_save(&mut self, config: &Config, id: &str) -> Result<()> {
        self.rewrite_save(config, id, |runs| empty(&runs.save_dir(runs.get(id)?)))?;
        self.prune_snapshots(id);
        Ok(())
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

/// Empties the save folder `save` of its save but the [`CARRIED`] files:
/// its slots and other `.sav` files go, and what isn't a save stays.
fn empty(save: &Path) -> Result<()> {
    std::fs::create_dir_all(save).with_context(|| format!("making {}", save.display()))?;
    let entries = std::fs::read_dir(save).with_context(|| format!("reading {}", save.display()))?;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let dir = entry.file_type()?.is_dir();
        if !kept::is_save(&name, dir) || CARRIED.contains(&name.as_str()) {
            continue;
        }
        let path = entry.path();
        match dir {
            true => std::fs::remove_dir_all(&path),
            false => std::fs::remove_file(&path),
        }
        .with_context(|| format!("removing {}", path.display()))?;
    }
    Ok(())
}

/// `text` as a seed number, a new one when blank.
fn number(text: Option<&str>) -> Result<u64> {
    match text.map(str::trim) {
        None | Some("") => Ok(zootr_game::rng::time_seed()),
        Some(s) => s.parse().map_err(|_| anyhow!("A seed is a whole number")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Draft;
    use crate::config::tests::target;
    use zootr_game::game::Release;
    use zootr_ids::settings::Setting;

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
            settings: Settings::from([(Setting::Chests, true.into())]),
            no_randomizer_tab: true,
            ..Default::default()
        };
        runs.save_draft(&id, draft.clone()).unwrap();
        let build = runs.to_generate(&config, &id, Some(" 5 ")).unwrap();
        assert_eq!((build.seed, &build.settings), (5, &draft.settings));
        assert_eq!(build.extras.release, Some(Release::V111), "its target's");
        assert!(build.extras.no_randomizer_tab, "its draft's tab");
        assert!(runs.to_generate(&config, &id, Some("ZR2-AAAA")).is_err());
        let code = zootr_seed::share::encode(7, &draft.settings, &Default::default());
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
            settings: Settings::from([(Setting::Chests, false.into())]),
            no_randomizer_tab: true,
            ..Default::default()
        };
        runs.save_draft(&id, draft.clone()).unwrap();
        let shared = Settings::from([(Setting::Chests, true.into())]);
        let extras = Extras {
            place: [(7, "FakeItem".to_string())].into(),
            ..Default::default()
        };
        let code = zootr_seed::share::encode(31, &shared, &extras);
        let build = runs.to_generate(&config, &id, Some(&code)).unwrap();
        assert_eq!((build.seed, &build.settings), (31, &shared));
        assert_eq!(build.extras.place, extras.place, "its plando");
        assert!(build.extras.no_randomizer_tab, "this machine's tab");
        assert_eq!(build.extras.release, Some(Release::V111), "its target's");
        assert!(build.shared);
        let build = runs.to_generate(&config, &id, Some("31")).unwrap();
        assert_eq!((build.seed, &build.settings), (31, &draft.settings));
        assert!(!build.shared, "a number keeps the draft");
        let code = zootr_seed::share::encode_settings(&shared, &Default::default());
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
        let shared = Settings::from([(Setting::Chests, true.into())]);
        let code = zootr_seed::share::encode(12, &shared, &Default::default());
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
            let report = zootr_seed::generate::fixture::report(n);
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
        let report = zootr_seed::generate::fixture::report(n);
        (history.add(
            Default::default(),
            Default::default(),
            Default::default(),
            report,
        ))
        .id
    }

    /// The slot text of run `id`'s snapshots, newest first.
    fn snapshots(runs: &Runs, id: &str) -> Vec<String> {
        (runs.snapshots(id).unwrap().iter())
            .map(|s| read(&runs.snapshot_dir(id, &s.name).unwrap()).unwrap())
            .collect()
    }

    #[test]
    fn a_reroll_snapshots_the_save_then_empties_it_but_the_options() {
        let dir = scratch::dir("zootr-runs-reroll");
        let (config, mut runs, mut history, id) = started(&dir);
        let run = runs.get(&id).unwrap().clone();
        let save = runs.save_dir(&run);
        std::fs::write(save.join("account.sav"), "account").unwrap();
        std::fs::write(save.join("notes.txt"), "not a save").unwrap();
        runs.get_mut(&id).unwrap().launches = 3;
        let two = entry(&mut history, 2);
        reroll(&mut runs, &config, &id, &mut history, Ok(two)).unwrap();
        assert_eq!(snapshots(&runs, &id), ["played"]);
        assert!(read(&save).is_err(), "a fresh save");
        let kept = |name: &str| std::fs::read_to_string(save.join(name)).ok();
        assert_eq!(kept("option.sav").as_deref(), Some("options"));
        assert_eq!(kept("account.sav").as_deref(), Some("account"));
        assert_eq!(kept("notes.txt").as_deref(), Some("not a save"));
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
        assert_eq!(snapshots(&runs, &id), ["second", "played"], "both kept");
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
    fn a_reroll_that_cant_snapshot_the_save_changes_nothing() {
        let dir = scratch::dir("zootr-runs-reroll-blocked");
        let (config, mut runs, mut history, id) = started(&dir);
        let before = runs.get(&id).unwrap().clone();
        let folder = runs.folder(&before).unwrap();
        std::fs::write(folder.join("snapshots"), "in the way").unwrap();
        let two = entry(&mut history, 2);
        let err = runs.rerolled(&config, &id, two, &mut history).unwrap_err();
        assert!(format!("{err:#}").contains("Couldn't snapshot"), "{err:#}");
        assert_eq!(runs.get(&id).unwrap(), &before);
        assert_eq!(read(&runs.save_dir(&before)).unwrap(), "played");
        assert!(history.get(1).is_ok(), "its seed stays");
        std::fs::remove_file(folder.join("snapshots")).unwrap();
        runs.wipe_save(&config, &id).unwrap();
        assert_eq!(snapshots(&runs, &id), ["played"]);
        assert!(read(&runs.save_dir(&before)).is_err(), "wiped");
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
        assert!(runs.snapshots(&id).unwrap().is_empty(), "nothing wiped");
        assert!(history.get(1).is_ok(), "its seed stays");
    }

    #[test]
    fn a_restyle_takes_the_drafts_looks_and_leaves_the_seeds_settings() {
        let dir = scratch::dir("zootr-runs-restyle");
        let config = config(None);
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let mut history = History::load_from(dir.join("history")).unwrap();
        let settings = Settings::from([(Setting::Chests, true.into())]);
        let extras = Extras {
            place: [(7, "FakeItem".to_string())].into(),
            overlays: vec!["/fake/mod".into()],
            ..Default::default()
        };
        let report = zootr_seed::generate::fixture::report(9);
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
            zootr_cosmetics::colors::Pick::Mode(zootr_cosmetics::colors::Mode::Random),
        )]
        .into();
        run.draft.settings = Settings::from([(Setting::Chests, false.into())]);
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
