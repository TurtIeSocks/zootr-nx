//! The runs' commands: the list, making, renaming and deleting a run, its
//! draft, and its seed: generating, rerolling and restyling it.

use std::sync::Mutex;

use anyhow::{Context, anyhow};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use zootr::config::{Config, Draft, Target};
use zootr::history::{History, Label};
use zootr::playthroughs::{Build, Kind, Playthrough, Row, Runs, Scope};
use zootr::progress::StepEvent;

use crate::generating::{Generating, Place};
use crate::{Res, archipelago, blocking, edit_history, items};

/// One load of the runs at a time, so one's save never drops another's
/// change and the first load migrates once.
static EDITING: Mutex<()> = Mutex::new(());

/// Change the runs and save them, giving what the change gave.
fn edit<T>(f: impl FnOnce(&mut Runs) -> anyhow::Result<T>) -> anyhow::Result<T> {
    let _one = EDITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut runs = Runs::load()?;
    let done = f(&mut runs)?;
    runs.save()?;
    Ok(done)
}

/// What `f` reads of the runs.
fn read<T>(f: impl FnOnce(&Runs) -> anyhow::Result<T>) -> anyhow::Result<T> {
    let _one = EDITING.lock().unwrap_or_else(|e| e.into_inner());
    f(&Runs::load()?)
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
/// of its game version.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_update(
    id: String,
    name: String,
    note: String,
    target: String,
) -> Res<Playthrough> {
    blocking(move || {
        let config = Config::load()?;
        edit(|runs| Ok(runs.update(&config, &id, &name, &note, &target)?.clone()))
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
/// in place of the seed it had. A blank seed draws one. Refused once the
/// run has started.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_generate(
    app: AppHandle,
    id: String,
    seed: Option<String>,
    steps: Channel<StepEvent>,
) -> Res<Playthrough> {
    blocking(move || next_seed(&app, &id, Some(seed.as_deref()), steps)).await
}

/// Rerolls a run: a new seed from the same draft, then, once it's built,
/// its save moves to `save-wiped`. A failed build leaves the run as it
/// was.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_reroll(
    app: AppHandle,
    id: String,
    steps: Channel<StepEvent>,
) -> Res<Playthrough> {
    blocking(move || next_seed(&app, &id, None, steps)).await
}

/// Installs a run's seed onto its target again in its draft's colors and
/// audio. A target holding it in those already is left as it is.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_restyle(app: AppHandle, id: String, steps: Channel<StepEvent>) -> Res<()> {
    blocking(move || {
        let (entry, build, target) = read(|runs| {
            let (entry, build) = runs.to_restyle(&id, &History::load()?)?;
            Ok((entry, build, runs.get(&id)?.target.clone()))
        })?;
        let Build {
            seed,
            settings,
            extras,
        } = build;
        let generating = app.state::<Generating>();
        let built = generating.build(
            steps,
            seed,
            &settings,
            &extras,
            Place::Reinstall,
            Some(&target),
        );
        let done = built.and_then(|_| {
            edit_history(|history| {
                history.restyle(entry, extras.colors, extras.audio, extras.drafts)?;
                history.install(Some(entry));
                Ok(())
            })
            .map_err(|e| anyhow!(e))
        });
        changed(&app);
        done
    })
    .await
}

/// Builds run `id`'s next seed and installs it onto its target, then
/// points the run at it: a generate from `seed`, or a reroll without one,
/// which wipes the save only once the seed is built.
fn next_seed(
    app: &AppHandle,
    id: &str,
    seed: Option<Option<&str>>,
    steps: Channel<StepEvent>,
) -> anyhow::Result<Playthrough> {
    let config = Config::load()?;
    let (build, target) = read(|runs| {
        let build = match seed {
            Some(seed) => runs.to_generate(&config, id, seed)?,
            None => runs.to_reroll(&config, id)?,
        };
        Ok((build, runs.get(id)?.target.clone()))
    })?;
    let Build {
        seed: number,
        settings,
        extras,
    } = build;
    let generating = app.state::<Generating>();
    let built = generating.build(
        steps,
        number,
        &settings,
        &extras,
        Place::Install,
        Some(&target),
    );
    let done = built.and_then(|report| {
        let report = report.context("a new seed is always built")?;
        let summary = History::record(settings, extras, Label::default(), report, true)?;
        edit(|runs| {
            edit_history(|history| {
                match seed {
                    Some(_) => runs.generated(id, summary.id, history)?,
                    None => runs.rerolled(&config, id, summary.id, history)?,
                }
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
