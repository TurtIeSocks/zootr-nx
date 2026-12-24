//! The JSON lines files a sweep keeps its results in.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;

/// Add `row` to the JSON lines file `path`.
pub(super) fn append(path: &Path, row: &impl Serialize) -> Result<()> {
    let mut file = (OpenOptions::new().create(true).append(true))
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    writeln!(file, "{}", serde_json::to_string(row)?)?;
    Ok(())
}
