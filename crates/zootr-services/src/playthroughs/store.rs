//! The runs' index on disk. Every build shares it, so a run or a field
//! this build can't read is kept as written and saved back untouched, as
//! History keeps its entries ([`crate::history`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::Value;

use super::{Playthrough, Runs};

/// The index's file, in the runs' folder.
pub(super) const INDEX: &str = "index.json";

/// The lock file beside the index, held across a load, a change and a
/// save of the index or the loans ([`hold`]).
pub(super) const LOCK: &str = "index.lock";

/// The runs' folder's name, beside the config.
const FOLDER: &str = "playthroughs";

/// The runs' folder, beside the config.
pub fn dir() -> Result<PathBuf> {
    Ok(zootr_game::platform::config_file()?.with_file_name(FOLDER))
}

/// The runs' folder `dir` locked against every other process and
/// thread until the guard drops, waiting for a holder to let go. Never
/// taken again while held: a second handle waits on the first.
pub(super) fn hold(dir: &Path) -> Result<std::fs::File> {
    let path = dir.join(LOCK);
    std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    file.lock()
        .with_context(|| format!("locking {}", path.display()))?;
    Ok(file)
}

/// The runs in the index `json`, kept in `dir`.
pub(super) fn read(dir: &Path, json: &[u8]) -> Result<Runs> {
    let mut index: serde_json::Map<String, Value> = serde_json::from_slice(json)?;
    let listed = match index.remove("runs") {
        Some(Value::Array(list)) => list,
        Some(_) => bail!("its runs aren't a list"),
        None => Vec::new(),
    };
    let mut runs = Runs {
        other: index,
        ..Runs::empty(dir)
    };
    for raw in listed {
        match Playthrough::deserialize(&raw) {
            Ok(run) => runs.runs.push(run),
            Err(e) => {
                log::warn!("keeping a run this build can't read: {e}");
                runs.foreign.push(raw);
            }
        }
    }
    Ok(runs)
}

/// The index `runs` saves as, the runs it couldn't read after the rest.
pub(super) fn write(runs: &Runs) -> Result<Vec<u8>> {
    let mut index = runs.other.clone();
    let mut listed = (runs.runs.iter())
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()?;
    listed.extend(runs.foreign.iter().cloned());
    index.insert("runs".into(), listed.into());
    Ok(serde_json::to_vec_pretty(&index)?)
}

/// The History entries the runs beside the history folder `history`
/// point at, each with its run's name, the runs this build can't read
/// too: what History's trim spares and its delete refuses. None when
/// there's no index, an error for one that won't read.
pub(crate) fn held_beside(history: &Path) -> Result<BTreeMap<u32, String>> {
    let path = history.with_file_name(FOLDER).join(INDEX);
    let json = match std::fs::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        json => json.with_context(|| format!("reading {}", path.display()))?,
    };
    let index: Value =
        serde_json::from_slice(&json).with_context(|| format!("reading {}", path.display()))?;
    let runs = match index.get("runs") {
        Some(Value::Array(runs)) => runs.as_slice(),
        Some(_) => bail!("the runs in {} aren't a list", path.display()),
        None => &[],
    };
    let held = (runs.iter())
        .filter_map(|run| {
            let seed = run["seed"].as_str()?.parse().ok()?;
            let name = run["name"].as_str().unwrap_or("unnamed");
            Some((seed, name.to_owned()))
        })
        .collect();
    Ok(held)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_held_lock_makes_another_holder_wait() {
        let dir = scratch::dir("zootr-runs-lock");
        let held = hold(&dir).unwrap();
        let other = std::fs::File::open(dir.join(LOCK)).unwrap();
        assert!(other.try_lock().is_err(), "a second handle is refused");
        let (tx, rx) = mpsc::channel();
        let waiter = {
            let dir = dir.to_path_buf();
            std::thread::spawn(move || {
                let _held = hold(&dir).unwrap();
                tx.send(()).unwrap();
            })
        };
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
        drop(held);
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        waiter.join().unwrap();
        // A child another test spawns can inherit a handle for a moment
        // before its exec closes it, so freeing can lag the drops.
        let freed = (0..100).any(|_| {
            other.try_lock().is_ok() || {
                std::thread::sleep(Duration::from_millis(100));
                false
            }
        });
        assert!(freed, "free once both are dropped");
    }

    /// Read as no runs, the next save would write that over them.
    #[test]
    fn runs_that_arent_a_list_are_refused() {
        let dir = Path::new("/fake");
        assert!(read(dir, br#"{"runs": {"1": {}}}"#).is_err());
        assert!(read(dir, b"{}").unwrap().runs.is_empty());
    }

    #[test]
    fn an_edit_saves_its_change() {
        let dir = scratch::dir("zootr-runs-edit");
        Runs::empty(&dir).save().unwrap();
        let id = Runs::edit_in(&dir, |runs| {
            runs.other.insert("fake_field".into(), "kept".into());
            Ok(7)
        })
        .unwrap();
        assert_eq!(id, 7);
        assert_eq!(Runs::load_from(&dir).unwrap().other["fake_field"], "kept");
    }
}
