//! The runs' commands: the list, making, renaming and deleting a run, its
//! draft, its seed (generating, rerolling and restyling it), and launching
//! it.

use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{Context, anyhow, ensure};
use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr::config::{Config, Draft, Launching, Target};
use zootr::history::{History, Label};
use zootr::platform;
use zootr::playthroughs::{Build, Kind, Playthrough, Row, Runs, Scope, Why};
use zootr::progress::StepEvent;

use crate::generating::{Generating, Place};
use crate::{Res, app_log, archipelago, blocking, edit_history, game_gate, items};

/// One load of the runs at a time, so one's save never drops another's
/// change and the first load migrates once.
static EDITING: Mutex<()> = Mutex::new(());

/// Change the runs and save them, giving what the change gave.
pub(crate) fn edit<T>(f: impl FnOnce(&mut Runs) -> anyhow::Result<T>) -> anyhow::Result<T> {
    let _one = EDITING.lock().unwrap_or_else(|e| e.into_inner());
    Runs::edit(f)
}

/// What `f` reads of the runs.
pub(crate) fn read<T>(f: impl FnOnce(&Runs) -> anyhow::Result<T>) -> anyhow::Result<T> {
    let _one = EDITING.lock().unwrap_or_else(|e| e.into_inner());
    f(&Runs::load()?)
}

/// The runs as saved now.
pub(crate) fn loaded() -> anyhow::Result<Runs> {
    let _one = EDITING.lock().unwrap_or_else(|e| e.into_inner());
    Runs::load()
}

/// The draft `scope` names: the config's, or a run's.
pub(crate) fn scoped(scope: &Scope, config: &Config) -> anyhow::Result<Draft> {
    scope.draft(config, || {
        let _one = EDITING.lock().unwrap_or_else(|e| e.into_inner());
        Runs::load()
    })
}

/// Every run with its state, target, seed and last play.
#[tauri::command]
#[specta::specta]
pub(crate) async fn runs() -> Res<Vec<Row>> {
    blocking(|| read(|runs| Ok(runs.rows(&History::load()?)))).await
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
        edit(|runs| Ok(runs.create(&config, &target, &name, &note, kind)?.clone()))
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
        edit(|runs| {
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
        edit(|runs| {
            edit_history(|h| runs.delete(&config, &id, h, Target::running)).map_err(|e| anyhow!(e))
        })
    })
    .await
}

/// A run's draft.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_draft(id: String) -> Res<Draft> {
    blocking(move || read(|runs| Ok(runs.get(&id)?.draft.clone()))).await
}

/// Saves a run's draft. A started run takes only new colors and audio.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_save_draft(id: String, draft: Draft) -> Res<()> {
    blocking(move || edit(|runs| runs.save_draft(&id, draft))).await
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
        read(|runs| runs.built_by(&config, &History::load()?, &id))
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
    let dir = read(|runs| runs.save_now(&config, &id)).map_err(crate::text)?;
    platform::reveal(&dir).map_err(|_| format!("Couldn't show {}", dir.display()))
}

/// Launches run `id` ([`run_launch`]).
fn launch(app: &AppHandle, id: &str, steps: Channel<StepEvent>) -> anyhow::Result<Playthrough> {
    let config = Config::load()?;
    let name = read(|runs| Ok(runs.get(id)?.target.clone()))?;
    let target = (config.targets.iter())
        .find(|t| t.name == name)
        .with_context(|| format!("No target named {name}"))?
        .clone();
    ensure!(
        !target.running(),
        "Close the game first: {} is running",
        target.name
    );
    let args = target.launch_args(config.game.as_deref())?;
    // The launch's snapshot first, so the reinstall's finds it taken.
    edit(|runs| runs.snapshot(&config, id, Why::Launch))?;
    restyle(app, id, steps, false)?;
    let gate = game_gate();
    let save = edit(|runs| runs.lend(&config, &History::load()?, id, Target::running))?;
    let env = target.launch_env(save.as_deref())?;
    target.claim_settings()?;
    let launching = target.launching();
    drop(gate);
    platform::open_game(&target.app, &args, &env, target.control.as_deref())
        .with_context(|| format!("Couldn't open {}", target.app.display()))?;
    let run = edit(|runs| Ok(runs.launched(id)?.clone()))?;
    let playing = target.clone();
    zootr::turn::plays(config.turn.clone(), move || playing.running());
    watch(app.clone(), id.to_owned(), target, launching);
    let _ = RunsChanged.emit(app);
    Ok(run)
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
            zootr::turn::quits(|| target.game_up());
            // No save write between the mark dropping and the copy back.
            let gate = game_gate();
            drop(launching);
            let returned = Config::load()
                .and_then(|config| edit(|runs| runs.returned(&config, &id, Target::running)));
            drop(gate);
            if let Err(e) = returned {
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
    // Read first: a game that quits before its watch starts is still
    // copied back by the watch, never left to the next start.
    let running = read(|runs| runs.lent_running(&config, Target::running));
    let checked = History::load()
        .and_then(|history| edit(|runs| runs.reconcile(&config, &history, Target::running)));
    if let Err(e) = checked {
        log::warn!("Checking the runs' saves: {e:#}");
    }
    match running {
        Ok(running) => {
            for (target, id) in running {
                log::info!("Watching {} for run {id}'s save", target.name);
                let launching = target.launching();
                watch(app.clone(), id, target, launching);
            }
        }
        Err(e) => log::warn!("Finding the games to watch: {e:#}"),
    }
}

/// Installs run `id`'s seed onto its target in its draft's colors and
/// audio, built from its stored report with every placement pinned. Unless
/// `always`, a target holding an install of it Continue keeps is left as
/// it is: a test run keeps any build of its seed, any other run one this
/// version or a newer one built. Its save is snapshotted first, and a
/// snapshot that fails stops it.
fn restyle(
    app: &AppHandle,
    id: &str,
    steps: Channel<StepEvent>,
    always: bool,
) -> anyhow::Result<()> {
    let config = Config::load()?;
    edit(|runs| runs.snapshot(&config, id, Why::Reinstall))?;
    let history = History::load()?;
    let (entry, build, run, logs) = read(|runs| {
        let (entry, build) = runs.to_restyle(id, &history)?;
        Ok((entry, build, runs.get(id)?.clone(), runs.logs(id)?))
    })?;
    // Read only once a build is due ([`Generating::build`]).
    let report = || history.report(entry);
    let Build {
        seed,
        settings,
        extras,
        ..
    } = build;
    let generating = app.state::<Generating>();
    let built = generating.build(
        steps,
        seed,
        &settings,
        &extras,
        Some(&report),
        match always {
            true => Place::Install,
            false => Place::Reinstall { test: run.test },
        },
        Some((&run.target, &logs)),
    );
    let done = built.and_then(|_| {
        edit_history(|history| {
            history.restyle(entry, extras.colors, extras.audio, extras.drafts)?;
            history.install(Some(entry));
            Ok(())
        })
        .map_err(|e| anyhow!(e))
    });
    changed(app);
    done
}

/// How run `id`'s next seed comes.
#[derive(Clone, Copy)]
enum Next {
    /// A first seed, or a new one for a run that hasn't started.
    Generate,
    /// A change of seed, which wipes the save once the seed is built.
    Reroll,
}

/// Builds run `id`'s next seed (`seed`: a number, a share code, or blank
/// to draw) and installs it onto its target, then points the run at it.
/// A reroll wipes the save only once the seed is built.
fn next_seed(
    app: &AppHandle,
    id: &str,
    how: Next,
    seed: Option<&str>,
    steps: Channel<StepEvent>,
) -> anyhow::Result<Playthrough> {
    let config = Config::load()?;
    let (build, target, logs) = read(|runs| {
        let build = match how {
            Next::Generate => runs.to_generate(&config, id, seed)?,
            Next::Reroll => runs.to_reroll(&config, id, seed)?,
        };
        Ok((build, runs.get(id)?.target.clone(), runs.logs(id)?))
    })?;
    let adopted = build.clone();
    let Build {
        seed: number,
        settings,
        extras,
        ..
    } = build;
    let generating = app.state::<Generating>();
    let built = generating.build(
        steps,
        number,
        &settings,
        &extras,
        None,
        Place::Install,
        Some((&target, &logs)),
    );
    let done = built.and_then(|report| {
        let report = report.context("a new seed is always built")?;
        let summary = History::record(settings, extras, Label::default(), report, true)?;
        edit(|runs| {
            edit_history(|history| {
                match how {
                    Next::Generate => runs.generated(id, summary.id, history)?,
                    Next::Reroll => runs.rerolled(&config, id, summary.id, history)?,
                }
                runs.adopt(id, &adopted)?;
                runs.save()
            })
            .map_err(|e| anyhow!(e))?;
            Ok(runs.get(id)?.clone())
        })
    });
    changed(app);
    done
}

/// Tells the views the installed seed changed. A stopped install that took
/// the mod off changed it too.
fn changed(app: &AppHandle) {
    app.state::<archipelago::Ap>().reset(app);
    app.state::<items::Items>().emit(app);
}
