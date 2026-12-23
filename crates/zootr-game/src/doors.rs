//! The ways out of the app, shut while an agent uses it out of sight
//! (`zootr app`): nothing opens on the real screen, no game starts, and
//! nothing outside the app's own folder is written.

use std::fmt::Display;
use std::path::{Component, Path, PathBuf};

use anyhow::{Result, bail, ensure};

/// Names the folder the app keeps to, and shuts its doors in a debug build.
pub const HANDS: &str = "ZOOTR_HANDS";

/// The folder this program keeps to, when its doors are shut.
pub fn shut() -> Option<PathBuf> {
    cfg!(debug_assertions)
        .then(|| std::env::var_os(HANDS))?
        .map(PathBuf::from)
}

/// Whether `door` stays shut on `what`, which is noted in the log instead.
pub fn noted(door: &str, what: impl Display) -> bool {
    let shut = shut().is_some();
    if shut {
        log::info!("not opened, {door}: {what}");
    }
    shut
}

/// Refuses `what` while the doors are shut.
pub fn refuse(what: impl Display) -> Result<()> {
    if noted("refused", &what) {
        bail!("`zootr app` won't do that: {what}");
    }
    Ok(())
}

/// Refuses a write to `path` outside the folder the program keeps to.
pub fn writes(path: &Path) -> Result<()> {
    if let Some(folder) = shut() {
        ensure!(
            is_inside(path, &folder),
            "`zootr app` writes only in {}, not to {}",
            folder.display(),
            path.display()
        );
    }
    Ok(())
}

/// Whether `path` is in `folder`, with no step back out of it.
pub fn is_inside(path: &Path, folder: &Path) -> bool {
    path.starts_with(folder) && !path.components().any(|c| c == Component::ParentDir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_climbs_out_isnt_inside() {
        let folder = Path::new("/fake/own");
        assert!(is_inside(Path::new("/fake/own/mods/a"), folder));
        for out in ["/fake/other", "/fake/own-2/a", "/fake/own/../other"] {
            assert!(!is_inside(Path::new(out), folder), "{out}");
        }
    }
}
