//! The Save page's commands. Each takes the slot and the pending edits and
//! reads the file again, so the page always shows it as Save would leave
//! it. In a run, the slots are the run's, where its save is now. Only the grid's layout and the pouch table are kept, since they come
//! from the dump and never change.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::bail;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::gamedata::GameData;
use zootr::history::History;
use zootr::inventory::{self, Intent, Inventory};
use zootr::pouch::Pouch;
use zootr::save_editor::{
    self as editor, FlagQuery, FlagsView, ItemsView, Opened, Pending, SlotRow, Staged, new_game,
};
use zootr::savefile::Edit;
use zootr::settings::Settings;
use zootr::starting::{self, Start};

use crate::{Live, Res, blocking, cached, game_gate, romfs};

/// The grid with no save loaded, and the pouch table.
pub(crate) struct Grid {
    pub(crate) inv: Inventory,
    pub(crate) pouch: Pouch,
}

/// The [`Grid`], read once.
#[derive(Default)]
pub(crate) struct Layout(Mutex<Option<Arc<Grid>>>);

/// The config, GameData and the layout.
fn loaded(app: &AppHandle) -> anyhow::Result<(Config, Arc<GameData>, Arc<Grid>)> {
    let config = Config::load()?;
    let gd = app.state::<Live>().gamedata(&config)?;
    let grid = cached(&app.state::<Layout>().0, || {
        let romfs = romfs(&config)?;
        Ok(Grid {
            inv: Inventory::new(&romfs)?,
            pouch: Pouch::load(&romfs)?,
        })
    })?;
    Ok((config, gd, grid))
}

/// What every view needs: GameData, the layout, the pouch table as the
/// save's seed deals it, and the slot opened with the pending edits.
struct Ready {
    gd: Arc<GameData>,
    grid: Arc<Grid>,
    pub(crate) pouch: Pouch,
    opened: Opened,
}

/// The save folder the page edits: run `run`'s, where its save is now
/// ([`zootr::playthroughs::Runs::save_now`]), else the picked target's.
fn folder(config: &Config, run: Option<&str>) -> anyhow::Result<PathBuf> {
    match run {
        Some(id) => crate::runs::loaded()?.save_now(config, id),
        None => config.save_dir(),
    }
}

fn ready(app: &AppHandle, slot: u8, pending: &Pending, run: Option<&str>) -> anyhow::Result<Ready> {
    let (config, gd, grid) = loaded(app)?;
    let opened = editor::open(&gd, &folder(&config, run)?, slot, pending)?;
    let pouch = dealt(&grid.pouch, run)?;
    Ok(Ready {
        gd,
        grid,
        pouch,
        opened,
    })
}

/// `pouch` as the seed a save plays deals it: run `run`'s seed, else the
/// installed one, so what every new game of it holds shows held. With
/// neither, the game's own table.
fn dealt(pouch: &Pouch, run: Option<&str>) -> anyhow::Result<Pouch> {
    let history = History::load()?;
    let entry = match run {
        Some(id) => (crate::runs::loaded()?.get(id)?.seed_id()).and_then(|s| history.get(s).ok()),
        None => history.installed_entry().ok(),
    };
    match entry {
        Some(e) => seeded(pouch, &e.settings),
        None => Ok(pouch.clone()),
    }
}

/// Every slot holding a save, newest first: run `run`'s, else the picked
/// target's.
#[tauri::command]
#[specta::specta]
pub(crate) async fn save_slots(app: AppHandle, run: Option<String>) -> Res<Vec<SlotRow>> {
    with_layout(app, move |config, _, grid| {
        editor::slots(&grid.inv, &folder(config, run.as_deref())?)
    })
    .await
}

/// A preset an existing save can take.
#[derive(Serialize, Type)]
pub(crate) struct SavePreset {
    name: String,
    label: String,
    what: String,
}

#[tauri::command]
#[specta::specta]
pub(crate) fn save_presets() -> Vec<SavePreset> {
    zootr::presets::for_saves()
        .map(|p| zootr::settings::def(p.name))
        .map(|d| SavePreset {
            name: d.id.to_string(),
            label: d.label.into(),
            what: d.description.into(),
        })
        .collect()
}

/// The Items tab.
#[tauri::command]
#[specta::specta]
pub(crate) async fn save_items(
    app: AppHandle,
    slot: u8,
    pending: Pending,
    run: Option<String>,
) -> Res<ItemsView> {
    blocking(move || {
        let r = ready(&app, slot, &pending, run.as_deref())?;
        Ok(editor::items(&r.gd, &r.grid.inv, &r.pouch, &r.opened))
    })
    .await
}

/// `pending` cut to the edits that change the slot, and how many things
/// they change. Refuses an edit the save won't take.
#[tauri::command]
#[specta::specta]
pub(crate) async fn save_stage(
    app: AppHandle,
    slot: u8,
    pending: Pending,
    run: Option<String>,
) -> Res<Staged> {
    with_layout(app, move |config, gd, grid| {
        let dir = folder(config, run.as_deref())?;
        let pouch = dealt(&grid.pouch, run.as_deref())?;
        editor::stage(gd, &grid.inv, &pouch, &dir, slot, &pending)
    })
    .await
}

/// The edits a click on a grid cell makes, to add to the pending ones.
#[tauri::command]
#[specta::specta]
pub(crate) async fn save_click(
    app: AppHandle,
    slot: u8,
    pending: Pending,
    at: u32,
    intent: Intent,
    run: Option<String>,
) -> Res<Vec<Edit>> {
    blocking(move || {
        let r = ready(&app, slot, &pending, run.as_deref())?;
        editor::click(&r.grid.inv, &r.pouch, &r.opened, at as usize, intent)
    })
    .await
}

/// The dev panel's Items tab: the grid as the running game holds it now.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_items(app: AppHandle) -> Res<ItemsView> {
    blocking(move || {
        let (_, _, grid) = loaded(&app)?;
        crate::dev_panel::dev_game()?.items(&grid.inv, &dealt(&grid.pouch, None)?)
    })
    .await
}

/// Writes what a click on a grid cell changes to the running game, and
/// says what the grid holds after.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_click(app: AppHandle, at: u32, intent: Intent) -> Res<ItemsView> {
    blocking(move || {
        let (_, _, grid) = loaded(&app)?;
        let pouch = dealt(&grid.pouch, None)?;
        crate::dev_panel::dev_game()?.click(&grid.inv, &pouch, at as usize, intent)
    })
    .await
}

/// The grid and caps of a new game starting with `start`, for the
/// settings' Inventory panel, as a seed with `settings` deals it, with the
/// words each setting in `given` gives shown held and locked.
#[tauri::command]
#[specta::specta]
pub(crate) async fn start_items(
    app: AppHandle,
    start: Start,
    given: Vec<Vec<String>>,
    settings: Settings,
) -> Res<ItemsView> {
    with_layout(app, move |_, gd, grid| {
        let pouch = seeded(&grid.pouch, &settings)?;
        let barred = zootr::settings::barred(&settings);
        let items = |words: &Vec<String>| words.iter().map(|w| starting::startable(w)).collect();
        let given = given
            .iter()
            .map(items)
            .collect::<anyhow::Result<Vec<_>>>()?;
        new_game::items(gd, &grid.inv, &pouch, &start, &given, &barred)
    })
    .await
}

/// `start` after a click on a grid cell, as a seed with `settings` deals it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn start_click(
    app: AppHandle,
    start: Start,
    at: u32,
    intent: Intent,
    settings: Settings,
) -> Res<Start> {
    with_layout(app, move |_, gd, grid| {
        let pouch = seeded(&grid.pouch, &settings)?;
        new_game::click(gd, &grid.inv, &pouch, &start, at as usize, intent)
    })
    .await
}

/// The pouch table as a seed with `settings` writes it.
pub(crate) fn seeded(pouch: &Pouch, settings: &Settings) -> anyhow::Result<Pouch> {
    let new_game = zootr::start_edits::new_game(settings)?;
    Ok(inventory::seeded(pouch.clone(), &new_game))
}

/// `start` holding all of Link's gear too (`--start arsenal`), less what
/// `settings` keep out.
#[tauri::command]
#[specta::specta]
pub(crate) fn start_arsenal(mut start: Start, settings: Settings) -> Res<Start> {
    start
        .add_word(starting::ARSENAL, 1)
        .map_err(|e| format!("{e:#}"))?;
    zootr::settings::fit_start(&mut start, &settings);
    Ok(start)
}

/// `f` with the config, GameData and the layout, off the main thread.
pub(crate) async fn with_layout<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&Config, &GameData, &Grid) -> anyhow::Result<T> + Send + 'static,
) -> Res<T> {
    blocking(move || {
        let (config, gd, grid) = loaded(&app)?;
        f(&config, &gd, &grid)
    })
    .await
}

/// The Flags tab.
#[tauri::command]
#[specta::specta]
pub(crate) async fn save_flags(
    app: AppHandle,
    slot: u8,
    pending: Pending,
    query: FlagQuery,
    run: Option<String>,
) -> Res<FlagsView> {
    blocking(move || {
        let r = ready(&app, slot, &pending, run.as_deref())?;
        Ok(editor::flags(
            &r.gd,
            &r.opened.edited,
            &r.opened.staged(&r.gd),
            &query,
        ))
    })
    .await
}

/// What saving changed.
#[derive(Serialize, Type)]
pub(crate) struct SaveEdit {
    /// Each value as `name: old -> new`.
    log: Vec<String>,
    backup: String,
}

/// Write the pending edits to a slot, run `run`'s or the picked target's,
/// keeping a backup. Refused while the game runs, or when the file changed
/// since `stamp`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn save_write(
    app: AppHandle,
    slot: u8,
    pending: Pending,
    stamp: u64,
    run: Option<String>,
) -> Res<SaveEdit> {
    blocking(move || {
        let config = Config::load()?;
        let gd = app.state::<Live>().gamedata(&config)?;
        let _gate = game_gate();
        if config.targets.iter().any(|t| t.running()) {
            bail!("Close the game first");
        }
        let dir = folder(&config, run.as_deref())?;
        let (log, backup) = editor::write(&gd, &dir, slot, &pending, stamp)?;
        Ok(SaveEdit {
            log,
            backup: backup.display().to_string(),
        })
    })
    .await
}
