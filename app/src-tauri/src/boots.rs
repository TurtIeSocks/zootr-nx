//! The Agent runs page: the games the play harness started on this
//! machine, what each played and how far its last save got.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr::boots::{self, Boot};
use zootr::config::Config;
use zootr::generate::Report;
use zootr::history::History;
use zootr::platform;
use zootr::playthroughs::{progress, shown, slots_in};
use zootr::savefile;

use crate::live_tab::Live;
use crate::{Res, blocking, run_progress};

/// A game an agent started, as the page lists it.
#[derive(Clone, Serialize, Type)]
pub(crate) struct BootRow {
    /// Its folder's name.
    id: String,
    /// What it played. None for one from before boots kept a record.
    played: Option<BootPlayed>,
    /// Unix seconds.
    started: Option<u32>,
    /// When its game last saved, in Unix seconds.
    saved: Option<u32>,
    /// How far that save got, when its seed is in History.
    found: Option<BootFound>,
}

/// What a boot played.
#[derive(Clone, Serialize, Type)]
struct BootPlayed {
    target: String,
    /// The session that started it, empty outside one.
    session: String,
    /// The kept save it continued. None for a new file.
    from: Option<String>,
    /// Its seed, while History holds it.
    seed: Option<BootSeed>,
}

#[derive(Clone, Serialize, Type)]
struct BootSeed {
    /// Its History id.
    id: u32,
    name: String,
    note: String,
}

/// Checks found, of all the seed has.
#[derive(Clone, Copy, Serialize, Type)]
struct BootFound {
    found: u32,
    total: u32,
}

/// Each boot's last count, by the seed and the save stamp it was read
/// from: the page asks for every boot each time it gets focus.
static READ: Mutex<BTreeMap<String, Read>> = Mutex::new(BTreeMap::new());

type Read = ((u32, u64), BootFound);

/// Every boot kept, newest first.
#[tauri::command]
#[specta::specta]
pub(crate) async fn boots(app: AppHandle) -> Res<Vec<BootRow>> {
    blocking(move || {
        let history = History::load()?;
        let boots = boots::list()?;
        READ.lock()
            .unwrap()
            .retain(|id, _| boots.iter().any(|b| &b.id == id));
        Ok(boots.iter().map(|b| row(&app, &history, b)).collect())
    })
    .await
}

/// Show boot `id`'s save folder in the system's file browser.
#[tauri::command]
#[specta::specta]
pub(crate) fn boot_reveal(id: String) -> Res<()> {
    let dir = boots::get(&id).map_err(crate::text)?.save;
    platform::reveal(&dir).map_err(|_| format!("Couldn't show {}", dir.display()))
}

/// `boot`'s row. A save that can't be read leaves out its count alone.
fn row(app: &AppHandle, history: &History, boot: &Boot) -> BootRow {
    let slots = slots_in(&boot.save);
    let latest = shown(&slots, None);
    let played = boot.record.as_ref().map(|r| BootPlayed {
        target: r.target.clone(),
        session: r.session.clone(),
        from: r.from.clone(),
        seed: (r.seed.and_then(|id| history.get(id).ok())).map(|e| BootSeed {
            id: e.id,
            name: e.label.name.clone(),
            note: e.label.note.clone(),
        }),
    });
    let seed = played.as_ref().and_then(|p| p.seed.as_ref()).map(|s| s.id);
    let found = seed.zip(latest).and_then(|(seed, slot)| {
        found(app, history, boot, seed, slot)
            .inspect_err(|e| log::warn!("No count for agent run {}: {e:#}", boot.id))
            .ok()
    });
    BootRow {
        id: boot.id.clone(),
        played,
        started: boot.started(),
        saved: (slots.iter())
            .find(|s| Some(s.slot) == latest)
            .and_then(|s| u32::try_from(s.saved).ok()),
        found,
    }
}

/// How many of seed `seed`'s checks `boot`'s slot `slot` holds. The
/// player's marks on the seed don't count.
fn found(
    app: &AppHandle,
    history: &History,
    boot: &Boot,
    seed: u32,
    slot: u8,
) -> anyhow::Result<BootFound> {
    let file = savefile::slot_file(&boot.save, slot);
    let key = (seed, zootr::save_editor::stamp(&file)?);
    let kept = READ.lock().unwrap().get(&boot.id).copied();
    if let Some((k, kept)) = kept
        && k == key
    {
        return Ok(kept);
    }
    let Report { spots, .. } = history.report(seed)?;
    let save = savefile::load(&file)?;
    let gd = app.state::<Live>().gamedata(&Config::load()?)?;
    let checks = run_progress::checked(&gd, &spots, &save)?;
    let read = progress(&spots, checks.checked(), &BTreeMap::new(), &[], &save);
    let found = BootFound {
        found: read.found,
        total: read.total,
    };
    READ.lock().unwrap().insert(boot.id.clone(), (key, found));
    Ok(found)
}
