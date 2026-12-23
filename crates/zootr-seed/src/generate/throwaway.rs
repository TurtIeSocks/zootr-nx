//! A mod written into a folder that's gone again after.

use std::path::Path;

use anyhow::Result;

/// Run `write` into a folder that's gone again after: a seed built for
/// the history alone, which keeps what it needs to build it again.
pub fn throwaway<T>(write: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    static RUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Tests keep it beside the build, where a killed run's leftovers (it
    // and the `.part` beside it) are swept, not in a RAM-backed temp folder.
    #[cfg(test)]
    let dir = scratch::dir(&format!("zootr-unplaced-{run}"));
    #[cfg(not(test))]
    let dir = std::env::temp_dir().join(format!("zootr-unplaced-{}-{run}", std::process::id()));
    let out = write(&dir);
    std::fs::remove_dir_all(&dir).ok();
    out
}
