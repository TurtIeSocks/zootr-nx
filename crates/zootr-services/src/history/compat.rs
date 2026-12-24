//! Reading a history another build saved. Every build (the stable app, a
//! nightly, a source build, the CLI) shares one history folder, so a build
//! can open a history saved by a newer one, holding marks or fields it
//! doesn't know. A field it doesn't know is saved back as it was
//! ([`Entry::other`]). An entry it can't read is kept as written and saved
//! back untouched, and the rest load: one unknown mark never hides the
//! whole history.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Entry, History, store};

/// This build's version, as the index records who saved it.
pub(super) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Seeds this build can't read, kept for the build that can.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Unread {
    /// How many.
    pub seeds: u32,
    /// The build that saved them, when the index says.
    pub by: Option<String>,
}

/// The history in the index `json`. Entries this build can't read go to
/// [`History::foreign`] as written. A history it can't read at all says
/// which build saved it, when that's another.
pub(super) fn read(json: &[u8]) -> Result<History> {
    let mut index: Value = serde_json::from_slice(json)?;
    let by = index
        .get("written_by")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let entries = match index.get_mut("entries") {
        Some(Value::Array(list)) => std::mem::take(list),
        _ => Vec::new(),
    };
    let mut history = History::deserialize(&index).map_err(|e| from(e.into(), by.as_deref()))?;
    for raw in entries {
        match Entry::deserialize(&raw) {
            Ok(entry) => history.entries.push(entry),
            Err(e) => {
                log::warn!("keeping a history entry this build can't read: {e}");
                history.foreign.push(raw);
            }
        }
    }
    Ok(history)
}

/// `e`, saying which build saved the history when it isn't this one.
fn from(e: anyhow::Error, by: Option<&str>) -> anyhow::Error {
    match by.filter(|v| *v != VERSION) {
        Some(v) => e.context(format!(
            "zootr-nx {v} saved this history, and this is {VERSION}: update to read it"
        )),
        None => e,
    }
}

/// The index `history` saves as: its foreign entries back among the rest
/// by id, and the build that saved it. A history keeping foreign entries
/// keeps the newer build's name, which they still need.
pub(super) fn write(history: &History) -> Result<Vec<u8>> {
    let mut index = serde_json::to_value(history)?;
    let by = match (history.foreign.is_empty(), &history.written_by) {
        (false, Some(by)) => by.as_str(),
        _ => VERSION,
    };
    index["written_by"] = by.into();
    if !history.foreign.is_empty() {
        let entries = (index["entries"].as_array_mut()).context("history entries aren't a list")?;
        entries.extend(history.foreign.iter().cloned());
        entries.sort_by_key(|e| e["id"].as_u64());
    }
    Ok(serde_json::to_vec(&index)?)
}

/// The id of a foreign entry, when it has one.
pub(super) fn id(raw: &Value) -> Option<u32> {
    raw["id"].as_u64().and_then(|id| id.try_into().ok())
}

/// Moves the history folder `dir` aside, to a sibling named for the time,
/// so the next load starts a new one: the way out of a history no build
/// at hand can read. An old `history.json` still beside it goes along, or
/// the next load would move that in. Nothing is deleted. Gives where it went.
pub fn set_aside(dir: &Path, now: u32) -> Result<PathBuf> {
    let to = dir.with_file_name(format!("history-set-aside-{now}"));
    // Waits out an edit under way, and makes the folder an old history that
    // never moved in lacks. Let go of before the move: Windows won't move a
    // folder holding an open file.
    drop(store::lock(dir)?);
    let moved = |from: &Path, to: &Path| {
        std::fs::rename(from, to)
            .with_context(|| format!("moving {} to {}", from.display(), to.display()))
    };
    moved(dir, &to)?;
    let old = store::old_file(dir);
    if old.exists() {
        moved(&old, &to.join("history.json"))?;
    }
    Ok(to)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::history::store::report_path;
    use crate::history::store::tests::{filled, settle, temp};

    /// A saved index with seeds 1 and 2, seed 2 holding a mark no build
    /// knows yet.
    fn newer_index() -> Value {
        let mut history = History::default();
        for seed in [1, 2] {
            history.add(
                Default::default(),
                Default::default(),
                Default::default(),
                filled(seed),
            );
        }
        let mut index = serde_json::to_value(&history).unwrap();
        index["entries"][1]["marks"] = json!({ "5": { "kind": "FakeMark" } });
        index["written_by"] = "99.0.0".into();
        index
    }

    #[test]
    fn an_entry_this_build_cant_read_is_kept_and_the_rest_load() {
        let history = read(&serde_json::to_vec(&newer_index()).unwrap()).unwrap();
        assert_eq!(
            history.entries.iter().map(|e| e.id).collect::<Vec<_>>(),
            [1]
        );
        assert_eq!(history.foreign.len(), 1);
        assert_eq!(
            history.unread(),
            Some(Unread {
                seeds: 1,
                by: Some("99.0.0".into())
            })
        );
    }

    #[test]
    fn a_kept_entry_saves_back_as_written_in_its_place() {
        let index = newer_index();
        let history = read(&serde_json::to_vec(&index).unwrap()).unwrap();
        let saved: Value = serde_json::from_slice(&write(&history).unwrap()).unwrap();
        assert_eq!(saved["entries"], index["entries"]);
        assert_eq!(saved["written_by"], "99.0.0");
    }

    /// Every build shares the file: what only a newer one knows of comes
    /// back out as it went in.
    #[test]
    fn what_a_newer_build_added_saves_back() {
        let mut index = newer_index();
        index["entries"][1]["marks"] = json!({});
        index["fake_new"] = json!({ "a": 1 });
        index["entries"][0]["fake_new"] = json!([2]);
        let history = read(&serde_json::to_vec(&index).unwrap()).unwrap();
        assert_eq!(history.entries.len(), 2);
        let saved: Value = serde_json::from_slice(&write(&history).unwrap()).unwrap();
        assert_eq!(saved["fake_new"], index["fake_new"]);
        assert_eq!(saved["entries"][0]["fake_new"], json!([2]));
        assert!(saved["entries"][1].get("fake_new").is_none());
    }

    #[test]
    fn saving_keeps_a_kept_entrys_report() {
        let scratch = temp("kept-report");
        let dir = scratch.to_path_buf();
        store::write_index(&dir, &serde_json::to_vec(&newer_index()).unwrap()).unwrap();
        for id in [1, 2] {
            store::write_report(&dir, id, &filled(id.into())).unwrap();
            settle(&report_path(&dir, id));
        }
        History::load_from(dir.clone()).unwrap().save().unwrap();
        assert!(report_path(&dir, 2).exists());
    }

    #[test]
    fn a_history_this_build_reads_whole_records_this_build() {
        let mut index = newer_index();
        index["entries"][1]["marks"] = json!({});
        let history = read(&serde_json::to_vec(&index).unwrap()).unwrap();
        assert_eq!(history.unread(), None);
        let saved: Value = serde_json::from_slice(&write(&history).unwrap()).unwrap();
        assert_eq!(saved["written_by"], VERSION);
    }

    #[test]
    fn a_new_seed_never_takes_a_kept_entrys_id() {
        let mut history = read(&serde_json::to_vec(&newer_index()).unwrap()).unwrap();
        let id = history
            .add(
                Default::default(),
                Default::default(),
                Default::default(),
                filled(3),
            )
            .id;
        assert_eq!(id, 3);
    }

    #[test]
    fn a_history_unread_whole_names_the_build_that_saved_it() {
        let mut index = newer_index();
        index["installed"] = json!("FakeInstalled");
        let err = read(&serde_json::to_vec(&index).unwrap()).unwrap_err();
        assert!(
            format!("{err:#}").contains("zootr-nx 99.0.0 saved this history"),
            "{err:#}"
        );
    }

    #[test]
    fn setting_aside_moves_the_folder_whole() {
        let scratch = temp("set-aside");
        let dir = scratch.join("history");
        std::fs::create_dir_all(dir.join("reports")).unwrap();
        std::fs::write(dir.join("index.json"), "{}").unwrap();
        let to = set_aside(&dir, 7).unwrap();
        assert!(!dir.exists());
        assert_eq!(to.file_name().unwrap(), "history-set-aside-7");
        assert!(to.join("index.json").exists() && to.join("reports").is_dir());
    }

    /// An old `history.json` nothing can read, which kept the folder from
    /// ever being made, goes along: left there, every load would try it.
    #[test]
    fn setting_aside_takes_an_old_history_along() {
        let scratch = temp("set-aside-old");
        let dir = scratch.join("history");
        std::fs::create_dir_all(&*scratch).unwrap();
        std::fs::write(scratch.join("history.json"), "damaged").unwrap();
        assert!(History::load_from(dir.clone()).is_err());
        let to = set_aside(&dir, 7).unwrap();
        assert!(to.join("history.json").exists());
        assert!(History::load_from(dir).unwrap().entries.is_empty());
    }

    /// Moved from under an edit, the history that edit saves would name
    /// reports left in the folder moved away.
    #[test]
    fn setting_aside_waits_for_an_edit_under_way() {
        let scratch = temp("set-aside-wait");
        let dir = scratch.join("history");
        let edit = store::lock(&dir).unwrap();
        store::write_index(&dir, b"{}").unwrap();
        std::thread::scope(|s| {
            let moving = s.spawn(|| set_aside(&dir, 7).unwrap());
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!moving.is_finished(), "moved from under the edit");
            drop(edit);
            assert!(moving.join().unwrap().join("index.json").exists());
        });
    }
}
