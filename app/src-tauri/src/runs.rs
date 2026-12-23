//! The runs' commands: the list, making, renaming and deleting a run, its
//! draft, its seed (generating, rerolling and restyling it), and launching
//! it.

use std::path::PathBuf;

use anyhow::anyhow;
use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr_game::platform;
use zootr_game::progress::StepEvent;
use zootr_seed::generate::Report;
use zootr_services::config::{Config, Draft, Launching, Target};
use zootr_services::history::History;
use zootr_services::install::Job;
use zootr_services::playthroughs::{self, Kind, Next, Playthrough, Row, Runs, Scope};

use crate::generating::Generating;
use crate::{Res, app_log, archipelago, blocking, edit_history, game_gate, items};

/// The draft `scope` names: the config's, or a run's.
pub(crate) fn scoped(scope: &Scope, config: &Config) -> anyhow::Result<Draft> {
    scope.draft(config, Runs::load)
}

/// Every run with its state, target, seed and last play.
#[tauri::command]
#[specta::specta]
pub(crate) async fn runs() -> Res<Vec<Row>> {
    blocking(|| Ok(Runs::load()?.rows(&History::load()?))).await
}

/// A new run on `target`, from the Global draft or an Archipelago file's.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_create(
    target: String,
    name: String,
    note: String,
    kind: Kind,
) -> Res<Playthrough> {
    blocking(move || {
        let config = Config::load()?;
        Runs::edit(|runs| Ok(runs.create(&config, &target, &name, &note, kind)?.clone()))
    })
    .await
}

/// Renames a run and moves it to `target`: a started one only to a target
/// of its game version. With a `file`, an Archipelago run that hasn't
/// started builds from that slot file instead.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_update(
    id: String,
    name: String,
    note: String,
    target: String,
    file: Option<PathBuf>,
) -> Res<Playthrough> {
    blocking(move || {
        let config = Config::load()?;
        Runs::edit(|runs| {
            Ok(runs
                .update(
                    &config,
                    &id,
                    &name,
                    &note,
                    &target,
                    file.as_deref(),
                    Target::running,
                )?
                .clone())
        })
    })
    .await
}

/// Deletes a run: its folder and its seed. Refused while its save is on
/// loan to a running game.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_delete(id: String) -> Res<()> {
    blocking(move || {
        let config = Config::load()?;
        Runs::edit(|runs| {
            edit_history(|h| runs.delete(&config, &id, h, Target::running)).map_err(|e| anyhow!(e))
        })
    })
    .await
}

/// A run's draft.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_draft(id: String) -> Res<Draft> {
    blocking(move || Ok(Runs::load()?.get(&id)?.draft.clone())).await
}

/// Saves a run's draft. A started run takes only new colors and audio.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_save_draft(id: String, draft: Draft) -> Res<()> {
    blocking(move || Runs::edit(|runs| runs.save_draft(&id, draft))).await
}

/// Generates a run's seed from its draft and installs it onto its target,
/// in place of the seed it had. A blank seed draws one, a number is the
/// seed, and a share code brings its seed (a new one when it names none),
/// its settings and its plando, which the draft takes. Refused once the
/// run has started.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_generate(
    app: AppHandle,
    id: String,
    seed: Option<String>,
    steps: Channel<StepEvent>,
) -> Res<Playthrough> {
    blocking(move || {
        app_log::for_run(&id, || {
            next_seed(&app, &id, Next::Generate, seed.as_deref(), steps)
        })
    })
    .await
}

/// Changes a run's seed, started or not: a new one from the same draft, or
/// `seed` (a number, or a share code as [`run_generate`] reads it). Once
/// it's built, the save is snapshotted and wiped. A failed build leaves the run as it
/// was.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_reroll(
    app: AppHandle,
    id: String,
    seed: Option<String>,
    steps: Channel<StepEvent>,
) -> Res<Playthrough> {
    blocking(move || {
        app_log::for_run(&id, || {
            next_seed(&app, &id, Next::Reroll, seed.as_deref(), steps)
        })
    })
    .await
}

/// Installs a run's seed onto its target again in its draft's colors and
/// audio. A target holding it in those already is left as it is.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_restyle(app: AppHandle, id: String, steps: Channel<StepEvent>) -> Res<()> {
    blocking(move || app_log::for_run(&id, || restyle(&app, &id, steps, false))).await
}

/// Installs a run's seed onto its target again, built with this app from
/// its stored report with every placement pinned, whatever the target
/// holds.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_reinstall(
    app: AppHandle,
    id: String,
    steps: Channel<StepEvent>,
) -> Res<()> {
    blocking(move || app_log::for_run(&id, || restyle(&app, &id, steps, true))).await
}

/// The version of the app that built the install on a run's target, while
/// it holds the run's seed. None otherwise, or for an install from before
/// installs kept it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_built_by(id: String) -> Res<Option<String>> {
    blocking(move || {
        let config = Config::load()?;
        Runs::load()?.built_by(&config, &History::load()?, &id)
    })
    .await
}

/// Launches a run on its target: its seed installed there unless the
/// target holds it in the run's looks already, its save put in place,
/// then the game. Refused while the game runs. Once the game quits, a save
/// swapped into the target's folder is copied back.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_launch(
    app: AppHandle,
    id: String,
    steps: Channel<StepEvent>,
) -> Res<Playthrough> {
    blocking(move || app_log::for_run(&id, || launch(&app, &id, steps))).await
}

/// Show run `id`'s save folder, wherever its save is now, in the
/// system's file browser.
#[tauri::command]
#[specta::specta]
pub(crate) fn run_reveal(id: String) -> Res<()> {
    let config = Config::load().map_err(crate::text)?;
    let dir = (Runs::load().and_then(|runs| runs.save_now(&config, &id))).map_err(crate::text)?;
    platform::reveal(&dir).map_err(|_| format!("Couldn't show {}", dir.display()))
}

/// Launches run `id` ([`run_launch`]), its seed reinstalled first if its
/// target doesn't hold it, then watched until its game quits.
fn launch(app: &AppHandle, id: &str, steps: Channel<StepEvent>) -> anyhow::Result<Playthrough> {
    let opened = playthroughs::play(id, || restyle(app, id, steps, false), game_gate)?;
    watch(app.clone(), id.to_owned(), opened.target, opened.launching);
    let _ = RunsChanged.emit(app);
    Ok(opened.run)
}

/// The runs changed with no command asked: a launched run's game quit.
#[derive(Clone, Serialize, Type)]
pub(crate) struct RunsChanged;

impl tauri_specta::Event for RunsChanged {
    const NAME: &'static str = "runs-changed";
}

/// Waits on its own thread for run `id`'s game on `target` to quit, then
/// copies a swapped save back, marks the run played and tells the views.
/// `launching` holds the target as running until then: a launch's mark,
/// or one taken at the app's start for a game already up.
fn watch(app: AppHandle, id: String, target: Target, launching: Launching) {
    std::thread::spawn(move || {
        app_log::for_run(&id, || {
            if let Err(e) = playthroughs::wait_back(&id, &target, launching, game_gate) {
                log::warn!("Couldn't copy run {id}'s save back: {e:#}");
            }
            let _ = RunsChanged.emit(&app);
        })
    });
}

/// The app-start check: a save left in a swap target's folder is copied
/// back to its run, and a swap cut off part-way is finished. A swap
/// target whose game still runs is watched as a launch's is, so its save
/// goes back when it quits.
pub(crate) fn check_loans(app: AppHandle) {
    let Ok(config) = Config::load().inspect_err(|e| log::warn!("Checking the runs' saves: {e:#}"))
    else {
        return;
    };
    for (target, id, launching) in playthroughs::settle_loans(&config) {
        log::info!("Watching {} for run {id}'s save", target.name);
        watch(app.clone(), id, target, launching);
    }
}

/// Installs run `id`'s seed onto its target again in its draft's looks
/// ([`playthroughs::restyle`]).
fn restyle(
    app: &AppHandle,
    id: &str,
    steps: Channel<StepEvent>,
    always: bool,
) -> anyhow::Result<()> {
    building(app, steps, |build| playthroughs::restyle(id, always, build))
}

/// Builds run `id`'s next seed and points the run at it
/// ([`playthroughs::next_seed`]).
fn next_seed(
    app: &AppHandle,
    id: &str,
    how: Next,
    seed: Option<&str>,
    steps: Channel<StepEvent>,
) -> anyhow::Result<Playthrough> {
    building(app, steps, |build| {
        playthroughs::next_seed(id, how, seed, build)
    })
}

/// Does `work`, which builds a seed with what it's given, each step sent to
/// `steps`. The views hear of it once a build was tried.
fn building<T>(
    app: &AppHandle,
    steps: Channel<StepEvent>,
    work: impl FnOnce(&mut dyn FnMut(Job) -> anyhow::Result<Option<Report>>) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let mut tried = false;
    let done = work(&mut |job| {
        tried = true;
        app.state::<Generating>().build(steps.clone(), job)
    });
    if tried {
        changed(app);
    }
    done
}

/// Tells the views the installed seed changed. A stopped install that took
/// the mod off changed it too.
fn changed(app: &AppHandle) {
    app.state::<archipelago::Ap>().reset(app);
    app.state::<items::Items>().emit(app);
}
