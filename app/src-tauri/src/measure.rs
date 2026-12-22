//! The measuring tool (measuring tools spec): one distance between two
//! points of the game, each where Link really stood, kept here so the dev
//! panel's window and the map show the same one. Gone once the app closes.

use std::sync::Mutex;

use anyhow::{Context, ensure};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr_live::nav::abilities::{self, Abilities};

use crate::dev_panel::dev_game;
use crate::{Res, blocking};

/// Where Link stood when asked.
#[derive(Clone, Debug, PartialEq)]
struct Stood {
    map: String,
    child: bool,
    at: [f32; 3],
}

/// The distance being measured, or measured.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct Measured {
    /// The map both ends are on, by Banc param name.
    map: String,
    /// Link's age at the start.
    child: bool,
    /// Where it starts: x, y (up), z in m.
    from: [f32; 3],
    /// Where it stopped: `None` while it runs.
    to: Option<[f32; 3]>,
}

impl Measured {
    fn start(s: Stood) -> Self {
        Self {
            map: s.map,
            child: s.child,
            from: s.at,
            to: None,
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
        self.to = Some(s.at);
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
fn stood() -> anyhow::Result<Stood> {
    let dev = dev_game()?;
    let state = dev.state()?;
    ensure!(
        !state.loading,
        "The game is loading. Try again once it's done"
    );
    let at = dev.link()?;
    Ok(Stood {
        map: state.map,
        child: state.child,
        at,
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
        let start = Measured::start(stood()?);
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
        let end = stood()?;
        change(&app, |m| {
            m.as_mut().context("Nothing is being measured")?.stop(end)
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
            at: [x, 1.0, 2.0],
        }
    }

    #[test]
    fn it_runs_from_where_link_stood_to_where_he_stands() {
        let mut m = Measured::start(at("FakeHill_Child", 0.0));
        assert_eq!((m.from, m.to), ([0.0, 1.0, 2.0], None));
        m.stop(at("FakeHill_Child", 3.0)).unwrap();
        assert_eq!(m.to, Some([3.0, 1.0, 2.0]));
    }

    #[test]
    fn a_stop_on_another_map_is_refused_and_keeps_the_start() {
        let mut m = Measured::start(at("FakeHill_Child", 0.0));
        let before = m.clone();
        let why = m.stop(at("FakeTemple", 3.0)).unwrap_err().to_string();
        assert!(why.contains("FakeTemple"), "{why}");
        assert_eq!(m, before);
    }
}
