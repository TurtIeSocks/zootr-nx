//! The black screen rescue in the app: an error line in the log as one
//! happens, and the rescue kept on the History entry of the run playing,
//! where Play shows it with the issue to file. The save can't keep it:
//! the frozen game never autosaves after a rescue.

use std::sync::Mutex;
use std::time::Duration;

use anyhow::Context;
use tauri::{AppHandle, Manager};
use zootr_edits::rescue::record::{Follow, Rescue, Stuck};
use zootr_game::savefile::Change;
use zootr_services::config::Config;
use zootr_services::history::{History, now};

/// How long after the count goes up to read the record: the stuck arrival
/// changes in the same frame, but its rows may come after the count's.
const SETTLE: Duration = Duration::from_secs(1);

/// The rescue as the live game's changes leave it.
#[derive(Default)]
pub(crate) struct Rescues(Mutex<Follow>);

impl Rescues {
    /// Takes one change, and logs and keeps a new rescue once it settles.
    pub(crate) fn change(&self, app: &AppHandle, c: &Change) {
        if !self.0.lock().unwrap().take(c) {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(SETTLE);
            let mut at = app.state::<Rescues>().0.lock().unwrap().at().clone();
            if at.map.is_empty() || at.spot.is_empty() {
                read_arrival(&mut at);
            }
            keep(&app, at);
        });
    }
}

/// Fills in the stuck arrival from the game itself, when its rows haven't
/// come by [`SETTLE`]: a game slow to answer reads delays them (#966).
fn read_arrival(at: &mut Stuck) {
    let read = || -> anyhow::Result<Option<String>> {
        let rescue = crate::dev_panel::dev_game()?.rescue()?;
        Ok(rescue.map(|r| r.failed))
    };
    match read() {
        Ok(Some(failed)) => {
            if let Some((map, spot)) = failed.split_once('/')
                && !map.is_empty()
            {
                (at.map, at.spot) = (map.into(), spot.into());
            }
        }
        Ok(None) => {}
        Err(e) => log::debug!("The rescue's stuck arrival couldn't be read: {e:#}"),
    }
}

/// The exit that led to `at` in seed `id`, its shuffled doors followed.
fn exit(at: &Stuck, id: u32) -> anyhow::Result<Option<String>> {
    let doors = History::load()?.report(id)?.entrances;
    at.exit(&Config::load()?.romfs()?, &doors)
}

/// Logs the rescue at `at` and keeps it on the seed of the run playing.
/// Whatever can't be read is left out, never the line.
fn keep(app: &AppHandle, at: Stuck) {
    let installed = || -> anyhow::Result<(u32, String)> {
        let (_, seed) = crate::tracked::playing(app)?.context("No run is playing")?;
        let id = seed.context("The run playing has no seed")?;
        let history = History::load()?;
        let entry = history.get(id)?;
        Ok((entry.id, entry.called()))
    };
    let (id, called) = match installed() {
        Ok((id, called)) => (Some(id), called),
        Err(e) => {
            log::debug!("A rescue's seed couldn't be read: {e:#}");
            (None, "the seed playing".into())
        }
    };
    let exit = id.and_then(|id| {
        exit(&at, id).unwrap_or_else(|e| {
            log::debug!("The rescue's exit couldn't be read: {e:#}");
            None
        })
    });
    let rescue = Rescue {
        time: now(),
        at,
        exit,
    };
    log::error!("{}", rescue.line(&called));
    if let Some(id) = id
        && let Err(e) = History::edit(|h| h.rescued(id, rescue))
    {
        log::warn!("The rescue wasn't kept on {called}: {e:#}");
    }
}
