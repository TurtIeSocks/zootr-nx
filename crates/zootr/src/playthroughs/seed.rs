//! A run's seed: what a new one builds with, the save a reroll wipes, and
//! the seed it has in new colors and audio.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail, ensure};

use super::{Kind, Runs, State, carry, find};
use crate::config::Config;
use crate::generate::Extras;
use crate::history::History;
use crate::settings::Settings;

/// The folder a reroll moves a run's save to, in the run's folder.
const WIPED: &str = "save-wiped";

/// What a run's seed builds with.
#[derive(Debug)]
pub struct Build {
    pub seed: u64,
    pub settings: Settings,
    pub extras: Extras,
}

impl Runs {
    /// What run `id`'s next seed builds with: its draft, for its target's
    /// game version. A blank `seed` draws one. An Archipelago run's seed
    /// and settings are its file's. Refused once the run has started.
    pub fn to_generate(&self, config: &Config, id: &str, seed: Option<&str>) -> Result<Build> {
        let run = self.get(id)?;
        ensure!(
            run.state() != State::Started,
            "{} has started: reroll it for a new seed",
            run.name
        );
        let target = find(config, &run.target)?;
        let draft = &run.draft;
        let extras = Extras {
            release: target.release,
            ..draft.extras()
        };
        let (seed, settings, extras) = match &run.kind {
            Kind::Standard => (number(seed)?, draft.settings.clone(), extras),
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
        })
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

    /// Wipes run `id`'s save for a reroll: it moves to `save-wiped` in the
    /// run's folder, in place of the last reroll's, and a fresh save keeps
    /// only the options and account. The run is no longer started.
    /// Refused while its target's game runs, and for an Archipelago run,
    /// whose seed is the multiworld's.
    pub fn wipe(&mut self, config: &Config, id: &str) -> Result<()> {
        let run = self.get(id)?.clone();
        ensure!(
            run.kind == Kind::Standard,
            "{}'s seed is its Archipelago file's: make a new run for another",
            run.name
        );
        let target = find(config, &run.target)?;
        ensure!(
            !target.running(),
            "Close the game first: {} is running",
            target.name
        );
        let save = self.save_dir(&run);
        let wiped = self.folder(&run)?.join(WIPED);
        replace(&save, &wiped)?;
        std::fs::create_dir_all(&save).with_context(|| format!("making {}", save.display()))?;
        carry(&wiped, &save)?;
        self.get_mut(id)?.started = None;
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
        };
        Ok((entry.id, build))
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
        Some(s) if crate::share::is_code(s) => {
            bail!("A run builds with its own settings: give it a seed number")
        }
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
        assert!(runs.to_generate(&config, &id, Some("five")).is_err());
        runs.get_mut(&id).unwrap().seed = Some("1".into());
        runs.to_generate(&config, &id, None).unwrap();
        runs.get_mut(&id).unwrap().started = Some(1);
        let err = runs.to_generate(&config, &id, None).unwrap_err();
        assert!(err.to_string().contains("reroll"), "{err}");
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

    #[test]
    fn a_reroll_moves_the_save_to_save_wiped_and_keeps_only_the_last() {
        let dir = scratch::dir("zootr-runs-reroll");
        let saves = dir.join("target-saves");
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("option.sav"), "options").unwrap();
        let config = config(Some(&saves));
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let run = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .clone();
        let (save, wiped) = (runs.save_dir(&run), runs.folder(&run).unwrap().join(WIPED));
        let slot = |at: &Path, text| {
            std::fs::create_dir_all(at.join("slot_00")).unwrap();
            std::fs::write(at.join("slot_00/progress.sav"), text).unwrap();
        };
        let read = |at: &Path| std::fs::read_to_string(at.join("slot_00/progress.sav"));
        slot(&save, "first");
        runs.get_mut(&run.id).unwrap().seed = Some("1".into());
        runs.get_mut(&run.id).unwrap().started = Some(1);
        runs.wipe(&config, &run.id).unwrap();
        assert_eq!(read(&wiped).unwrap(), "first");
        assert!(read(&save).is_err(), "a fresh save");
        let options = std::fs::read_to_string(save.join("option.sav")).unwrap();
        assert_eq!(options, "options", "the options carry over");
        assert_eq!(runs.get(&run.id).unwrap().state(), State::Ready);
        slot(&save, "second");
        runs.wipe(&config, &run.id).unwrap();
        assert_eq!(read(&wiped).unwrap(), "second", "the last one only");
        assert!(!wiped.with_extension("old").exists());
        runs.get_mut(&run.id).unwrap().kind = Kind::Ap {
            file: "/fake/seed.apznx".into(),
        };
        slot(&save, "third");
        assert!(runs.wipe(&config, &run.id).is_err());
        assert_eq!(read(&save).unwrap(), "third", "an Archipelago run's stays");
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
