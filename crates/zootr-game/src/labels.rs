//! Our own names for values the game never names. Built-in ones ship in
//! `labels.txt`, the user's own live in a `labels.txt` next to the config
//! file and win over them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const BUILT_IN: &str = include_str!("../labels.txt");

/// Labels by hash: one per line, a hex hash then the label. `#` starts a
/// comment line.
pub fn parse(text: &str) -> HashMap<u32, String> {
    text.lines()
        .filter_map(line)
        .map(|(hash, label)| (hash, label.into()))
        .collect()
}

/// The hash and label of `line`, `None` for one that labels nothing.
fn line(line: &str) -> Option<(u32, &str)> {
    let (hash, label) = line.split_once(' ')?;
    Some((u32::from_str_radix(hash, 16).ok()?, label.trim()))
}

pub fn path() -> Result<PathBuf> {
    Ok(crate::platform::config_file()?.with_file_name("labels.txt"))
}

/// The built-in labels with the user's file over them, if it exists. A
/// file that can't be read is left out with a warning.
pub fn load(user: &Path) -> HashMap<u32, String> {
    let mut labels = parse(BUILT_IN);
    match read(user) {
        Ok(text) => labels.extend(parse(&text)),
        Err(e) => log::warn!("{e:#}"),
    }
    labels
}

/// The text of the user's file, empty when there's none.
fn read(user: &Path) -> Result<String> {
    match std::fs::read_to_string(user) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        text => text.with_context(|| format!("reading {}", user.display())),
    }
}

/// Label `hash` in the user's file, or drop its label for empty `text`.
/// A file that can't be read is left as it is, and a label keeps to one
/// line.
pub fn set(user: &Path, hash: u32, text: &str) -> Result<()> {
    let mut lines: Vec<String> = (read(user)?.lines())
        .filter(|l| line(l).is_none_or(|(h, _)| h != hash))
        .map(String::from)
        .collect();
    let text = text.trim().replace(['\r', '\n'], " ");
    if !text.is_empty() {
        lines.push(format!("{hash:08x} {text}"));
    }
    let body: String = lines.iter().map(|l| format!("{l}\n")).collect();
    crate::durable::replace(user, body).with_context(|| format!("writing {}", user.display()))
}

#[cfg(any(test, feature = "fixture"))]
pub fn built_in() -> HashMap<u32, String> {
    parse(BUILT_IN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_label_parses_once() {
        let lines = BUILT_IN.lines().filter(|l| !l.starts_with('#'));
        let labels = built_in();
        assert_eq!(labels.len(), lines.count());
        assert!(labels.values().all(|l| !l.is_empty()));
    }

    #[test]
    fn user_labels_win_and_can_be_removed() {
        let dir = scratch::dir("zootr-labels");
        let user = dir.join("labels.txt");
        set(&user, 0xc66e58f2, "hud rupees").unwrap();
        set(&user, 0x1, " one ").unwrap();
        assert_eq!(load(&user)[&0xc66e58f2], "hud rupees");
        assert_eq!(load(&user)[&0x1], "one");
        set(&user, 0x1, "").unwrap();
        set(&user, 0xc66e58f2, "").unwrap();
        let labels = load(&user);
        assert!(!labels.contains_key(&0x1));
        assert!(labels[&0xc66e58f2].starts_with("rupees"));
        assert_eq!(std::fs::read_to_string(&user).unwrap(), "");
    }

    /// A line written by hand, its hash in capitals or short, goes with its
    /// label like one of ours.
    #[test]
    fn a_hand_written_line_is_cleared_like_our_own() {
        let dir = scratch::dir("zootr-labels-hand");
        let user = dir.join("labels.txt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&user, "# mine\nC66E58F2 capitals\n1 short\n").unwrap();
        set(&user, 0x1, "").unwrap();
        set(&user, 0xc66e58f2, "again").unwrap();
        assert_eq!(
            std::fs::read_to_string(&user).unwrap(),
            "# mine\nc66e58f2 again\n"
        );
    }

    #[test]
    fn an_unreadable_file_is_kept_and_a_label_stays_one_line() {
        let dir = scratch::dir("zootr-labels-keep");
        let user = dir.join("labels.txt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&user, b"\xff not text\n").unwrap();
        assert!(set(&user, 0x1, "one").is_err());
        assert_eq!(std::fs::read(&user).unwrap(), b"\xff not text\n");
        std::fs::remove_file(&user).unwrap();
        set(&user, 0x1, "two\nlines").unwrap();
        assert_eq!(
            std::fs::read_to_string(&user).unwrap(),
            "00000001 two lines\n"
        );
    }
}
