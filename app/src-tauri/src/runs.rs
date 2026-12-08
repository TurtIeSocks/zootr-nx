//! The runs' commands: the list, making, renaming and deleting a run, and
//! its draft.

use std::sync::Mutex;

use anyhow::anyhow;
use zootr::config::{Config, Draft};
use zootr::history::History;
use zootr::playthroughs::{Kind, Playthrough, Row, Runs};

use crate::{Res, blocking, edit_history};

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

/// Deletes a run: its folder and its seed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_delete(id: String) -> Res<()> {
    blocking(move || edit(|runs| edit_history(|h| runs.delete(&id, h)).map_err(|e| anyhow!(e))))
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
