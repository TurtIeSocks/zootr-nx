//! The black screen rescue in the app: an error line in the log as one
//! happens, and the save editor's record with the issue to file.

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::history::History;
use zootr::rescue::record::{Follow, Issue, Record};
use zootr::savefile::Change;
use zootr::share;

use crate::romfs;

/// How long after the count goes up to read the record: the stuck arrival
/// changes in the same frame, but its rows may come after the count's.
const SETTLE: Duration = Duration::from_secs(1);

/// The record as the live game's changes leave it.
#[derive(Default)]
pub(crate) struct Rescues(Mutex<Follow>);

impl Rescues {
    /// Takes one change, and logs a new rescue once its record settles.
    pub(crate) fn change(&self, app: &AppHandle, c: &Change) {
        if !self.0.lock().unwrap().take(c) {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(SETTLE);
            let record = app.state::<Rescues>().0.lock().unwrap().record().clone();
            log::error!("{}", Seed::installed(&record).line(&record));
        });
    }
}

/// The installed seed, as a rescue's report names it.
struct Seed {
    called: String,
    share: String,
    exit: Option<String>,
}

impl Seed {
    /// The installed seed and the exit in it that led to `r`'s stuck
    /// arrival. Whatever can't be read is left out, never the line.
    fn installed(r: &Record) -> Self {
        let read = || -> anyhow::Result<Self> {
            let history = History::load()?;
            let entry = history.installed_entry()?;
            let doors = history.installed_report()?.entrances;
            Ok(Self {
                called: entry.called(),
                share: share::encode(entry.brief.seed, &entry.settings, &entry.extras),
                exit: r.exit(&romfs(&Config::load()?)?, &doors)?,
            })
        };
        read().unwrap_or_else(|e| {
            log::debug!("A rescue's seed couldn't be read: {e:#}");
            Self {
                called: "the installed seed".into(),
                share: "unknown".into(),
                exit: None,
            }
        })
    }

    fn line(&self, r: &Record) -> String {
        r.line(&self.called, self.exit.as_deref())
    }
}

/// The save editor's rescue: how many, where Link last got stuck and as
/// which age, the exit that led there, and the issue to file.
#[derive(Serialize, Type)]
pub(crate) struct SaveRescue {
    count: i32,
    stuck: String,
    age: &'static str,
    exit: Option<String>,
    issue: Issue,
}

impl SaveRescue {
    pub(crate) fn of(r: &Record) -> Self {
        let seed = Seed::installed(r);
        Self {
            count: r.count,
            stuck: r.stuck(),
            age: r.age(),
            issue: r.issue(&seed.called, &seed.share, seed.exit.as_deref()),
            exit: seed.exit,
        }
    }
}
