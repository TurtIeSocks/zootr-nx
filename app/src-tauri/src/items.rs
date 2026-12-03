//! The Items tab and its pop out: what Link has, from the last save and the
//! watcher's rows.

use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr::config::Config;
use zootr::hearts::{self, Hearts};
use zootr::history::History;
use zootr::inventory::{self, Cell, Inventory, Section, TrackerOptions};
use zootr::savefile::{self, Change};
use zootr::tracker::{self, Flag};
use zootr_live::live::Baseline;

use crate::live_tab::Live;
use crate::{Res, blocking, game_art, romfs};

/// What the Items tab and the pop out draw.
#[derive(Clone, Serialize, Type)]
pub(crate) struct ItemsState {
    cells: Vec<Cell>,
    options: TrackerOptions,
    /// The icons come from the dump: game assets are on and a dump is set.
    game_art: bool,
}

/// The grid changed, or its options did.
#[derive(Clone, Serialize, Type)]
pub(crate) struct ItemsEvent(ItemsState);

impl tauri_specta::Event for ItemsEvent {
    const NAME: &'static str = "items-event";
}

/// What Link has, from the last save played since the installed seed went
/// in and then the watcher's rows. Kept with that install time, so a new
/// install starts it over.
#[derive(Default)]
pub(crate) struct Items(Mutex<Option<Installed>>);

/// The grid for one install, and the heart checks that count its hearts.
struct Installed {
    since: Option<u32>,
    inv: Inventory,
    hearts: Hearts,
}

impl Installed {
    /// The installed seed's grid and heart checks, filled from the last
    /// save played since it went in.
    fn build(app: &AppHandle, config: &Config, history: &History) -> anyhow::Result<Self> {
        let since = history.installed().at;
        let gd = app.state::<Live>().gamedata(config)?;
        let romfs = romfs(config)?;
        let mut inv = Inventory::new(&gd, &romfs)?;
        let report = (history.installed().id)
            .map(|id| history.report(id))
            .transpose()?;
        let (spots, start) = report
            .as_ref()
            .map_or((&[][..], &[][..]), |r| (&r.spots[..], &r.start.items[..]));
        let hearts = Hearts::new(&gd, &hearts::vanilla(&romfs)?, spots, start)?;
        let listed = report.as_ref().map_or(&[][..], |r| &r.key_rings[..]);
        inv.set_rings(&romfs, listed)?;
        let mut built = Self { since, inv, hearts };
        match savefile::newest_since(&config.save_dir()?, since)? {
            Some(save) => {
                let save = savefile::load(&save)?;
                built.fill(tracker::in_save(&save), inventory::in_save(&save));
            }
            None => _ = built.inv.set_counts(built.hearts.counts()),
        }
        Ok(built)
    }

    /// Takes what Link has from a save or a running game: its flags and
    /// its one-word values.
    fn fill(&mut self, flag: impl Fn(Flag) -> bool, value: impl Fn(u32) -> Option<u32>) {
        self.inv.load(&value);
        self.hearts.load(flag, &value);
        self.inv.set_counts(self.hearts.counts());
    }

    /// Takes one change the watcher saw. True when the grid changed.
    fn change(&mut self, change: &Change) -> bool {
        let held = self.inv.change(change);
        let counted = self.hearts.change(change) && self.inv.set_counts(self.hearts.counts());
        held || counted
    }
}

impl Items {
    /// The grid, built for the installed seed if it isn't yet.
    fn grid(
        &self,
        app: &AppHandle,
        config: &Config,
    ) -> anyhow::Result<MutexGuard<'_, Option<Installed>>> {
        let history = History::load()?;
        let since = history.installed().at;
        let mut items = self.0.lock().unwrap();
        if items.as_ref().is_none_or(|held| held.since != since) {
            *items = Some(Installed::build(app, config, &history)?);
        }
        Ok(items)
    }

    pub(crate) fn state(&self, app: &AppHandle) -> anyhow::Result<ItemsState> {
        let config = Config::load()?;
        let items = self.grid(app, &config)?;
        Ok(ItemsState {
            cells: items.as_ref().expect("just built").inv.cells(),
            game_art: game_art(&config),
            options: config.tracker.tidy(),
        })
    }

    pub(crate) fn change(&self, app: &AppHandle, change: &Change) {
        let changed = (self.0.lock().unwrap().as_mut()).is_some_and(|held| held.change(change));
        if changed {
            self.emit(app);
        }
    }

    /// Takes what the game holds as a live session attached to it, which
    /// no change reports: what Link got or spent while nothing watched and
    /// no autosave since. At the title screen the game holds defaults, so
    /// the save's grid stays.
    pub(crate) fn attached(&self, app: &AppHandle, base: &Baseline) {
        if !base.in_play {
            return;
        }
        let Ok(config) = Config::load() else {
            return;
        };
        if let Ok(mut items) = self.grid(app, &config) {
            (items.as_mut().expect("just built")).fill(base.flags(), |h| base.scalar(h));
            drop(items);
            self.emit(app);
        }
    }

    /// Tells every window, so the tab and the pop out never disagree.
    pub(crate) fn emit(&self, app: &AppHandle) {
        if let Ok(state) = self.state(app) {
            let _ = ItemsEvent(state).emit(app);
        }
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn items_state(app: AppHandle) -> Res<ItemsState> {
    blocking(move || app.state::<Items>().state(&app)).await
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn items_options(app: AppHandle, options: TrackerOptions) -> Res<()> {
    blocking(move || {
        let config = Config {
            tracker: options.tidy(),
            ..Config::load()?
        };
        config.save()?;
        app.state::<Items>().emit(&app);
        Ok(())
    })
    .await
}

/// The window OBS captures: the whole grid, from `tauri.conf.json`.
const TRACKER: &str = "tracker";
/// A section's own window starts with this, so `section-Masks` is Masks.
const SECTION: &str = "section-";

/// The label of a section's own window.
pub(crate) fn section_label(section: Section) -> String {
    format!("{SECTION}{section:?}")
}

/// Opens the items pop out: the whole grid, or one section on its own.
#[tauri::command]
#[specta::specta]
pub(crate) async fn items_pop_out(app: AppHandle, section: Option<Section>) -> Res<()> {
    match section {
        None => crate::pop_out(&app, TRACKER),
        Some(section) => pop_out_section(&app, section),
    }
}

/// Opens a section's window, built from the tracker's `tauri.conf.json`
/// entry with only its label changed, or brings it forward. It starts
/// hidden, and the window shows itself once it's back where it last sat, so
/// it never lands at the tracker's spot and jumps.
fn pop_out_section(app: &AppHandle, section: Section) -> Res<()> {
    let label = section_label(section);
    if let Some(window) = app.get_webview_window(&label) {
        return window.set_focus().map_err(|e| e.to_string());
    }
    let mut config = crate::window_config(app, TRACKER)?.clone();
    config.label = label;
    config.visible = false;
    tauri::WebviewWindowBuilder::from_config(app, &config)
        .and_then(|b| b.build())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_gets_a_label_of_its_own() {
        assert_eq!(section_label(Section::Stones), "section-Stones");
        for section in Section::ALL {
            let label = section_label(section);
            assert!(label.starts_with(SECTION), "{label}");
            assert!(!label.contains(' '), "{label}");
        }
    }
}
