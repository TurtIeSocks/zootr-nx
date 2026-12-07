//! Which pop outs are open, kept in `ui.json` so the next launch opens
//! them again. One leaves the list only when it's closed on its own: the
//! app quitting (Quit, or the main window closing them) keeps the list as
//! it stood.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;
use tauri::{AppHandle, Manager};

/// The part of `ui.json` that lists them.
const PART: &str = "pop-outs";

/// The open pop outs' labels, and whether the app is quitting.
#[derive(Default)]
pub(crate) struct Kept {
    open: Mutex<BTreeSet<String>>,
    quitting: AtomicBool,
}

impl Kept {
    /// `label` opened.
    pub(crate) fn opened(&self, app: &AppHandle, label: &str) {
        let mut open = self.open.lock().unwrap();
        if open.insert(label.to_string()) {
            save(app, &open);
        }
    }

    /// `label` was closed, which it stays at the next launch unless the
    /// app is quitting.
    pub(crate) fn closed(&self, app: &AppHandle, label: &str) {
        if self.quitting.load(Ordering::Relaxed) {
            return;
        }
        let mut open = self.open.lock().unwrap();
        if open.remove(label) {
            save(app, &open);
        }
    }

    /// The app is quitting: the pop outs closing now stay listed.
    pub(crate) fn quit(&self) {
        self.quitting.store(true, Ordering::Relaxed);
    }
}

fn save(app: &AppHandle, open: &BTreeSet<String>) {
    let file = app.state::<crate::ui::UiFile>();
    if let Err(e) = crate::ui::keep(&file, PART, Value::from_iter(open.iter().cloned())) {
        log::warn!("Couldn't keep the open pop outs: {e:#}");
    }
}

/// The labels in `ui.json`'s list. Anything else there reads as none.
fn labels(part: Option<Value>) -> Vec<String> {
    part.and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

/// Opens every pop out that was open when the app last quit.
pub(crate) fn reopen(app: &AppHandle) {
    for label in labels(crate::ui::saved(PART)) {
        if let Err(e) = super::open(app, &label) {
            log::warn!("Couldn't open {label} again at launch: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_list_reads_its_labels_and_anything_else_as_none() {
        assert_eq!(labels(Some(json!(["dev", "minimap"]))), ["dev", "minimap"]);
        assert!(labels(None).is_empty());
        assert!(labels(Some(json!({"dev": true}))).is_empty());
    }
}
