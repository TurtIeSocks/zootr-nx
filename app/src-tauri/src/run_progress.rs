//! How far each run has got, read from its last save with the trackers'
//! readers, so every started run's ring, Continue and stat tiles show it,
//! not only the run the tracker follows.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::history::History;
use zootr::inventory::{self, Inventory};
use zootr::playthroughs::{Progress, progress};
use zootr::tracker::{self, Tracker};

use crate::live_tab::Live;
use crate::{Res, blocking, romfs, runs};

/// Each run's last progress, by the seed and save stamp it was read from:
/// a page of rows asks for every run, and a save only changes when its
/// game writes it.
static READ: Mutex<BTreeMap<String, (u32, u64, Progress)>> = Mutex::new(BTreeMap::new());

/// Run `id`'s progress from its last save. None before it has a seed and
/// a save.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_progress(app: AppHandle, id: String) -> Res<Option<Progress>> {
    blocking(move || read(&app, &id)).await
}

/// [`run_progress`].
fn read(app: &AppHandle, id: &str) -> anyhow::Result<Option<Progress>> {
    let config = Config::load()?;
    let runs = runs::loaded()?;
    let Some(seed) = runs.get(id)?.seed_id() else {
        return Ok(None);
    };
    let Some((stamp, save)) = runs.last_save(&config, id)? else {
        return Ok(None);
    };
    let kept = READ.lock().unwrap().get(id).cloned();
    if let Some((s, t, kept)) = kept
        && (s, t) == (seed, stamp)
    {
        return Ok(Some(kept));
    }
    let history = History::load()?;
    let report = history.report(seed)?;
    let gd = app.state::<Live>().gamedata(&config)?;
    let mut checks = Tracker::new(&gd, &report.spots)?;
    checks.load(tracker::in_save(&save));
    let mut grid = Inventory::new(&gd, &romfs(&config)?)?;
    grid.load(inventory::in_save(&save));
    let marks = &history.get(seed)?.marks;
    let read = progress(&report.spots, checks.checked(), marks, &grid.cells(), &save);
    READ.lock()
        .unwrap()
        .insert(id.to_owned(), (seed, stamp, read.clone()));
    Ok(Some(read))
}
