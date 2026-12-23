//! A seed being generated: its steps sent to the window as they go, its
//! Stop, and its log for Copy log.

use std::path::Path;
use std::sync::Mutex;

use anyhow::Context;
use tauri::State;
use tauri::ipc::Channel;
use zootr::config::{Config, Target};
use zootr::generate::{self, About, Extras, Report};
use zootr::history::History;
use zootr::install;
use zootr::progress::{self, Run, StepEvent, Stopper};
use zootr::settings::Settings;

/// The run going now, to stop.
#[derive(Default)]
pub(crate) struct Generating {
    stop: Mutex<Option<Stopper>>,
}

/// Where [`Generating::build`] puts a seed.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Place {
    /// Nowhere: built for the history alone.
    Nowhere,
    /// On the targets.
    Install,
    /// On the targets, unless they hold an install of this very seed that
    /// Continue keeps ([`generate::keeps`]): `test` for a test run's,
    /// which keeps any build of its seed.
    Reinstall { test: bool },
}

impl Generating {
    /// Build a seed, each step sent to `steps`, and write it where `place`
    /// says: onto every target, or a run's ([`onto`]) when `run` names its
    /// target, the generate log then in the run's logs folder it names.
    /// With `frozen`, which loads the seed's stored report, it's built from
    /// that with every placement pinned ([`generate::frozen`]). The report
    /// loads only once a build is due: a reinstall that keeps the targets'
    /// install never reads it, so an unreadable report can't block it. A stop that took the
    /// mod off leaves History with nothing installed. `None` when a
    /// reinstall found the targets holding the seed already, nothing built.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build(
        &self,
        steps: Channel<StepEvent>,
        seed: u64,
        settings: &Settings,
        extras: &Extras,
        frozen: Option<&(dyn Fn() -> anyhow::Result<Report> + Sync)>,
        place: Place,
        run: Option<(&str, &Path)>,
    ) -> anyhow::Result<Option<Report>> {
        let (target, logs) = run.unzip();
        let config = Config::load()?;
        let game = config.game.as_ref().context("Set the game dump first")?;
        let targets = &onto(&config.targets, target)?;
        // The tab is this machine's setting: every build takes the current
        // one, whatever a share code, an AP file or History says. A run's
        // comes with its draft.
        let extras = &Extras {
            no_randomizer_tab: match target {
                None => config.draft.no_randomizer_tab,
                Some(_) => extras.no_randomizer_tab,
            },
            ..extras.clone()
        };
        let install = place != Place::Nowhere;
        let steps = Self::run(steps);
        let steps = match logs {
            Some(dir) => steps.logging_in(dir),
            None => steps,
        };
        let about = About {
            seed,
            settings,
            extras,
            game,
            folders: if install {
                install::folders(targets)
            } else {
                Vec::new()
            },
        };
        let run = about.log(steps);
        let report = self.stoppable(&run, || {
            progress::caught(|| {
                let (romfs, release) = config.seed_romfs(game, extras.release, &run)?;
                let key = generate::seed_key(seed, settings, extras);
                if let Place::Reinstall { test } = place {
                    let stamp = generate::seed_stamp(seed, settings, extras);
                    if install::refresh(targets, release, &stamp, test, &run)? {
                        return Ok(None);
                    }
                }
                let frozen = frozen.map(|load| load()).transpose()?;
                let write = |d: &std::path::Path| match &frozen {
                    Some(report) => {
                        generate::frozen(&romfs, d, seed, settings, extras, report, &run)
                    }
                    None => generate::generate(&romfs, d, seed, settings, extras, &run),
                };
                match install {
                    true => install::install_stamped(targets, release, &run, Some(&key), write),
                    false => generate::throwaway(write),
                }
                .map(Some)
            })
        });
        if let Ok(built) = &report {
            let what = match (install, built) {
                (true, None) => "already installed",
                (true, Some(_)) => "installed",
                (false, _) => "generated",
            };
            let share = zootr::share::encode(seed, settings, extras);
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

    /// Rebuild the target named `name`, its output sent to `steps`. A stop
    /// kills the rebuild.
    pub(crate) fn rebuild(&self, steps: Channel<StepEvent>, name: &str) -> anyhow::Result<()> {
        let config = Config::load()?;
        let target = (config.targets.iter())
            .find(|t| t.name == name)
            .with_context(|| format!("No target named {name}"))?;
        let run = Self::run(steps);
        self.stoppable(&run, || {
            zootr::build::rebuild(target, config.game.as_deref(), &run).map(drop)
        })
    }

    /// A run whose every step goes to `steps`.
    fn run(steps: Channel<StepEvent>) -> Run {
        Run::silent().with(move |e| {
            let _ = steps.send(e.clone());
        })
    }

    /// Do `work` as `run`, which Stop Generate stops until it ends.
    fn stoppable<T>(
        &self,
        run: &Run,
        work: impl FnOnce() -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        *self.stop.lock().unwrap() = Some(run.stopper());
        let done = work();
        run.end(&done);
        *self.stop.lock().unwrap() = None;
        done
    }
}

/// The targets a build writes to: every one, or the target named `run`
/// and those sharing its mod folder, which read the same files.
fn onto(targets: &[Target], run: Option<&str>) -> anyhow::Result<Vec<Target>> {
    let Some(name) = run else {
        return Ok(targets.to_vec());
    };
    let target = (targets.iter())
        .find(|t| t.name == name)
        .with_context(|| format!("No target named {name}"))?;
    let shared = targets.iter().filter(|t| t.mod_dir == target.mod_dir);
    Ok(shared.cloned().collect())
}

/// Stop the seed being generated, or the game being rebuilt, at its next
/// checkpoint.
#[tauri::command]
#[specta::specta]
pub(crate) fn stop_generate(generating: State<Generating>) {
    if let Some(stop) = &*generating.stop.lock().unwrap() {
        stop.stop();
    }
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
        let targets = [
            target("FakeA", "/fake/one"),
            target("FakeB", "/fake/two"),
            target("FakeC", "/fake/one"),
        ];
        let names = |run| -> Vec<String> {
            onto(&targets, run)
                .unwrap()
                .into_iter()
                .map(|t| t.name)
                .collect()
        };
        assert_eq!(names(None), ["FakeA", "FakeB", "FakeC"], "every target");
        assert_eq!(names(Some("FakeB")), ["FakeB"]);
        assert_eq!(names(Some("FakeA")), ["FakeA", "FakeC"], "one folder");
        assert!(onto(&targets, Some("FakeGone")).is_err());
    }
}
