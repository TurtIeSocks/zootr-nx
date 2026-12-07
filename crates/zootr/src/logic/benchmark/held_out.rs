//! The held-out set (derive benchmark spec, "The held-out set"): the room
//! folders' hand entries in another checkout, the maintainer's local test
//! set, that differ from this checkout's. Each is judged against this
//! build's derived entry with the same verdicts. They're only paired here,
//! never laid over logic, and no baseline keeps them.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};

use super::Row;
use crate::rules::rooms::tree::AREAS;
use crate::rules::{Book, Ctx, data};

/// The rule files a room folder's hand entries are in.
const HAND: [&str; 3] = ["links.toml", "checks.toml", "flags.toml"];

/// Whether `path` is a hand rule file in a folder below a place's.
fn room_hand(path: &str) -> bool {
    let Some(rest) = path.strip_prefix(AREAS) else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    parts.len() >= 3 && parts.last().is_some_and(|f| HAND.contains(f))
}

/// `ours` with `theirs`' room-folder hand files in place of its own.
fn mixed<'a>(
    ours: &[(&'a str, &'a str)],
    theirs: &'a [(String, String)],
) -> Vec<(&'a str, &'a str)> {
    let kept = ours.iter().copied().filter(|(p, _)| !room_hand(p));
    let swapped = (theirs.iter())
        .filter(|(p, _)| room_hand(p))
        .map(|(p, t)| (p.as_str(), t.as_str()));
    kept.chain(swapped).collect()
}

/// The logic data folder of the checkout `dir`, or `dir` itself when it
/// is one.
fn data_dir(dir: &Path) -> std::path::PathBuf {
    match dir.join(AREAS).is_dir() {
        true => dir.to_owned(),
        false => dir.join("crates/zootr-logic/data"),
    }
}

/// The rows of `dir`'s room-folder hand entries whose rule this
/// checkout's `book` doesn't have, against this build's derived entries.
pub fn rows(dir: &Path, book: &Book, ctx: &Ctx, place: Option<&str>) -> Result<Vec<Row>> {
    let at = data_dir(dir);
    let theirs = data::read(&at).with_context(|| format!("reading {}", at.display()))?;
    let held = Book::from_tree(&mixed(data::BUILT_IN, &theirs))
        .with_context(|| format!("{}'s hand rules over this build's", at.display()))?;
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let ours: BTreeSet<(String, String, String)> = (super::rows(book, ctx, place)?.into_iter())
        .map(|r| (r.place, r.key, norm(&r.hand)))
        .collect();
    let rows = super::rows(&held, ctx, place)?;
    Ok((rows.into_iter())
        .filter(|r| !ours.contains(&(r.place.clone(), r.key.clone(), norm(&r.hand))))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_room_folders_hand_files_are_swapped() {
        assert!(room_hand("areas/fake-temple/room-01-fake/links.toml"));
        assert!(room_hand("areas/fake-vale/map-child/checks.toml"));
        assert!(!room_hand("areas/fake-vale/checks.toml"), "the place's own");
        assert!(!room_hand(
            "areas/fake-temple/room-01-fake/links.derived.toml"
        ));
        assert!(!room_hand("areas/fake-temple/room-01-fake/spots.toml"));
        let ours = [
            ("areas/fake-temple/room-01-fake/links.toml", "ours"),
            (
                "areas/fake-temple/room-01-fake/links.derived.toml",
                "derived",
            ),
            ("areas/fake-temple/exits.toml", "ours"),
        ];
        let theirs = vec![
            (
                "areas/fake-temple/room-01-fake/links.toml".to_owned(),
                "theirs".to_owned(),
            ),
            (
                "areas/fake-temple/room-01-fake/links.derived.toml".to_owned(),
                "old".to_owned(),
            ),
            (
                "areas/fake-temple/exits.toml".to_owned(),
                "theirs".to_owned(),
            ),
        ];
        let got = mixed(&ours, &theirs);
        assert_eq!(
            got,
            [
                (
                    "areas/fake-temple/room-01-fake/links.derived.toml",
                    "derived"
                ),
                ("areas/fake-temple/exits.toml", "ours"),
                ("areas/fake-temple/room-01-fake/links.toml", "theirs"),
            ]
        );
    }
}
