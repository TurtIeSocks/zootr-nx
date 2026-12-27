//! The measuring tool (measuring tools spec): one distance between two
//! points, each where Link really stood or clicked on the map, kept here so
//! the dev panel's window and the map show the same one. Gone once the app
//! closes.

use std::sync::Mutex;

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr_derive::nav::abilities::{self, Abilities};
use zootr_live::dev::on_map::OnMap;

use crate::dev_panel::dev_game;
use crate::{Res, blocking, map};

/// One end of a measurement, and where the map draws it.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct MeasureEnd {
    /// The map whose picture draws it, by Banc param name.
    map: String,
    /// x, y (up), z in m. One clicked on the flat map has no height: its y
    /// is not a number.
    at: [f32; 3],
    /// In a dungeon, its floor.
    floor: Option<String>,
    /// The room plan it stands in, if any.
    room: Option<String>,
}

impl MeasureEnd {
    /// Where the map draws Link.
    fn link(here: OnMap) -> Self {
        Self {
            map: here.map,
            at: here.at,
            floor: here.floor,
            room: here.room,
        }
    }
}

/// An end clicked on the map.
#[derive(Clone, Debug, Deserialize, Type)]
pub(crate) struct MeasureClick {
    /// x, y (up), z in m: no y from the flat map, which has no heights.
    at: (f32, Option<f32>, f32),
    floor: Option<String>,
    room: Option<String>,
}

impl MeasureClick {
    fn end(self, map: &str) -> MeasureEnd {
        let (x, y, z) = self.at;
        MeasureEnd {
            map: map.to_owned(),
            at: [x, y.unwrap_or(f32::NAN), z],
            floor: self.floor,
            room: self.room,
        }
    }
}

/// Where Link stood when asked.
#[derive(Clone, Debug, PartialEq)]
struct Stood {
    map: String,
    child: bool,
    end: MeasureEnd,
}

/// The distance being measured, or measured.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct Measured {
    /// The map both ends are on, by Banc param name.
    map: String,
    /// Link's age at the start, or the map's it was drawn on.
    child: bool,
    /// Its ends were clicked on the map, not read from the game.
    drawn: bool,
    /// Where it starts.
    from: MeasureEnd,
    /// Where it stopped: `None` while it runs.
    to: Option<MeasureEnd>,
}

impl Measured {
    fn start(s: Stood) -> Self {
        Self {
            map: s.map,
            child: s.child,
            drawn: false,
            from: s.end,
            to: None,
        }
    }

    /// One drawn on `map`, from click to click.
    fn draw(map: String, child: bool, from: MeasureClick, to: MeasureClick) -> Self {
        Self {
            child,
            drawn: true,
            from: from.end(&map),
            to: Some(to.end(&map)),
            map,
        }
    }

    /// Ends where Link stands, on the map it started on.
    fn stop(&mut self, s: Stood) -> anyhow::Result<()> {
        ensure!(
            s.map == self.map,
            "Link is in {}, and this started in {}. Go back there, or clear it",
            s.map,
            self.map
        );
        self.to = Some(s.end);
        Ok(())
    }
}

/// The measurement, if one was started.
#[derive(Default)]
pub(crate) struct Tape(Mutex<Option<Measured>>);

/// The measurement changed: what it is now.
#[derive(Clone, Serialize, Type)]
pub(crate) struct MeasureChanged(Option<Measured>);

impl tauri_specta::Event for MeasureChanged {
    const NAME: &'static str = "measure-changed";
}

/// Changes the measurement and tells every window.
fn change(
    app: &AppHandle,
    by: impl FnOnce(&mut Option<Measured>) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let tape = app.state::<Tape>();
    // Told while held, so two changes are told in the order they came.
    let mut now = tape.0.lock().unwrap();
    by(&mut now)?;
    MeasureChanged(now.clone()).emit(app)?;
    Ok(())
}

/// Where Link stands now, asked of the game and not kept from a poll.
fn stood(app: &AppHandle) -> anyhow::Result<Stood> {
    let state = dev_game()?.state()?;
    ensure!(
        !state.loading,
        "The game is loading. Try again once it's done"
    );
    Ok(Stood {
        map: state.map,
        child: state.child,
        end: MeasureEnd::link(map::here(app)?),
    })
}

/// What each of Link's abilities reaches, at each age.
#[tauri::command]
#[specta::specta]
pub(crate) fn abilities() -> Abilities {
    abilities::abilities()
}

/// The measurement as it is, for a window that just opened.
#[tauri::command]
#[specta::specta]
pub(crate) fn measured(tape: tauri::State<Tape>) -> Option<Measured> {
    tape.0.lock().unwrap().clone()
}

/// Starts a measurement where Link stands, in place of the last.
#[tauri::command]
#[specta::specta]
pub(crate) async fn measure_start(app: AppHandle) -> Res<()> {
    blocking(move || {
        let start = Measured::start(stood(&app)?);
        change(&app, |m| {
            *m = Some(start);
            Ok(())
        })
    })
    .await
}

/// Stops the measurement where Link stands. One refused keeps running.
#[tauri::command]
#[specta::specta]
pub(crate) async fn measure_stop(app: AppHandle) -> Res<()> {
    blocking(move || {
        let end = stood(&app)?;
        change(&app, |m| {
            m.as_mut().context("Nothing is being measured")?.stop(end)
        })
    })
    .await
}

/// Takes a measurement drawn on the map, in place of the last.
#[tauri::command]
#[specta::specta]
pub(crate) async fn measure_draw(
    app: AppHandle,
    map: String,
    child: bool,
    from: MeasureClick,
    to: MeasureClick,
) -> Res<()> {
    blocking(move || {
        change(&app, |m| {
            *m = Some(Measured::draw(map, child, from, to));
            Ok(())
        })
    })
    .await
}

/// Drops the measurement.
#[tauri::command]
#[specta::specta]
pub(crate) async fn measure_clear(app: AppHandle) -> Res<()> {
    blocking(move || {
        change(&app, |m| {
            *m = None;
            Ok(())
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(map: &str, x: f32) -> Stood {
        Stood {
            map: map.into(),
            child: true,
            end: MeasureEnd {
                map: map.into(),
                at: [x, 1.0, 2.0],
                floor: None,
                room: None,
            },
        }
    }

    #[test]
    fn it_runs_from_where_link_stood_to_where_he_stands() {
        let mut m = Measured::start(at("FakeHill_Child", 0.0));
        assert_eq!((m.from.at, &m.to), ([0.0, 1.0, 2.0], &None));
        m.stop(at("FakeHill_Child", 3.0)).unwrap();
        assert_eq!(m.to.unwrap().at, [3.0, 1.0, 2.0]);
    }

    #[test]
    fn a_stop_on_another_map_is_refused_and_keeps_the_start() {
        let mut m = Measured::start(at("FakeHill_Child", 0.0));
        let before = m.clone();
        let why = m.stop(at("FakeTemple", 3.0)).unwrap_err().to_string();
        assert!(why.contains("FakeTemple"), "{why}");
        assert_eq!(m, before);
    }

    #[test]
    fn one_drawn_on_the_map_has_floors_and_the_heights_it_was_given() {
        let click = |x, y, floor: &str| MeasureClick {
            at: (x, y, 2.0),
            floor: Some(floor.into()),
            room: None,
        };
        let m = Measured::draw(
            "FakeTemple".into(),
            false,
            click(1.0, None, "B1"),
            click(4.0, Some(3.0), "1F"),
        );
        let sent = serde_json::to_value(&m).unwrap();
        assert_eq!(sent["drawn"], true);
        assert_eq!(sent["from"]["at"], serde_json::json!([1.0, null, 2.0]));
        assert_eq!(sent["to"]["at"], serde_json::json!([4.0, 3.0, 2.0]));
        assert_eq!(sent["to"]["floor"], "1F");
        assert_eq!(sent["to"]["map"], "FakeTemple");
    }
}
