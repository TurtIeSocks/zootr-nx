//! The runs' index on disk. Every build shares it, so a run or a field
//! this build can't read is kept as written and saved back untouched, as
//! History keeps its entries ([`crate::history`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Deserialize;
use serde_json::Value;

use super::{Playthrough, Runs};
use crate::config::Config;

/// The index's file, in the runs' folder.
pub(super) const INDEX: &str = "index.json";

/// The runs' folder's name, beside the config.
const FOLDER: &str = "playthroughs";

/// The runs' folder, beside the config.
pub(super) fn dir() -> Result<PathBuf> {
    Ok(Config::path()?.with_file_name(FOLDER))
}

/// The runs in the index `json`, kept in `dir`.
pub(super) fn read(dir: &Path, json: &[u8]) -> Result<Runs> {
    let mut index: serde_json::Map<String, Value> = serde_json::from_slice(json)?;
    let listed = match index.remove("runs") {
        Some(Value::Array(list)) => list,
        _ => Vec::new(),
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
/// there's no index, or one that won't read.
pub(crate) fn held_beside(history: &Path) -> BTreeMap<u32, String> {
    let path = history.with_file_name(FOLDER).join(INDEX);
    let index: Value = match std::fs::read(&path).map(|b| serde_json::from_slice(&b)) {
        Ok(Ok(index)) => index,
        Ok(Err(e)) => {
            log::warn!("reading {}: {e}", path.display());
            return BTreeMap::new();
        }
        Err(_) => return BTreeMap::new(),
    };
    (index["runs"].as_array().into_iter().flatten())
        .filter_map(|run| {
            let seed = run["seed"].as_str()?.parse().ok()?;
            let name = run["name"].as_str().unwrap_or("unnamed");
            Some((seed, name.to_owned()))
        })
        .collect()
}
