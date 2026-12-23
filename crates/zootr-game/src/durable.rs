//! Writes that reach the disk before they count. A file is flushed before
//! it's renamed into place and its folder after, so a power cut leaves the
//! old file or the new one, never a renamed but empty one.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Writes `bytes` to a new `file` and flushes it.
pub fn write(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut out = std::fs::File::create(file)?;
    out.write_all(bytes)?;
    out.sync_all()
}

/// Writes `bytes` to `file`, new or not, through a temporary beside it, so
/// a reader never sees half and a power cut never leaves it empty. A file
/// already there keeps its permissions. Each call has its own temporary, so
/// two saves at once never share one.
pub fn replace(file: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    let call = CALLS.fetch_add(1, Ordering::Relaxed);
    let part = file.with_extension(format!("{}-{call}.part", std::process::id()));
    std::fs::create_dir_all(file.parent().unwrap_or(file))?;
    let done = write(&part, bytes.as_ref())
        .and_then(|()| match std::fs::metadata(file) {
            Ok(was) => std::fs::set_permissions(&part, was.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|()| rename(&part, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// The lock file at `path`, made if need be and held until the handle
/// drops, waiting for whoever holds it now: another process or another
/// thread. Never taken again while held, since a second handle waits on the
/// first. A process that dies lets go of it.
pub fn hold(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::create_dir_all(path.parent().unwrap_or(path))?;
    let file = (std::fs::OpenOptions::new().create(true).truncate(false))
        .write(true)
        .open(path)?;
    file.lock()?;
    Ok(file)
}

/// Copies `from` to `to` and flushes the copy.
pub fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    flush(to)
}

/// Renames `from` to `to`, then flushes the folder holding `to`.
pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)?;
    folder(to.parent().unwrap_or(to))
}

/// Flushes `dir`'s entries: the files made or renamed in it. Windows
/// can't open a folder to flush it, and keeps its entries without.
pub fn folder(dir: &Path) -> std::io::Result<()> {
    // The parent of a file named alone: the folder the program runs in.
    let dir = match dir.as_os_str().is_empty() {
        true => Path::new("."),
        false => dir,
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A file named alone sits in the folder the program runs in.
    #[test]
    fn a_file_named_alone_has_a_folder_to_flush() {
        let name = format!("zootr-durable-{}.json", std::process::id());
        let file = Path::new(&name);
        let done = replace(file, "{}");
        std::fs::remove_file(file).unwrap();
        done.unwrap();
    }

    #[test]
    fn saves_at_once_each_land_whole() {
        let dir = scratch::dir("zootr-durable-replace");
        let file = dir.join("kept.json");
        let texts: Vec<String> = (0..16).map(|i| i.to_string().repeat(4096)).collect();
        std::thread::scope(|s| {
            for text in &texts {
                let file = &file;
                s.spawn(move || replace(file, text).unwrap());
            }
        });
        assert!(texts.contains(&std::fs::read_to_string(&file).unwrap()));
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            1,
            "no temporary left"
        );
    }
}
