//! The Items tab and its pop out: what Link has in a run, from the live
//! game while the run plays, else from its last save. A boot's too.

use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr_edits::inventory::{Cell, TrackerOptions};
use zootr_game::savefile::Change;
use zootr_ids::grid::Section;
use zootr_live::live::Baseline;
use zootr_logic::goals::GoalLine;
use zootr_seed::carried::Carried;
use zootr_seed::dog_list::DogLine;
use zootr_services::config::Config;
use zootr_services::history::History;
use zootr_services::playthroughs::Tracked;

use crate::live_tab::Live;
use crate::pop_out::TRACKER;
use crate::tracked::{self, Source};
use crate::{Res, blocking, game_art};

/// What the Items tab and the pop out draw.
#[derive(Clone, Serialize, Type)]
pub(crate) struct ItemsState {
    /// The run it's for, when there's one, or `boot/` and a boot's id.
    run: Option<String>,
    cells: Vec<Cell>,
    /// Each gate's goal and how far Link is, above the grid.
    goals: Vec<GoalLine>,
    /// Each dog, in a seed that lists them, above the grid too.
    dogs: Vec<DogLine>,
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

/// One run's grid.
struct Grid {
    run: Option<String>,
    seed: Option<u32>,
    /// The stamp of the save it was read from, for a run not playing.
    from: Option<u64>,
    carried: Carried,
}

impl Grid {
    /// `tracked`'s grid, filled from its last save (its stamp `from`).
    /// With no run, an empty grid.
    fn build(
        app: &AppHandle,
        config: &Config,
        tracked: Option<&Tracked>,
        from: Option<u64>,
    ) -> anyhow::Result<Self> {
        let gd = app.state::<Live>().gamedata(config)?;
        let seed = tracked.and_then(|t| t.seed);
        let history = History::load()?;
        let report = seed.map(|id| history.report(id)).transpose()?;
        let colors = seed.and_then(|id| history.get(id).ok());
        let colors = colors.map(|e| e.extras.colors.clone()).unwrap_or_default();
        let save = tracked.map(Tracked::last_save).transpose()?.flatten();
        let save = save.as_ref().map(|(_, save)| save);
        Ok(Self {
            run: tracked.map(|t| t.run.clone()),
            seed,
            from,
            carried: Carried::new(&config.romfs()?, &gd, report.as_ref(), &colors, save)?,
        })
    }

    fn state(&self, config: &Config) -> ItemsState {
        ItemsState {
            run: self.run.clone(),
            cells: self.carried.cells(),
            goals: self.carried.goals(),
            dogs: self.carried.dogs(),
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

    /// `source`'s grid, built if it isn't held yet.
    pub(crate) fn state(&self, app: &AppHandle, source: &Source) -> anyhow::Result<ItemsState> {
        let config = Config::load()?;
        let tracked = tracked::tracked(app, source, &History::load()?)?;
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
        if !grid.carried.change(change) {
            return;
        }
        match Config::load() {
            Ok(config) => {
                let _ = ItemsEvent(grid.state(&config)).emit(app);
            }
            Err(e) => log::warn!("The items tracker wasn't updated: {e:#}"),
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
            grid.carried.fill(base.flags(), |h| base.scalar(h));
        }
        self.emit(app);
    }

    /// Builds the run playing's grid, if it isn't held already. With no run
    /// playing none is held.
    pub(crate) fn live(&self, app: &AppHandle) -> anyhow::Result<()> {
        match tracked::playing(app)? {
            Some((run, _)) => self.state(app, &Source::Run(run)).map(drop),
            None => {
                self.grids().live = None;
                Ok(())
            }
        }
    }

    /// Tells every window, so the tab and the pop out never disagree: the
    /// run playing's grid, else the run played last's.
    pub(crate) fn emit(&self, app: &AppHandle) {
        let live = (self.grids().live.as_ref()).and_then(|g| g.run.clone());
        match self.state(app, &live.into()) {
            Ok(state) => {
                let _ = ItemsEvent(state).emit(app);
            }
            Err(e) => log::warn!("The items tracker wasn't updated: {e:#}"),
        }
    }
}

/// `source`'s grid.
#[tauri::command]
#[specta::specta]
pub(crate) async fn items_state(app: AppHandle, source: Source) -> Res<ItemsState> {
    blocking(move || app.state::<Items>().state(&app, &source)).await
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn items_options(app: AppHandle, options: TrackerOptions) -> Res<()> {
    blocking(move || {
        Config::edit(|config| {
            config.tracker = options.tidy();
            Ok(())
        })?;
        app.state::<Items>().emit(&app);
        Ok(())
    })
    .await
}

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
