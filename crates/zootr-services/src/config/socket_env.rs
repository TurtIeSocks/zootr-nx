//! The control socket's env lines, for a game that builds the patch in,
//! and the socket path a detected target gets. The two names live here
//! and nowhere else.

use std::path::PathBuf;

/// The env lines that open a game's control socket, read and write.
pub const LINES: [&str; 2] = ["HOS_CONTROL={bridge}", "HOS_CONTROL_MEM=rw"];

/// `name` lowercase, with each run of anything but letters and digits as
/// `-`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// The control socket a target named `name` gets: one of its own in this
/// user's runtime folder, else in its own cache folder (never a shared
/// temp folder another user could make first), or a named pipe on
/// Windows. None when there's no such folder.
pub fn bridge_for(name: &str) -> Option<PathBuf> {
    socket(&slug(name))
}

#[cfg(windows)]
fn socket(file: &str) -> Option<PathBuf> {
    Some(format!(r"\\.\pipe\zootr-{file}").into())
}

/// The temp folder is this user's own here.
#[cfg(target_os = "macos")]
fn socket(file: &str) -> Option<PathBuf> {
    Some(
        std::env::temp_dir()
            .join("zootr")
            .join(format!("{file}.sock")),
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn socket(file: &str) -> Option<PathBuf> {
    use zootr_game::platform::{Folder, user_dir};
    let dir = match std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
        Some(run) => PathBuf::from(run).join("zootr"),
        None => user_dir(Folder::Cache, "XDG_RUNTIME_DIR")
            .ok()?
            .join("sockets"),
    };
    Some(dir.join(format!("{file}.sock")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slug_is_lowercase_with_dashes() {
        assert_eq!(slug("My Game (1.1.1)"), "my-game-1-1-1");
        assert_eq!(slug("  fake--slot  "), "fake-slot");
    }

    #[test]
    fn each_target_gets_a_socket_of_its_own() {
        let Some(a) = bridge_for("Fake Slot") else {
            return;
        };
        assert!(a.to_string_lossy().contains("fake-slot"), "{a:?}");
        assert_ne!(Some(a), bridge_for("Fake Other"));
    }
}
