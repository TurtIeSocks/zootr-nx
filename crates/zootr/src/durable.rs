//! Writes that reach the disk before they count. A file is flushed before
//! it's renamed into place and its folder after, so a power cut leaves the
//! old file or the new one, never a renamed but empty one.

use std::io::Write;
use std::path::Path;

/// Writes `bytes` to a new `file` and flushes it.
pub(crate) fn write(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut out = std::fs::File::create(file)?;
    out.write_all(bytes)?;
    out.sync_all()
}

/// Copies `from` to `to` and flushes the copy.
pub(crate) fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    flush(to)
}

/// Renames `from` to `to`, then flushes the folder holding `to`.
pub(crate) fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)?;
    folder(to.parent().unwrap_or(to))
}

/// Flushes `dir`'s entries: the files made or renamed in it. Windows
/// can't open a folder to flush it, and keeps its entries without.
pub(crate) fn folder(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::fs::File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Flushes the file at `path`. Windows flushes only a handle open to write.
fn flush(path: &Path) -> std::io::Result<()> {
    (std::fs::OpenOptions::new().read(true).write(cfg!(windows)))
        .open(path)?
        .sync_all()
}
