//! Builds one seed onto the targets as the app does: a kept one too, from
//! its stored report, and left alone when the targets hold it already.

use std::path::Path;

use anyhow::{Context, Result};

use super::place::building;
use super::{folders, install_stamped, refresh};
use crate::config::{Config, Target};
use crate::history::History;
use zootr_game::progress::{self, Run};
use zootr_ids::settings::Settings;
use zootr_seed::generate::{self, About, Extras, Report};

/// Where [`Job::build`] puts a seed.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    /// Nowhere: built for the history alone.
    Nowhere,
    /// On the targets.
    Install,
    /// On the targets, unless they hold an install of this very seed that
    /// Continue keeps ([`generate::keeps`]): `test` for a test run's,
    /// which keeps any build of its seed.
    Reinstall { test: bool },
}

/// A seed to build, and where to put it.
pub struct Job<'a> {
    pub seed: u64,
    pub settings: &'a Settings,
    pub extras: &'a Extras,
    /// Loads the seed's stored report: it's built from that with every
    /// placement pinned ([`generate::frozen`]). The report loads only once
    /// a build is due: a reinstall that keeps the targets' install never
    /// reads it, so an unreadable report can't block it.
    pub frozen: Option<&'a dyn Fn() -> Result<Report>>,
    pub place: Place,
    /// The name of a run's target, which it goes onto ([`onto`]) instead
    /// of every one, and the run's logs folder, which gets the log.
    pub run: Option<(&'a str, &'a Path)>,
}

impl Job<'_> {
    /// Builds the seed as `run`. A stop that took the mod off leaves
    /// History with nothing installed. `None` when a reinstall found the
    /// targets holding the seed already, nothing built.
    pub fn build(&self, run: Run) -> Result<Option<Report>> {
        let (seed, settings, place) = (self.seed, self.settings, self.place);
        let (target, logs) = self.run.unzip();
        let config = Config::load()?;
        let game = config.game.as_ref().context("Set the game dump first")?;
        let targets = &onto(&config, target)?;
        // The tab is this machine's setting: every build takes the current
        // one, whatever a share code, an AP file or History says. A run's
        // comes with its draft.
        let extras = &Extras {
            no_randomizer_tab: match target {
                None => config.draft.no_randomizer_tab,
                Some(_) => self.extras.no_randomizer_tab,
            },
            ..self.extras.clone()
        };
        let install = place != Place::Nowhere;
        let run = match logs {
            Some(dir) => run.logging_in(dir),
            None => run,
        };
        let about = About {
            seed,
            settings,
            extras,
            game,
            folders: match install {
                true => folders(targets),
                false => Vec::new(),
            },
        };
        let run = about.log(run);
        let report = building(&config, &about, &run, |romfs, release, key| {
            if let Place::Reinstall { test } = place {
                let stamp = generate::seed_stamp(seed, settings, extras);
                if refresh(targets, release, &stamp, test, &run)? {
                    return Ok(None);
                }
            }
            let frozen = self.frozen.map(|load| load()).transpose()?;
            let write = |d: &Path| match &frozen {
                Some(report) => generate::frozen(romfs, d, seed, settings, extras, report, &run),
                None => generate::generate(romfs, d, seed, settings, extras, &run),
            };
            match install {
                true => install_stamped(targets, release, &run, Some(key), write),
                false => generate::throwaway(write),
            }
            .map(Some)
        });
        if let Ok(built) = &report {
            let what = match (install, built) {
                (true, None) => "already installed",
                (true, Some(_)) => "installed",
                (false, _) => "generated",
            };
            let share = zootr_seed::share::encode(seed, settings, extras);
            let log = (run.log()).map_or_else(String::new, |l| format!(", log {}", l.display()));
            log::info!("Seed {seed} {what} (share {share}){log}");
        }
        if let Err(e) = &report
            && progress::took_off(e)
            && let Err(e) = History::edit(|history| {
                history.install(None);
                Ok(())
            })
        {
            log::warn!("Couldn't clear the installed seed: {e:#}");
        }
        report
    }
}

/// The targets a build writes to: every one, or the target named `run`
/// and those sharing its mod folder, which read the same files.
fn onto(config: &Config, run: Option<&str>) -> Result<Vec<Target>> {
    let Some(name) = run else {
        return Ok(config.targets.clone());
    };
    let target = config.named(name)?;
    let shared = (config.targets.iter()).filter(|t| t.mod_dir == target.mod_dir);
    Ok(shared.cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_installs_onto_its_target_and_those_sharing_its_folder() {
        let target = |name: &str, mod_dir: &str| -> Target {
            let json = serde_json::json!({"name": name, "app": "/nowhere", "mod_dir": mod_dir});
            serde_json::from_value(json).unwrap()
        };
        let config = Config {
            targets: vec![
                target("FakeA", "/fake/one"),
                target("FakeB", "/fake/two"),
                target("FakeC", "/fake/one"),
            ],
            ..Default::default()
        };
        let names = |run| -> Vec<String> {
            onto(&config, run)
                .unwrap()
                .into_iter()
                .map(|t| t.name)
                .collect()
        };
        assert_eq!(names(None), ["FakeA", "FakeB", "FakeC"], "every target");
        assert_eq!(names(Some("FakeB")), ["FakeB"]);
        assert_eq!(names(Some("FakeA")), ["FakeA", "FakeC"], "one folder");
        assert!(onto(&config, Some("FakeGone")).is_err());
    }
}
