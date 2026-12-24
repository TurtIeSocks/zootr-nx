//! The walk of the data tree, which `build.rs` includes too.

use std::io;
use std::path::{Path, PathBuf, StripPrefixError};

/// Into `out`, every `*.toml` under `dir`, in every folder.
pub fn tomls(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            tomls(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
    Ok(())
}

/// `path` as the tree names it: from `root`, `/` between folders.
pub fn rel(root: &Path, path: &Path) -> Result<String, StripPrefixError> {
    let rel = path.strip_prefix(root)?;
    Ok(rel.to_string_lossy().replace('\\', "/"))
}
