//! The time now and a file's, since the Unix epoch.

use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Now, in Unix seconds.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// When the file or folder at `path` was last written.
pub fn modified(path: &Path) -> io::Result<Duration> {
    let time = std::fs::metadata(path)?.modified()?;
    time.duration_since(UNIX_EPOCH).map_err(io::Error::other)
}
