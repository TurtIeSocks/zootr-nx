//! Which run a tracker view shows, and where it reads what Link has: the
//! live game while the run is the one playing, else its last save. A boot
//! an agent started always reads its last save.

use tauri::{AppHandle, Manager};
use zootr_services::boots;
use zootr_services::config::{Config, Target};
use zootr_services::history::History;
use zootr_services::playthroughs::{Runs, Tracked};

use crate::Live;

/// Which seed a tracker view shows.
#[derive(Clone, Debug, serde::Deserialize, specta::Type)]
// One TS name for it: the recorder has a `Source` too.
#[serde(rename = "SeedSource")]
pub(crate) enum Source {
    /// The run playing, else the run played last.
    Installed,
    /// A run, by id.
    Run(String),
    /// A game an agent started, by its folder's name. Read-only.
    Boot(String),
    /// The bench seed, never installed ([`crate::bench`]).
    Bench,
}

impl From<Option<String>> for Source {
    fn from(run: Option<String>) -> Self {
        run.map_or(Source::Installed, Source::Run)
    }
}

/// `source`'s tracker, by `history`, which the caller has loaded for its
/// own use too. The bench seed has no run, so it gives the installed
/// seed's. None when no run has been played.
pub(crate) fn tracked(
    app: &AppHandle,
    source: &Source,
    history: &History,
) -> anyhow::Result<Option<Tracked>> {
    let run = match source {
        Source::Boot(id) => return Ok(Some(Tracked::of_boot(&boots::get(id)?, history))),
        Source::Run(id) => Some(id.as_str()),
        Source::Installed | Source::Bench => None,
    };
    let config = Config::load()?;
    Runs::load()?.tracked(
        &config,
        history,
        run,
        watched_running(app),
        crate::run_saves::viewing,
    )
}

/// Whether a target's game runs and is the one watched: the one being
/// recorded, whichever run is open since, else the one the watch follows. A
/// second game's changes never come in, so its run reads its last save, and
/// the watched game's never land on it.
fn watched_running(app: &AppHandle) -> impl Fn(&Target) -> bool {
    let live = app.state::<Live>();
    let watched = (live.recorded()).or_else(|| live.watched().ok().map(|t| t.name));
    move |target| watched.as_ref() == Some(&target.name) && crate::running::running(target)
}

/// The run playing now in the watched game and its seed's History id, if
/// one does.
pub(crate) fn playing(app: &AppHandle) -> anyhow::Result<Option<(String, Option<u32>)>> {
    let config = Config::load()?;
    let history = History::load()?;
    let runs = Runs::load()?;
    let run = runs.playing_now(&config, &history, watched_running(app));
    Ok(run.map(|r| (r.id.clone(), r.seed_id())))
}
