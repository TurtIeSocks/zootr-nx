//! The black screen rescue in the app: an error line in the log as one
//! happens, and the rescue kept on the installed seed's History entry,
//! where Play shows it with the issue to file. The save can't keep it:
//! the frozen game never autosaves after a rescue.

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::history::History;
use zootr::rescue::record::{Follow, Rescue, Stuck};
use zootr::savefile::Change;

use crate::checks::now;
use crate::{edit_history, romfs};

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
            let at = app.state::<Rescues>().0.lock().unwrap().at().clone();
            keep(at);
        });
    }
}

/// Logs the rescue at `at` and keeps it on the installed seed. Whatever
/// can't be read is left out, never the line.
fn keep(at: Stuck) {
    let installed = || -> anyhow::Result<(u32, String, Option<String>)> {
        let history = History::load()?;
        let entry = history.installed_entry()?;
        let doors = history.installed_report()?.entrances;
        let exit = at.exit(&romfs(&Config::load()?)?, &doors)?;
        Ok((entry.id, entry.called(), exit))
    };
    let (id, called, exit) = match installed() {
        Ok((id, called, exit)) => (Some(id), called, exit),
        Err(e) => {
            log::debug!("A rescue's seed couldn't be read: {e:#}");
            (None, "the installed seed".into(), None)
        }
    };
    let rescue = Rescue {
        time: now(),
        at,
        exit,
    };
    log::error!("{}", rescue.line(&called));
    if let Some(id) = id
        && let Err(e) = edit_history(|h| h.rescued(id, rescue))
    {
        log::warn!("The rescue wasn't kept on {called}: {e}");
    }
}
