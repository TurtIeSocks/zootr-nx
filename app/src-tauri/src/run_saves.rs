//! A run's saves: its snapshots, and restoring one.

use tauri::AppHandle;
use tauri_specta::Event as _;
use zootr::config::{Config, Target};
use zootr::playthroughs::Snapshot;

use crate::runs::{self, RunsChanged};
use crate::{Res, app_log, blocking, game_gate};

/// Run `id`'s snapshots, newest first: when, why and the furthest slot's
/// play time.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_snapshots(id: String) -> Res<Vec<Snapshot>> {
    blocking(move || runs::read(|runs| runs.snapshots(&id))).await
}

/// Restores run `id`'s save from its snapshot `name`, snapshotting the save
/// first so the restore can be undone. A save lent to its target's folder
/// is restored there. Refused while its game runs.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_restore(app: AppHandle, id: String, name: String) -> Res<()> {
    blocking(move || {
        app_log::for_run(&id, || {
            let config = Config::load()?;
            // No launch between the running check and the restore.
            let gate = game_gate();
            let done = runs::edit(|runs| runs.restore(&config, &id, &name, Target::running));
            drop(gate);
            let _ = RunsChanged.emit(&app);
            done
        })
    })
    .await
}
