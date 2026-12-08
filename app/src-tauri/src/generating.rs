//! A seed being generated: its steps sent to the window as they go, its
//! Stop, and its log for Copy log.

use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::Context;
use tauri::State;
use tauri::ipc::Channel;
use zootr::config::Config;
use zootr::generate::{self, Extras, Report};
use zootr::history::History;
use zootr::progress::{self, About, Run, StepEvent, Stopper};
use zootr::settings::Settings;

use crate::Res;

/// The run going now, to stop, and the last run's log.
#[derive(Default)]
pub(crate) struct Generating {
    stop: Mutex<Option<Stopper>>,
    log: Mutex<Option<PathBuf>>,
}

/// Where [`Generating::build`] puts a seed.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Place {
    /// Nowhere: built for the history alone.
    Nowhere,
    /// On every target.
    Install,
    /// On every target, unless they hold this very seed already.
    Reinstall,
}

impl Generating {
    /// Build a seed, each step sent to `steps`, and write it where `place`
    /// says. A stop that took the mod off leaves History with nothing
    /// installed. `None` when a reinstall found the targets holding the
    /// seed already, nothing built.
    pub(crate) fn build(
        &self,
        steps: Channel<StepEvent>,
        seed: u64,
        settings: &Settings,
        extras: &Extras,
        place: Place,
    ) -> anyhow::Result<Option<Report>> {
        *self.log.lock().unwrap() = None;
        let config = Config::load()?;
        let game = config.game.as_ref().context("Set the game dump first")?;
        // The tab is this machine's setting: every build takes the current
        // one, whatever a share code, an AP file or History says.
        let extras = &Extras {
            no_randomizer_tab: config.draft.no_randomizer_tab,
            ..extras.clone()
        };
        let install = place != Place::Nowhere;
        let run = Self::run(steps).logged(&About {
            seed,
            settings,
            extras,
            game,
            folders: if install {
                About::folders(&config.targets)
            } else {
                Vec::new()
            },
        });
        *self.log.lock().unwrap() = run.log().map(Into::into);
        let report = self.stoppable(&run, || {
            progress::caught(|| {
                let (romfs, release) = config.seed_romfs(game, extras.release, &run)?;
                let key = generate::seed_key(&romfs, seed, settings, extras);
                let targets = &config.targets;
                if place == Place::Reinstall && generate::refresh(targets, release, &key, &run)? {
                    return Ok(None);
                }
                let write = |d: &std::path::Path| {
                    generate::generate(&romfs, d, seed, settings, extras, &run)
                };
                match install {
                    true => generate::install_stamped(targets, release, &run, Some(&key), write),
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
            && let Err(e) = History::load().and_then(|mut history| {
                history.install(None);
                history.save()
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

/// Stop the seed being generated, or the game being rebuilt, at its next
/// checkpoint.
#[tauri::command]
#[specta::specta]
pub(crate) fn stop_generate(generating: State<Generating>) {
    if let Some(stop) = &*generating.stop.lock().unwrap() {
        stop.stop();
    }
}

/// The last generate run's log, to paste into a bug report.
#[tauri::command]
#[specta::specta]
pub(crate) fn generate_log(generating: State<Generating>) -> Res<String> {
    let log = generating.log.lock().unwrap().clone();
    let log = log.ok_or("This run wasn't logged")?;
    std::fs::read_to_string(&log).map_err(|e| format!("Couldn't read {}: {e}", log.display()))
}
