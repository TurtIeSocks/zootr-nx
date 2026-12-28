//! Looks at the logic files on disk while a window's dev map is open, on a
//! thread of its own, and tells the windows when they changed
//! ([`DevLogicChanged`]).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_specta::Event as _;
use zootr_logic::rules::data;

use super::on_disk;
use super::undo::Edits;

/// How often the files are looked at.
const EVERY: Duration = Duration::from_millis(500);

/// The logic files on disk changed: time to read them again.
#[derive(Clone, Serialize, Type)]
pub(crate) struct DevLogicChanged;

impl tauri_specta::Event for DevLogicChanged {
    const NAME: &'static str = "dev-logic-changed";
}

/// The windows whose dev map is open.
#[derive(Default)]
pub(crate) struct Watched(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// By label.
    windows: BTreeSet<String>,
    /// The thread that looks is up.
    looking: bool,
}

impl Watched {
    /// Whether a window that asked is still open. With none the thread
    /// that asks is done.
    fn wanted(&self, app: &AppHandle) -> bool {
        let mut inner = zootr_game::lock(&self.0);
        inner
            .windows
            .retain(|label| app.get_webview_window(label).is_some());
        inner.looking = !inner.windows.is_empty();
        inner.looking
    }
}

/// Looks at the logic files on disk for the calling window from now on,
/// or no more. While any window asks, a change to them sends
/// [`DevLogicChanged`].
#[tauri::command]
#[specta::specta]
pub(crate) fn dev_logic_watch(app: AppHandle, window: WebviewWindow, on: bool) {
    let Some(dir) = on_disk() else { return };
    let watched = app.state::<Watched>();
    let mut inner = zootr_game::lock(&watched.0);
    if !on {
        inner.windows.remove(window.label());
        return;
    }
    inner.windows.insert(window.label().to_owned());
    if !inner.looking {
        inner.looking = true;
        let app = app.clone();
        std::thread::spawn(move || look(&app, &dir));
    }
}

/// Looks until no window asks. The first look tells the windows too: a file
/// saved while they first read may have been missed.
fn look(app: &AppHandle, dir: &Path) {
    let mut seen = None;
    loop {
        std::thread::sleep(EVERY);
        if !app.state::<Watched>().wanted(app) {
            return;
        }
        // A save of many zones writes a file for each: it's one change, once
        // it's done.
        if app.state::<Edits>().busy() {
            continue;
        }
        // A folder that can't be read is a change too, once.
        let now = data::look(dir).ok();
        if now != seen {
            seen = now;
            let _ = DevLogicChanged.emit(app);
        }
    }
}
