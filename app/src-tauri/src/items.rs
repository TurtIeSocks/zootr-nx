//! The Items tab and its pop out: what Link has in a run, from the live
//! game while the run plays, else from its last save.

use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr::config::Config;
use zootr::goals::{GoalLine, Strip};
use zootr::hearts::{self, Hearts};
use zootr::history::History;
use zootr::inventory::{self, Cell, Inventory, Section, TrackerOptions};
use zootr::savefile::Change;
use zootr::tracker::{self, Flag};
use zootr_live::live::Baseline;

use crate::live_tab::Live;
use crate::tracked::{self, Tracked};
use crate::{Res, blocking, game_art, romfs};

/// What the Items tab and the pop out draw.
#[derive(Clone, Serialize, Type)]
pub(crate) struct ItemsState {
    /// The run it's for, when there's one.
    run: Option<String>,
    cells: Vec<Cell>,
    /// Each gate's goal and how far Link is, above the grid.
    goals: Vec<GoalLine>,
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

/// What Link has: the run playing's grid, kept current by the watcher's
/// rows, and the last run shown that isn't playing, read from its save.
#[derive(Default)]
pub(crate) struct Items(Mutex<Grids>);

#[derive(Default)]
struct Grids {
    live: Option<Grid>,
    saved: Option<Grid>,
}

/// One run's grid, and the heart checks that count its hearts.
struct Grid {
    run: Option<String>,
    seed: Option<u32>,
    /// The stamp of the save it was read from, for a run not playing.
    from: Option<u64>,
    inv: Inventory,
    hearts: Hearts,
    strip: Strip,
}

impl Grid {
    /// `tracked`'s grid and heart checks, filled from its last save (its
    /// stamp `from`). With no run, an empty grid.
    fn build(
        app: &AppHandle,
        config: &Config,
        tracked: Option<&Tracked>,
        from: Option<u64>,
    ) -> anyhow::Result<Self> {
        let gd = app.state::<Live>().gamedata(config)?;
        let romfs = romfs(config)?;
        let mut inv = Inventory::new(&romfs)?;
        let seed = tracked.and_then(|t| t.seed);
        let report = seed.map(|id| History::load()?.report(id)).transpose()?;
        let (spots, start) = report
            .as_ref()
            .map_or((&[][..], &[][..]), |r| (&r.spots[..], &r.start.items[..]));
        let hearts = Hearts::new(&gd, &hearts::vanilla(&romfs)?, spots, start)?;
        let listed = report.as_ref().map_or(&[][..], |r| &r.key_rings[..]);
        inv.set_rings(&romfs, listed)?;
        let goals = report.as_ref().map_or(&[][..], |r| &r.goals[..]);
        let strip = Strip::new(inv.gamedata(), goals);
        let mut built = Self {
            run: tracked.map(|t| t.run.clone()),
            seed,
            from,
            inv,
            hearts,
            strip,
        };
        match tracked.map(Tracked::last_save).transpose()?.flatten() {
            Some((_, save)) => built.fill(tracker::in_save(&save), inventory::in_save(&save)),
            None => _ = built.inv.set_counts(built.hearts.counts()),
        }
        Ok(built)
    }

    /// Takes what Link has from a save or a running game: its flags and
    /// its one-word values.
    fn fill(&mut self, flag: impl Fn(Flag) -> bool, value: impl Fn(u32) -> Option<u32>) {
        self.inv.load(&value);
        self.strip.load(&value);
        self.hearts.load(flag, &value);
        self.inv.set_counts(self.hearts.counts());
    }

    /// Takes one change the watcher saw. True when the grid changed.
    fn change(&mut self, change: &Change) -> bool {
        let held = self.inv.change(change);
        let counted = self.hearts.change(change) && self.inv.set_counts(self.hearts.counts());
        let goals = self.strip.change(change);
        held || counted || goals
    }

    fn state(&self, config: &Config) -> ItemsState {
        ItemsState {
            run: self.run.clone(),
            cells: self.inv.cells(),
            goals: self.strip.lines(),
            game_art: game_art(config),
            options: config.tracker.clone().tidy(),
        }
    }
}

impl Items {
    /// The grids, built again from the save after a panic poisoned them.
    fn grids(&self) -> MutexGuard<'_, Grids> {
        crate::lock_fresh(&self.0)
    }

    /// Run `run`'s grid, or with none the run playing's, else the run
    /// played last's, built if it isn't held yet.
    pub(crate) fn state(&self, app: &AppHandle, run: Option<&str>) -> anyhow::Result<ItemsState> {
        let config = Config::load()?;
        let tracked = tracked::tracked(run, &History::load()?)?;
        let playing = tracked.as_ref().is_some_and(|t| t.playing);
        let from = (tracked.as_ref())
            .filter(|t| !t.playing)
            .and_then(Tracked::save_stamp);
        let run = tracked.as_ref().map(|t| t.run.clone());
        let seed = tracked.as_ref().and_then(|t| t.seed);
        let mut grids = self.grids();
        let slot = match playing {
            true => &mut grids.live,
            false => &mut grids.saved,
        };
        let kept = (slot.as_ref())
            .is_some_and(|g| g.run == run && g.seed == seed && (playing || g.from == from));
        if !kept {
            *slot = Some(Grid::build(app, &config, tracked.as_ref(), from)?);
        }
        Ok(slot.as_ref().expect("just built").state(&config))
    }

    pub(crate) fn change(&self, app: &AppHandle, change: &Change) {
        let mut grids = self.grids();
        let Some(grid) = grids.live.as_mut() else {
            return;
        };
        if !grid.change(change) {
            return;
        }
        if let Ok(config) = Config::load() {
            let _ = ItemsEvent(grid.state(&config)).emit(app);
        }
    }

    /// Takes what the game holds as a live session attached to it, which
    /// no change reports: what Link got or spent while nothing watched and
    /// no autosave since. At the title screen the game holds defaults, so
    /// the save's grid stays.
    pub(crate) fn attached(&self, app: &AppHandle, base: &Baseline) {
        if let Err(e) = self.live(app) {
            log::debug!("Inventory not ready for the game: {e:#}");
        }
        if !base.in_play {
            return;
        }
        if let Some(grid) = &mut self.grids().live {
            grid.fill(base.flags(), |h| base.scalar(h));
        }
        self.emit(app);
    }

    /// Builds the run playing's grid, if it isn't held already.
    pub(crate) fn live(&self, app: &AppHandle) -> anyhow::Result<()> {
        match tracked::playing()? {
            Some((run, _)) => self.state(app, Some(&run)).map(drop),
            None => Ok(()),
        }
    }

    /// Tells every window, so the tab and the pop out never disagree: the
    /// run playing's grid, else the run played last's.
    pub(crate) fn emit(&self, app: &AppHandle) {
        let live = (self.grids().live.as_ref()).and_then(|g| g.run.clone());
        if let Ok(state) = self.state(app, live.as_deref()) {
            let _ = ItemsEvent(state).emit(app);
        }
    }
}

/// Run `run`'s grid, or with none the run playing's, else the run played
/// last's.
#[tauri::command]
#[specta::specta]
pub(crate) async fn items_state(app: AppHandle, run: Option<String>) -> Res<ItemsState> {
    blocking(move || app.state::<Items>().state(&app, run.as_deref())).await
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

/// The label of a section's own window.
pub(crate) fn section_label(section: Section) -> String {
    format!("{}{section:?}", crate::pop_out::SECTION)
}

/// Opens the items pop out: the whole grid, or one section on its own.
#[tauri::command]
#[specta::specta]
pub(crate) async fn items_pop_out(app: AppHandle, section: Option<Section>) -> Res<()> {
    match section {
        None => crate::pop_out::open(&app, TRACKER),
        Some(section) => crate::pop_out::open(&app, &section_label(section)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_gets_a_label_of_its_own() {
        assert_eq!(section_label(Section::Stones), "section-Stones");
        for section in Section::ALL {
            let label = section_label(section);
            assert!(label.starts_with(crate::pop_out::SECTION), "{label}");
            assert!(!label.contains(' '), "{label}");
        }
    }
}
