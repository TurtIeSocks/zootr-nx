//! Where `log` lines go: the CLI's goes to stderr here; the app installs
//! its own. Only zootr's own crates log, not the libraries under them.
//! And the log files a session writes: where they go and how many stay.

use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use log::{LevelFilter, Log, Metadata, Record};

use crate::config::Config;

/// Whether a line from `meta` is zootr's own and at `max` or above.
pub fn ours(meta: &Metadata, max: LevelFilter) -> bool {
    meta.level() <= max && meta.target().starts_with("zootr")
}

/// Warnings and errors, printed to stderr as plain lines.
struct Stderr;

/// The CLI's level: what it printed before it logged.
const CLI: LevelFilter = LevelFilter::Warn;

impl Log for Stderr {
    fn enabled(&self, meta: &Metadata) -> bool {
        ours(meta, CLI)
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{}", record.args());
        }
    }

    fn flush(&self) {}
}

/// Sends the CLI's warnings and errors to stderr. A logger already set
/// stays.
pub fn to_stderr() {
    if log::set_logger(&Stderr).is_ok() {
        log::set_max_level(CLI);
    }
}

/// Session logs kept.
const KEEP: usize = 20;

/// Where session logs go, next to the config file.
pub fn logs() -> Result<PathBuf> {
    Ok(Config::path()?.with_file_name("logs"))
}

/// A new `<kind>-<time>.log` in `dir`, keeping the [`KEEP`] newest of its
/// kind.
pub fn open(dir: &Path, kind: &str) -> Result<(PathBuf, File)> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let prefix = format!("{kind}-");
    let stamp = jiff::Zoned::now().strftime("%Y-%m-%d-%H%M%S.log");
    let path = dir.join(format!("{prefix}{stamp}"));
    let file = File::options()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("writing {}", path.display()))?;
    let prune = || -> Result<()> {
        let logs = std::fs::read_dir(dir)?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                name.starts_with(&prefix) && name.ends_with(".log")
            });
        keep_newest(logs, KEEP)
    };
    // Pruning is housekeeping: an old log it can't remove (one still held
    // open, say) mustn't cost this session its own.
    if let Err(e) = prune() {
        log::warn!("pruning old logs in {}: {e:#}", dir.display());
    }
    Ok((path, file))
}

/// Remove all but the `keep` last of `paths` by name (their names start
/// with the time), files and folders alike. Each is tried, so one stuck
/// path never keeps the rest. The first failure is returned.
pub fn keep_newest(paths: impl Iterator<Item = PathBuf>, keep: usize) -> Result<()> {
    let mut old: Vec<PathBuf> = paths.collect();
    old.sort();
    let mut first = None;
    for p in &old[..old.len().saturating_sub(keep)] {
        let removed = match p.is_dir() {
            true => std::fs::remove_dir_all(p),
            false => std::fs::remove_file(p),
        };
        if let Err(e) = removed {
            first.get_or_insert(anyhow::Error::new(e).context(format!("removing {}", p.display())));
        }
    }
    first.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use log::Level;

    use super::*;

    fn meta(level: Level, target: &str) -> Metadata<'_> {
        Metadata::builder().level(level).target(target).build()
    }

    #[test]
    fn the_cli_prints_our_warnings_and_errors_only() {
        assert!(Stderr.enabled(&meta(Level::Warn, "zootr::known")));
        assert!(Stderr.enabled(&meta(Level::Error, "zootr_app")));
        assert!(!Stderr.enabled(&meta(Level::Info, "zootr::known")));
        assert!(!Stderr.enabled(&meta(Level::Warn, "tao::platform")));
    }

    fn scratch(name: &str) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-logs-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// An old log that can't be removed leaves the new one written all the
    /// same.
    #[cfg(unix)]
    #[test]
    fn a_failed_prune_keeps_the_new_log() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("prune");
        let held = dir.join("live-2000-01-01-000000.log").join("held");
        std::fs::create_dir_all(&held).unwrap();
        std::fs::write(held.join("file"), "").unwrap();
        for i in 1..=KEEP {
            std::fs::write(dir.join(format!("live-2000-01-01-{i:06}.log")), "").unwrap();
        }
        let mode = |m| std::fs::set_permissions(&held, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o555);
        let opened = open(&dir, "live");
        mode(0o755);
        assert!(opened.unwrap().0.exists());
        // The stuck log doesn't keep the next oldest.
        assert!(!dir.join("live-2000-01-01-000001.log").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_path_that_wont_go_neither_stops_the_rest_nor_hides() {
        let dir = scratch("stuck");
        std::fs::create_dir_all(&dir).unwrap();
        let log = |i| dir.join(format!("live-{i}.log"));
        (1..=2).for_each(|i| std::fs::write(log(i), "").unwrap());
        // Gone before it's removed, as a stuck one fails.
        let paths = [log(0), log(1), log(2)].into_iter();
        let err = format!("{:#}", keep_newest(paths, 1).unwrap_err());
        assert!(err.contains("live-0.log"), "{err}");
        assert!(!log(1).exists() && log(2).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_the_newest_logs_survive() {
        let dir = scratch("keep");
        std::fs::create_dir_all(&dir).unwrap();
        let old = |i| dir.join(format!("live-2000-01-01-{i:06}.log"));
        (0..25).for_each(|i| std::fs::write(old(i), "").unwrap());
        std::fs::write(dir.join("notes.txt"), "").unwrap();
        let (path, _) = open(&dir, "live").unwrap();
        assert!(path.exists() && dir.join("notes.txt").exists());
        assert!(!old(5).exists() && old(6).exists());
        let logs = std::fs::read_dir(&dir).unwrap().count() - 1;
        assert_eq!(logs, KEEP);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
