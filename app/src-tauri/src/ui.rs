//! `ui.json`, the windows' view state, beside `config.json`. The frontend
//! owns its shape: each window's part is kept as given under the window's
//! label, and `shared` holds what every window shows: the main window sets
//! all of it (the theme), a pop out only the keys it sends (the warp spot,
//! which the frontend lets any window set). The CLI never reads it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::Context;
use serde::Serialize;
use serde_json::{Map, Value};
use specta::Type;
use tauri::{AppHandle, State, Window};
use tauri_specta::Event as _;
use zootr::config::Config;

use crate::{Res, text};

/// The part every window reads.
const SHARED: &str = "shared";
/// The window that writes the whole shared part.
const MAIN: &str = "main";

/// Held while `ui.json` is read and rewritten, so windows saving at once
/// don't drop each other's parts.
#[derive(Default)]
pub(crate) struct UiFile(Mutex<()>);

/// A window's part of `ui.json`, and the shared part.
#[derive(Serialize, Type)]
pub(crate) struct UiParts {
    own: Option<Value>,
    shared: Option<Value>,
}

/// The shared part changed, so every window follows it.
#[derive(Clone, Serialize, Type)]
pub(crate) struct UiShared(Value);

impl tauri_specta::Event for UiShared {
    const NAME: &'static str = "ui-shared";
}

fn path() -> anyhow::Result<PathBuf> {
    Ok(Config::path()?.with_file_name("ui.json"))
}

/// Every part by label, or none when there is no file yet. A file that
/// doesn't parse reads as none too, so the next save starts it over
/// rather than every load and save failing until it's deleted.
fn read(path: &Path) -> anyhow::Result<Map<String, Value>> {
    match std::fs::read(path) {
        Ok(b) => Ok(serde_json::from_slice(&b).unwrap_or_else(|e| {
            log::warn!("{} doesn't parse, starting it over: {e}", path.display());
            Map::new()
        })),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

fn load(path: &Path, label: &str) -> anyhow::Result<UiParts> {
    let mut parts = read(path)?;
    Ok(UiParts {
        own: parts.remove(label),
        shared: parts.remove(SHARED),
    })
}

/// Rewrites `label`'s part, and the shared part: the whole of it from the
/// main window, only the keys a pop out sends from one. True when the
/// shared part changed, with the shared part as it now stands.
fn save(path: &Path, label: &str, own: Value, shared: Value) -> anyhow::Result<Option<Value>> {
    let mut parts = read(path)?;
    parts.insert(label.to_owned(), own);
    let was = parts.get(SHARED).cloned();
    let now = match (label == MAIN, &was, shared) {
        (true, _, shared) => shared,
        (false, Some(Value::Object(was)), Value::Object(sent)) => {
            let mut now = was.clone();
            now.extend(sent);
            Value::Object(now)
        }
        (false, _, sent) => sent,
    };
    let changed = was.as_ref() != Some(&now);
    if changed {
        parts.insert(SHARED.to_owned(), now.clone());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Written beside it, then moved over it: a quit mid-write leaves the
    // old file whole.
    let part = path.with_extension("json.part");
    std::fs::write(&part, serde_json::to_vec_pretty(&parts)?)
        .with_context(|| format!("writing {}", part.display()))?;
    std::fs::rename(&part, path).with_context(|| format!("writing {}", path.display()))?;
    Ok(changed.then_some(now))
}

/// Keeps `value` as a part of `ui.json` the app writes itself, under a
/// `label` no window has.
pub(crate) fn keep(file: &UiFile, label: &str, value: Value) -> anyhow::Result<()> {
    let _held = file.0.lock().unwrap();
    save(&path()?, label, value, Value::Object(Map::new())).map(drop)
}

/// `label`'s own part of `ui.json` as last saved, if there is one: what a
/// window is built for before its page loads.
pub(crate) fn saved(label: &str) -> Option<Value> {
    load(&path().ok()?, label).ok()?.own
}

/// The calling window's part of `ui.json`, and the shared part.
#[tauri::command]
#[specta::specta]
pub(crate) fn ui_load(window: Window, file: State<UiFile>) -> Res<UiParts> {
    let _held = file.0.lock().unwrap();
    load(&path().map_err(text)?, window.label()).map_err(text)
}

/// Saves the calling window's part and its share of the shared part, and
/// tells every window when the shared part changed.
#[tauri::command]
#[specta::specta]
pub(crate) fn ui_save(
    app: AppHandle,
    window: Window,
    file: State<UiFile>,
    own: Value,
    shared: Value,
) -> Res<()> {
    let _held = file.0.lock().unwrap();
    if let Some(now) = save(&path().map_err(text)?, window.label(), own, shared).map_err(text)? {
        let _ = UiShared(now).emit(&app);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A scratch folder; the test's file is its `ui.json`.
    fn scratch(name: &str) -> scratch::Scratch {
        scratch::dir(&format!("zootr-ui-{name}"))
    }

    #[test]
    fn each_window_keeps_its_own_part() {
        let dir = scratch("parts");
        let path = dir.join("ui.json");
        assert!(load(&path, MAIN).unwrap().own.is_none());
        save(&path, MAIN, json!({"tab": "Live"}), json!({})).unwrap();
        save(&path, "dev", json!({"open": true}), json!({})).unwrap();
        save(&path, MAIN, json!({"tab": "Play"}), json!({})).unwrap();
        assert_eq!(load(&path, "dev").unwrap().own, Some(json!({"open": true})));
        assert_eq!(load(&path, MAIN).unwrap().own, Some(json!({"tab": "Play"})));
    }

    #[test]
    fn the_main_window_sets_the_shared_part_and_a_pop_out_its_keys() {
        let dir = scratch("shared");
        let path = dir.join("ui.json");
        let dark = json!({"theme": "dark", "warpSpot": "auto"});
        assert_eq!(
            save(&path, MAIN, json!({}), dark.clone()).unwrap(),
            Some(dark.clone())
        );
        assert_eq!(save(&path, MAIN, json!({}), dark.clone()).unwrap(), None);
        // A pop out sends only the keys any window sets: the rest stand.
        let top = json!({"theme": "dark", "warpSpot": "top"});
        assert_eq!(
            save(&path, "dev", json!({}), json!({"warpSpot": "top"})).unwrap(),
            Some(top.clone())
        );
        assert_eq!(
            save(&path, "dev", json!({}), json!({"warpSpot": "top"})).unwrap(),
            None
        );
        assert_eq!(load(&path, "tracker").unwrap().shared, Some(top));
    }

    #[test]
    fn a_file_cut_short_starts_over() {
        let dir = scratch("cut");
        let path = dir.join("ui.json");
        save(&path, MAIN, json!({"tab": "Live"}), json!({})).unwrap();
        std::fs::write(&path, "{\"main\": {\"ta").unwrap();
        assert!(load(&path, MAIN).unwrap().own.is_none());
        save(&path, MAIN, json!({"tab": "Play"}), json!({})).unwrap();
        assert_eq!(load(&path, MAIN).unwrap().own, Some(json!({"tab": "Play"})));
        assert!(!path.with_extension("json.part").exists());
    }
}
