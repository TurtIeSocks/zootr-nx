//! How far each run has got, read from the slot it shows with the
//! trackers' readers, so every started run's ring, Continue and stat
//! tiles show it, not only the run the tracker follows.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use zootr_edits::inventory::Inventory;
use zootr_services::config::Config;
use zootr_services::history::{History, Mark};
use zootr_services::playthroughs::{Progress, Runs, progress};
use zootr_services::save_editor::stamp;

use crate::live_tab::Live;
use crate::{Res, blocking};
use zootr_game::savefile;

/// What a run's progress was read from: its seed, the slot, that save's
/// stamp and the player's marks.
type Key = (u32, u8, u64, BTreeMap<u64, Mark>);

/// Each run's last progress and what it was read from: a page of rows asks
/// for every run, a save only changes when its game writes it, and a pick
/// reads another slot.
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
    let runs = Runs::load()?;
    let Some(seed) = runs.get(id)?.seed_id() else {
        return Ok(None);
    };
    let Some((slot, path)) = runs.shown_file(&config, id, crate::run_saves::viewing(id))? else {
        return Ok(None);
    };
    let stamp = stamp(&path)?;
    let history = History::load()?;
    let marks = &history.get(seed)?.marks;
    let key = (seed, slot, stamp, marks.clone());
    kept(id, key, || {
        let report = history.report(seed)?;
        let gd = app.state::<Live>().gamedata(&config)?;
        let save = savefile::load(&path)?;
        let mut grid = Inventory::new(&config.romfs()?)?;
        grid.load(savefile::in_save(&save));
        progress(&gd, &report.spots, marks, &grid.cells(), &save)
    })
    .map(Some)
}

/// Run `id`'s progress as last read at `key`, or as `read` finds it now.
fn kept(
    id: &str,
    key: Key,
    read: impl FnOnce() -> anyhow::Result<Progress>,
) -> anyhow::Result<Progress> {
    let kept = READ.lock().unwrap().get(id).cloned();
    if let Some((k, kept)) = kept
        && k == key
    {
        return Ok(kept);
    }
    let read = read()?;
    let entry = (key, read.clone());
    READ.lock().unwrap().insert(id.to_owned(), entry);
    Ok(read)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mark counts at once: the game writes no save for one.
    #[test]
    fn a_mark_reads_a_runs_progress_again() {
        let mut marks = BTreeMap::new();
        let mut found = 0;
        let mut read = |marks: &BTreeMap<u64, Mark>| {
            kept("FakeRun", (1, 0, 5, marks.clone()), || {
                found += 1;
                Ok(Progress {
                    found,
                    ..Progress::default()
                })
            })
            .unwrap()
            .found
        };
        assert_eq!((read(&marks), read(&marks)), (1, 1), "kept");
        marks.insert(7, Mark::Got);
        assert_eq!(read(&marks), 2);
    }
}
