//! A run's saves: its slots and the one its progress shows, its
//! snapshots, and restoring one.

use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr::config::{Config, Target};
use zootr::history::History;
use zootr::playthroughs::{Runs, Slot, Snapshot, progress, shown, slots_in};
use zootr::savefile;

use crate::live_tab::Live;
use crate::runs::{self, RunsChanged};
use crate::{Res, app_log, blocking, game_gate, run_progress};

/// Run `id`'s slots that hold a save, with the one its progress shows:
/// its pick, else the one played longest.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_slots(id: String) -> Res<RunSlots> {
    blocking(move || {
        let config = Config::load()?;
        runs::read(|runs| {
            let slots = runs.slots(&config, &id)?;
            let shown = shown(&slots, runs.get(&id)?.slot);
            Ok(RunSlots { slots, shown })
        })
    })
    .await
}

/// A run's slots ([`run_slots`]).
#[derive(serde::Serialize, specta::Type)]
pub(crate) struct RunSlots {
    slots: Vec<Slot>,
    /// The slot its progress shows, while one holds a save.
    shown: Option<u8>,
}

/// Picks the slot run `id`'s progress reads, for its page and its row:
/// none for the one played longest.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_pick_slot(id: String, slot: Option<u8>) -> Res<()> {
    blocking(move || runs::edit(|runs| runs.pick_slot(&id, slot))).await
}

/// Run `id`'s snapshots, newest first: when, why, the furthest slot's
/// play time and the checks found in the slot it would show, for those
/// since its last seed change.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_snapshots(app: AppHandle, id: String) -> Res<Vec<Snapshot>> {
    blocking(move || {
        let runs = runs::loaded()?;
        let mut list = runs.snapshots(&id)?;
        if let Err(e) = count_found(&app, &runs, &id, &mut list) {
            log::warn!("Counting run {id}'s snapshots' checks: {e:#}");
        }
        Ok(list)
    })
    .await
}

/// Fills in the checks found in each of `list`, run `id`'s snapshots, up
/// to the newest taken before a seed change: that one and older are
/// another seed's.
fn count_found(
    app: &AppHandle,
    runs: &Runs,
    id: &str,
    list: &mut [Snapshot],
) -> anyhow::Result<()> {
    let run = runs.get(id)?;
    let Some(seed) = run.seed_id() else {
        return Ok(());
    };
    let config = Config::load()?;
    let history = History::load()?;
    let report = history.report(seed)?;
    let marks = &history.get(seed)?.marks;
    let gd = app.state::<Live>().gamedata(&config)?;
    for snapshot in list {
        if matches!(snapshot.why.as_str(), "seed" | "wiped") {
            break;
        }
        let dir = runs.snapshot_dir(id, &snapshot.name)?;
        let Some(slot) = shown(&slots_in(&dir), run.slot) else {
            continue;
        };
        let Ok(save) = savefile::load(&savefile::slot_file(&dir, slot)) else {
            continue;
        };
        let checks = run_progress::checked(&gd, &report.spots, &save)?;
        let read = progress(&report.spots, checks.checked(), marks, &[], &save);
        snapshot.found = Some(read.found);
    }
    Ok(())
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
