//! The Live tab: its recording sessions, and the commands it labels,
//! marks and mutes values with.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event as _;
use zootr_game::gamedata::GameData;
use zootr_game::logging;
use zootr_game::saved;
use zootr_game::savefile::Change;
use zootr_live::recorder::{self, Ask, Event, Hub, LiveStatus, Numbered, Snapshot, Source, Watch};
use zootr_services::config::{Config, Target};
use zootr_services::history::{History, now};
use zootr_services::playthroughs::Runs;

use crate::checks::Checks;
use crate::items::Items;
use crate::rescue::Rescues;
use crate::timeline::VisitEvent;
use crate::{Res, held, text};

/// Every Live tab event, to whichever page is listening.
#[derive(Clone, Serialize, Type)]
pub(crate) struct LiveEvent(Numbered);

impl tauri_specta::Event for LiveEvent {
    const NAME: &'static str = "live-event";
}

/// The Live tab's sessions, and the GameData names they show, loaded once
/// a dump.
pub(crate) struct Live {
    gd: Mutex<Option<(PathBuf, Arc<GameData>)>>,
    hub: Arc<Hub>,
    watch: Mutex<Option<Watch>>,
    /// The run open in the main window, whose target the watch follows.
    open: Mutex<Option<String>>,
}

impl Live {
    pub(crate) fn new(app: AppHandle) -> Self {
        let attached = app.clone();
        Self {
            gd: Mutex::default(),
            hub: Hub::new(
                move |n| {
                    match &n.event {
                        Event::Row { change, .. } => {
                            app.state::<Checks>().change(&app, change);
                            app.state::<Items>().change(&app, change);
                            visited(&app, change);
                            app.state::<Rescues>().change(&app, change);
                        }
                        Event::Status { status } => log_status(status),
                        _ => {}
                    }
                    let _ = LiveEvent(n.clone()).emit(&app);
                },
                move |base| {
                    attached.state::<Checks>().attached(&attached, base);
                    attached.state::<Items>().attached(&attached, base);
                },
            ),
            watch: Mutex::default(),
            open: Mutex::default(),
        }
    }

    pub(crate) fn gamedata(&self, config: &Config) -> anyhow::Result<Arc<GameData>> {
        held(&self.gd, config.dump(), || {
            GameData::named(&config.romfs()?)
        })
    }

    /// GameData, if something loaded it already.
    pub(crate) fn loaded(&self) -> Option<Arc<GameData>> {
        crate::lock_fresh(&self.gd)
            .as_ref()
            .map(|(_, gd)| gd.clone())
    }

    /// The target whose game is being recorded, if one is.
    pub(crate) fn recorded(&self) -> Option<String> {
        self.hub.recorded()
    }

    /// The target the watch follows: the one it records next.
    pub(crate) fn watched(&self) -> anyhow::Result<Target> {
        let run = crate::lock_kept(&self.open).clone();
        let runs = run.as_ref().map(|_| Runs::load()).transpose()?;
        target_of(&Config::load()?, runs.as_ref(), run.as_deref())
    }

    /// Records the open run's target whenever it runs, or outside a run
    /// the picked target, for as long as the app is open.
    pub(crate) fn watch(&self, app: &AppHandle) -> anyhow::Result<()> {
        let watching = app.clone();
        let app = app.clone();
        // GameData, with the tracker and the inventory ready before the
        // first row, so no flip is missed.
        let ready = move || {
            let gd = app.state::<Live>().gamedata(&Config::load()?);
            if let Err(e) = app.state::<Checks>().live(&app) {
                log::debug!("Tracker not ready for the game: {e:#}");
            }
            if let Err(e) = app.state::<Items>().live(&app) {
                log::debug!("Inventory not ready for the game: {e:#}");
            }
            gd
        };
        let target = move || watching.state::<Live>().watched();
        let logs = logging::logs()?;
        *crate::lock_kept(&self.watch) = Some(Watch::start(self.hub.clone(), ready, target, logs));
        Ok(())
    }
}

/// Run `run`'s target in `runs`, or with none open the picked one.
fn target_of(config: &Config, runs: Option<&Runs>, run: Option<&str>) -> anyhow::Result<Target> {
    let (Some(runs), Some(id)) = (runs, run) else {
        return config.target();
    };
    Ok(config.named(&runs.get(id)?.target)?.clone())
}

/// The map name's hash, the value that says where Link is.
const MAP: u32 = saved::MAP.id();

/// The map `change` took the map name, whose hash is `map`, to, when it's
/// one: not the empty name a load passes through.
fn arrived(change: &Change, map: u32) -> Option<&str> {
    if change.hash != map {
        return None;
    }
    let (_, now) = change.change.rsplit_once(" -> ")?;
    let map = now.strip_prefix('"')?.strip_suffix('"')?;
    (!map.is_empty()).then_some(map)
}

/// Keeps a visit to the map `change` arrived in, in the seed of the run
/// playing, and tells the Timeline page when it's a new one.
fn visited(app: &AppHandle, change: &Change) {
    let Some(map) = arrived(change, MAP) else {
        return;
    };
    let Some(id) = app.state::<Checks>().live_seed() else {
        return;
    };
    let at = now();
    let kept = History::edit(|h| h.visit(id, map, at));
    match kept {
        Ok(true) => _ = VisitEvent(map.to_owned()).emit(app),
        Ok(false) => {}
        Err(e) => log::warn!("No visit to {map} was kept: {e:#}"),
    }
}

/// The game's connection, for the app's log.
fn log_status(status: &LiveStatus) {
    let (what, why) = match status {
        LiveStatus::Waiting { reason } => ("waiting", reason.as_deref()),
        LiveStatus::Attaching { reason } => ("connecting", Some(reason.as_str())),
        LiveStatus::Recording { session } => match session.source {
            Source::Live => ("recording", None),
            Source::Saves => ("recording from autosaves", session.reason.as_deref()),
        },
    };
    match why {
        Some(why) => log::info!("Game: {what} ({why})"),
        None => log::info!("Game: {what}"),
    }
}

/// Follow run `run`'s target from now on, the one the main window opened,
/// or the picked target with none.
#[tauri::command]
#[specta::specta]
pub(crate) fn live_follow(live: State<Live>, run: Option<String>) {
    *crate::lock_kept(&live.open) = run;
}

/// Where the Live tab picks up after a reload.
#[tauri::command]
#[specta::specta]
pub(crate) fn live_state(live: State<Live>) -> Snapshot {
    live.hub.snapshot()
}

/// Label an unnamed value, or drop its label for an empty one.
#[tauri::command]
#[specta::specta]
pub(crate) fn live_label(live: State<Live>, hash: u32, label: String) -> Res<()> {
    zootr_game::labels::set(&zootr_game::labels::path().map_err(text)?, hash, &label)
        .map_err(text)?;
    if let Some(gd) = live.loaded() {
        gd.set_label(hash, &label);
    }
    Ok(())
}

/// Mark the session's log with what happened. Blank marks it "Mark".
#[tauri::command]
#[specta::specta]
pub(crate) fn live_mark(live: State<Live>, what: String) -> Res<()> {
    live.hub.ask(Ask::Mark(what)).map_err(text)
}

/// Leave a value out of the session from now on.
#[tauri::command]
#[specta::specta]
pub(crate) fn live_mute(live: State<Live>, hash: u32) -> Res<()> {
    live.hub.ask(Ask::Mute(hash)).map_err(text)
}

#[cfg(test)]
mod tests {
    use zootr_services::playthroughs::Kind;

    use super::*;

    #[test]
    fn the_watch_follows_the_open_runs_target_else_the_picked_one() {
        let dir = scratch::dir("zootr-app-live-follow");
        let target = |name: &str| {
            let t =
                serde_json::json!({ "name": name, "app": "/nowhere", "mod_dir": dir.join(name) });
            serde_json::from_value(t).unwrap()
        };
        let config = Config {
            targets: vec![target("FakePicked"), target("FakeOther")],
            ..Default::default()
        };
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let made = runs.create(&config, "FakeOther", "", "", Kind::Standard);
        let id = made.unwrap().id.clone();
        let name = |run| target_of(&config, Some(&runs), run).unwrap().name;
        assert_eq!(name(Some(&id)), "FakeOther");
        assert_eq!(name(None), "FakePicked");
        assert!(target_of(&config, Some(&runs), Some("gone")).is_err());
    }

    fn change(hash: u32, change: &str) -> Change {
        Change {
            hash,
            name: String::new(),
            label: None,
            kind: "String".into(),
            change: change.into(),
        }
    }

    #[test]
    fn only_the_map_name_arriving_somewhere_is_a_visit() {
        let map = 0x1234;
        assert_eq!(
            arrived(&change(map, r#""" -> "FakeHill_Child""#), map),
            Some("FakeHill_Child")
        );
        assert_eq!(
            arrived(&change(map, r#""FakeHill_Child" -> "FakeDale_Adult""#), map),
            Some("FakeDale_Adult")
        );
        // A load empties the name before it fills.
        assert_eq!(
            arrived(&change(map, r#""FakeHill_Child" -> """#), map),
            None
        );
        assert_eq!(
            arrived(&change(map ^ 1, r#""" -> "FakeHill_Child""#), map),
            None
        );
    }
}
