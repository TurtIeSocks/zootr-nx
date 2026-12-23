//! Scratch folders for tests.
//!
//! The system temp folder can be a RAM disk, and a test run that is killed
//! (a timeout, an out-of-memory kill, a cancelled job) never reaches its
//! cleanup, so its scratch folders stay there for good. These live in
//! `test-tmp` beside the build's own folders (`target/<profile>/test-tmp`)
//! instead, each named `<name>-<pid>`. The first folder a process asks for
//! sweeps what runs that died left behind, and a [`Scratch`] removes its own
//! on drop, so a passing test leaves nothing.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A scratch path, removed (folder or file) when dropped. It derefs to the
/// path and nothing is there yet: the test makes it.
#[derive(Debug)]
pub struct Scratch(PathBuf);

impl Scratch {
    /// The scratch path `<root>/<name>-<pid>`, cleared of what a dead run
    /// with this pid left.
    fn new(root: &Path, name: &str) -> Self {
        let path = root.join(format!("{name}-{}", std::process::id()));
        remove(&path);
        Self(path)
    }
}

/// The scratch path `<root>/<name>-<pid>`, with its root made and swept of
/// what dead runs left.
pub fn dir(name: &str) -> Scratch {
    let root = root();
    static SWEPT: OnceLock<()> = OnceLock::new();
    SWEPT.get_or_init(|| {
        std::fs::create_dir_all(&root).ok();
        sweep(&root, alive);
    });
    Scratch::new(&root, name)
}

/// The scratch path `<name>-<pid>` in the system temp folder, for a Unix
/// socket: its path must fit in about a hundred bytes, which a build folder
/// deep in a checkout can overrun. A socket holds no space, and the guard
/// still removes it.
pub fn short(name: &str) -> Scratch {
    Scratch::new(&std::env::temp_dir(), name)
}

impl Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

/// `target/<profile>/test-tmp`, found from the running test binary
/// (`target/<profile>/deps/<test>`), else the system temp folder.
fn root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.join("test-tmp")))
        .filter(|root| root.parent().is_some_and(|p| p.join("deps").is_dir()))
        .unwrap_or_else(std::env::temp_dir)
}

fn remove(path: &Path) {
    if path.is_dir() {
        std::fs::remove_dir_all(path).ok();
    } else {
        std::fs::remove_file(path).ok();
    }
}

/// The pid a scratch name ends in: `<name>-<pid>`, or with an extension
/// after it, as a write in progress (`.<name>-<pid>.part`) or a file kept
/// beside it (`<name>-<pid>.json`) is named.
fn pid(entry: &str) -> Option<u32> {
    let last = entry.rsplit('-').next()?;
    let (digits, rest) = last.split_at(
        last.find(|c: char| !c.is_ascii_digit())
            .unwrap_or(last.len()),
    );
    (rest.is_empty() || rest.starts_with('.'))
        .then(|| digits.parse().ok())
        .flatten()
}

/// Remove each entry of `root` named for a pid `alive` says is gone.
fn sweep(root: &Path, alive: impl Fn(u32) -> bool) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if pid(&name.to_string_lossy()).is_some_and(|p| !alive(p)) {
            remove(&entry.path());
        }
    }
}

/// Whether a process by this pid exists. Where that can't be asked, every
/// pid does, and nothing is swept.
fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        const ESRCH: i32 = 3;
        // Signal 0 only checks. A pid past i32 is no process, and pid 0 would
        // mean the caller's own group, so it is left alone.
        let Ok(p) = i32::try_from(pid) else {
            return false;
        };
        if p == 0 {
            return true;
        }
        // SAFETY: kill with signal 0 sends nothing.
        unsafe { kill(p, 0) == 0 || std::io::Error::last_os_error().raw_os_error() != Some(ESRCH) }
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Past any pid a system hands out.
    const DEAD: u32 = 2_000_000_000;

    #[test]
    fn a_dead_runs_leftovers_are_swept_and_a_live_ones_kept() {
        let held = dir("scratch-test-sweep");
        std::fs::create_dir_all(&*held).unwrap();
        let me = std::process::id();
        let stale = held.join(format!("zootr-colors-{DEAD}"));
        let stale_part = held.join(format!(".zootr-drills-{DEAD}.part"));
        let live = held.join(format!("zootr-colors-{me}"));
        let other = held.join("notes");
        std::fs::create_dir_all(stale.join("deep")).unwrap();
        std::fs::create_dir_all(&live).unwrap();
        std::fs::write(&stale_part, b"x").unwrap();
        let stale_json = held.join(format!("zootr-history-{DEAD}.json.bak"));
        std::fs::write(&stale_json, b"x").unwrap();
        std::fs::write(&other, b"x").unwrap();
        sweep(&held, |p| p != DEAD);
        assert!(!stale.exists() && !stale_part.exists() && !stale_json.exists());
        assert!(live.exists() && other.exists());
    }

    #[test]
    fn the_guard_removes_its_folder_or_file_on_drop() {
        let held = dir("scratch-test-drop");
        std::fs::create_dir_all(held.join("in")).unwrap();
        let path = held.to_path_buf();
        assert!(path.ends_with(format!("scratch-test-drop-{}", std::process::id())));
        drop(held);
        assert!(!path.exists());
        let file = dir("scratch-test-file");
        std::fs::write(&*file, b"x").unwrap();
        let path = file.to_path_buf();
        drop(file);
        assert!(!path.exists());
    }

    #[test]
    fn a_path_starts_with_nothing_at_it() {
        for scratch in [dir, short] {
            let left = scratch("scratch-test-clear").to_path_buf();
            std::fs::create_dir_all(left.join("in")).unwrap();
            let next = scratch("scratch-test-clear");
            assert_eq!(*next, *left);
            assert!(!next.exists());
        }
    }

    #[test]
    fn this_process_is_alive_and_a_far_pid_is_not() {
        assert!(alive(std::process::id()));
        #[cfg(unix)]
        assert!(!alive(DEAD));
    }
}
