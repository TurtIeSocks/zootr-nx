//! How far each run has got, read from the slot it shows with the
//! trackers' readers, so every started run's ring, Continue and stat
//! tiles show it, not only the run the tracker follows.

use std::collections::BTreeMap;
use std::sync::Mutex;

use ounce_formats::Save;
use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::gamedata::GameData;
use zootr::generate::Spot;
use zootr::history::History;
use zootr::inventory::Inventory;
use zootr::playthroughs::{Progress, progress};
use zootr::tracker::{self, Tracker};

use crate::live_tab::Live;
use crate::{Res, blocking, romfs, runs};
use zootr::savefile;

/// Each run's last progress, by the seed, slot and save stamp it was read
/// from: a page of rows asks for every run, a save only changes when its
/// game writes it, and a pick reads another slot.
type Key = (u32, u8, u64);
static READ: Mutex<BTreeMap<String, (Key, Progress)>> = Mutex::new(BTreeMap::new());

/// Run `id`'s progress from the slot it shows: its pick, else the one
/// played longest. None before it has a seed and a save.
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
    let Some((slot, stamp, save)) = runs.shown_save(&config, id, crate::run_saves::viewing(id))?
    else {
        return Ok(None);
    };
    let key = (seed, slot, stamp);
    let kept = READ.lock().unwrap().get(id).cloned();
    if let Some((k, kept)) = kept
        && k == key
    {
        return Ok(Some(kept));
    }
    let history = History::load()?;
    let report = history.report(seed)?;
    let gd = app.state::<Live>().gamedata(&config)?;
    let checks = checked(&gd, &report.spots, &save)?;
    let mut grid = Inventory::new(&romfs(&config)?)?;
    grid.load(savefile::in_save(&save));
    let marks = &history.get(seed)?.marks;
    let read = progress(&report.spots, checks.checked(), marks, &grid.cells(), &save);
    READ.lock()
        .unwrap()
        .insert(id.to_owned(), (key, read.clone()));
    Ok(Some(read))
}

/// The tracker of a seed with `spots`, loaded from `save`.
pub(crate) fn checked(gd: &GameData, spots: &[Spot], save: &Save) -> anyhow::Result<Tracker> {
    let mut checks = Tracker::new(gd, spots)?;
    checks.load(tracker::in_save(save));
    Ok(checks)
}
