//! Your files under `areas/` hold two kinds of entry (logic layout spec,
//! "The standard files"): what the room layer lays over derive's entries,
//! and the hand rules, which the [`Book`](super::Book) reads as it read
//! the old rule files. Each file is cut in two here, line for line, so
//! every entry keeps its line.
//!
//! - `links.toml`: `[[exit]]`, `[[inside]]`, `[[ride]]`, `[[region]]` and
//!   `[[alternative]]` are hand rules. `[[link]]` is the room layer's.
//! - `flags.toml`: `[[source]]` and `[[keeper]]` are hand rules.
//!   `[[flag]]` and `[[bean]]` are the room layer's.
//! - `checks.toml`: a `[[check]]` with no `needs` only says why a check is
//!   impossible or a gap, and is never a rule. In a `derived = false`
//!   place, the root's checks are its rules and a deeper one is the room
//!   layer's. In a `derived = true` place, a check some leaf below
//!   derives is the room layer's. One none does is a hand rule when its
//!   hash is a real check, else it stays with the room layer, which calls
//!   it a typo.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use super::rooms::tree::{AREAS, PLACE, baseline, is_baseline};

/// The files of the tree under [`AREAS`], each cut in two.
#[derive(Default)]
pub(super) struct Halves {
    /// What the room layer reads: every file, less the hand rules.
    pub rooms: Vec<(String, String)>,
    /// The hand rules alone, of the files that hold any.
    pub hand: Vec<(String, String)>,
}

/// The tables of a `links.toml` and a `flags.toml` that are hand rules.
pub(super) const HAND_TABLES: [(&str, &[&str]); 2] = [
    (
        "links",
        &["exit", "inside", "ride", "region", "alternative"],
    ),
    ("flags", &["source", "keeper"]),
];

/// What the cut needs of a `place.toml`.
#[derive(Deserialize)]
struct PlacePeek {
    derived: bool,
}

/// What the cut needs of a checks file.
#[derive(Deserialize)]
struct ChecksPeek {
    #[serde(default)]
    check: Vec<CheckPeek>,
}

#[derive(Deserialize)]
struct CheckPeek {
    hash: u64,
    needs: Option<String>,
}

/// One entry of a file: its table, and its lines from its table line to
/// the last before the next entry's.
struct Block {
    table: String,
    lines: std::ops::Range<usize>,
}

/// The entries of `lines`, by their table lines, a table's own subtables
/// (`[[region.link]]`) in its entry. Lines before the first are no
/// entry's.
fn blocks(lines: &[&str]) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    for (i, line) in lines.iter().enumerate() {
        let Some(name) = header(line) else { continue };
        let top = name.split('.').next().unwrap_or(name);
        let sub = name.contains('.') && out.last().is_some_and(|b| b.table == top);
        if !sub {
            if let Some(last) = out.last_mut() {
                last.lines.end = i;
            }
            out.push(Block {
                table: top.to_owned(),
                lines: i..lines.len(),
            });
        }
    }
    out
}

/// The table a table line names: `check` of `[[check]]`, `region.link`
/// of `[[region.link]]`.
fn header(line: &str) -> Option<&str> {
    let line = line.split('#').next().unwrap_or_default().trim_end();
    let inner = (line.strip_prefix("[["))
        .and_then(|l| l.strip_suffix("]]"))
        .or_else(|| line.strip_prefix('[').and_then(|l| l.strip_suffix(']')))?;
    let named = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    (!inner.is_empty() && inner.chars().all(named)).then_some(inner)
}

/// Which side an entry is on.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Rooms,
    Hand,
}

/// `text` with every line of the blocks not on `side` left blank, and
/// whether any block is on it.
fn keep(lines: &[&str], blocks: &[(Side, &Block)], side: Side) -> (String, bool) {
    let mut out: Vec<&str> = lines.to_vec();
    let mut any = false;
    for (s, b) in blocks {
        if *s == side {
            any = true;
        } else {
            out[b.lines.clone()].fill("");
        }
    }
    let first = blocks.first().map_or(lines.len(), |(_, b)| b.lines.start);
    if side == Side::Hand {
        out[..first].fill("");
    } else {
        // Keys at a file's top are its room's, like a spots file's name.
        any |= (lines[..first].iter()).any(|l| !l.trim().is_empty() && !l.trim().starts_with('#'));
    }
    (out.join("\n") + "\n", any)
}

/// Each file of `tree` under [`AREAS`] cut in two. `real` says whether a
/// hash is a real check.
pub(super) fn split(tree: &[(&str, &str)], real: impl Fn(u64) -> bool) -> Result<Halves> {
    let mut derived_places = BTreeMap::new();
    let mut derived_checks: BTreeMap<&str, BTreeSet<u64>> = BTreeMap::new();
    // The folders holding a baseline file: the clean slate (the
    // maintainer, 2026-12-18) leaves a place unbuilt until it's rebuilt.
    let mut built: BTreeSet<&str> = BTreeSet::new();
    for &(path, text) in tree.iter().filter(|(p, _)| p.starts_with(AREAS)) {
        if let Some((dir, _)) = path.rsplit_once('/').filter(|_| baseline(path).is_some()) {
            built.insert(dir);
        }
        if let Some(folder) = path.strip_suffix(&format!("/{PLACE}")) {
            let place: PlacePeek = toml::from_str(text).with_context(|| path.to_owned())?;
            derived_places.insert(folder, place.derived);
        } else if let Some((dir, _)) =
            (path.rsplit_once('/')).filter(|_| baseline(path) == Some("checks"))
        {
            let peek: ChecksPeek = toml::from_str(text).with_context(|| path.to_owned())?;
            derived_checks.insert(dir, peek.check.iter().map(|c| c.hash).collect());
        }
    }
    let mut out = Halves::default();
    for &(path, text) in tree.iter().filter(|(p, _)| p.starts_with(AREAS)) {
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        let kind = name.strip_suffix(".toml").filter(|_| !is_baseline(name));
        let mixed = matches!(kind, Some("links" | "flags" | "checks"));
        if !mixed {
            out.rooms.push((path.to_owned(), text.to_owned()));
            continue;
        }
        let kind = kind.unwrap_or_default();
        let root = (dir.strip_prefix(AREAS))
            .map(|d| format!("{AREAS}{}", d.split('/').next().unwrap_or(d)))
            .unwrap_or_default();
        let derived = *derived_places
            .get(root.as_str())
            .with_context(|| format!("{path}: its place has no {PLACE}"))?;
        let lines: Vec<&str> = text.lines().collect();
        let found = blocks(&lines);
        let checks = match kind {
            "checks" => {
                toml::from_str::<ChecksPeek>(text)
                    .with_context(|| path.to_owned())?
                    .check
            }
            _ => vec![],
        };
        let headed = found.iter().filter(|b| b.table == "check").count();
        ensure!(
            headed == checks.len(),
            "{path}: {headed} [[check]] lines for {} checks",
            checks.len()
        );
        let below = |hash: u64| {
            (derived_checks.iter())
                .filter(|(d, _)| **d == dir || d.starts_with(&format!("{dir}/")))
                .any(|(_, hashes)| hashes.contains(&hash))
        };
        let is_built =
            |dir: &str| (built.iter()).any(|d| *d == dir || d.starts_with(&format!("{dir}/")));
        let hand_tables = (HAND_TABLES.iter())
            .find(|(k, _)| *k == kind)
            .map_or(&[][..], |(_, t)| *t);
        let mut checks = checks.iter();
        let mut sides = vec![];
        for b in &found {
            let side = match b.table.as_str() {
                "check" => {
                    let c = checks.next().context("a check past the file's")?;
                    let hand = match (&c.needs, derived) {
                        (None, _) => true,
                        (Some(_), false) => dir == root,
                        (Some(_), true) => !below(c.hash) && real(c.hash) && is_built(dir),
                    };
                    if hand { Side::Hand } else { Side::Rooms }
                }
                t if hand_tables.contains(&t) => Side::Hand,
                _ => Side::Rooms,
            };
            sides.push((side, b));
        }
        for (side, list) in [(Side::Rooms, &mut out.rooms), (Side::Hand, &mut out.hand)] {
            let (half, any) = keep(&lines, &sides, side);
            if any {
                list.push((path.to_owned(), half));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::rooms::tree::DERIVED;

    fn place(folder: &str, derived: bool) -> (String, String) {
        let text = format!(
            "name = \"Fake\"\nderived = {derived}\n\n[maps]\nmap-child = \"{folder}-child\"\n"
        );
        (format!("{AREAS}{folder}/{PLACE}"), text)
    }

    fn cut(files: &[(String, String)]) -> Halves {
        let pairs = super::super::data::pairs(files);
        split(&pairs, |h| h < 100).unwrap()
    }

    fn texts(list: &[(String, String)]) -> Vec<(&str, String)> {
        (list.iter())
            .map(|(p, t)| {
                (
                    p.as_str(),
                    t.lines()
                        .filter(|l| !l.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            })
            .collect()
    }

    #[test]
    fn a_links_file_keeps_each_entry_on_its_line() {
        let text = "# A note.\n[[link]]\nto = 1\n\n# The way in.\n[[exit]]\nfrom = \"a\"\n\n[[region]]\nname = \"r\"\n\n[[region.link]]\nto = \"s\"\n";
        let files = [
            place("fake-hill", true),
            (format!("{AREAS}fake-hill/links.toml"), text.to_owned()),
        ];
        let halves = cut(&files);
        let hand = &halves.hand[0].1;
        let rooms = &halves.rooms[1].1;
        assert_eq!(hand.lines().count(), text.lines().count());
        assert_eq!(rooms.lines().count(), text.lines().count());
        assert_eq!(hand.lines().nth(5), Some("[[exit]]"));
        assert_eq!(hand.lines().nth(11), Some("[[region.link]]"));
        assert_eq!(rooms.lines().nth(1), Some("[[link]]"));
        assert!(!rooms.contains("exit") && !rooms.contains("region"));
        assert!(!hand.contains("[[link]]"));
    }

    #[test]
    fn a_check_goes_by_its_place_and_what_lies_below() {
        let check = |hash: u64| format!("[[check]]\nhash = {hash}\nneeds = \"always\"\n");
        let derived = format!("{}{}", check(1), check(2));
        let root = format!(
            "{}{}{}[[check]]\nhash = 4\nimpossible = \"x\"\n",
            check(1),
            check(3),
            check(200)
        );
        let files = [
            place("fake-hill", true),
            (
                format!("{AREAS}fake-hill/map-child/checks{DERIVED}"),
                derived.clone(),
            ),
            (format!("{AREAS}fake-hill/checks.toml"), root.clone()),
            place("fake-dale", false),
            (
                format!("{AREAS}fake-dale/map-child/checks{DERIVED}"),
                derived,
            ),
            (format!("{AREAS}fake-dale/checks.toml"), check(1)),
            (format!("{AREAS}fake-dale/map-child/checks.toml"), check(2)),
        ];
        let halves = cut(&files);
        let hand = texts(&halves.hand);
        let hashes = |t: &str| -> Vec<String> {
            t.lines()
                .filter(|l| l.starts_with("hash"))
                .map(String::from)
                .collect()
        };
        // Derived below: the room layer's. Not, and real: a hand rule. Not,
        // and no real check: left for the room layer to call a typo. No
        // needs: a note, never a rule.
        assert_eq!(hand[0].0, "areas/fake-hill/checks.toml");
        assert_eq!(hashes(&hand[0].1), ["hash = 3", "hash = 4"]);
        let rooms = texts(&halves.rooms);
        let hill = rooms
            .iter()
            .find(|(p, _)| *p == "areas/fake-hill/checks.toml")
            .unwrap();
        assert_eq!(hashes(&hill.1), ["hash = 1", "hash = 200"]);
        // Not derived: the root's are rules, a leaf's the room layer's.
        assert_eq!(hand[1].0, "areas/fake-dale/checks.toml");
        assert!(
            rooms
                .iter()
                .any(|(p, _)| *p == "areas/fake-dale/map-child/checks.toml")
        );
        assert!(
            !rooms
                .iter()
                .any(|(p, _)| *p == "areas/fake-dale/checks.toml")
        );
    }

    #[test]
    fn a_file_whose_place_has_no_place_file_is_refused() {
        let files = [(format!("{AREAS}fake-hill/checks.toml"), String::new())];
        assert!(split(&super::super::data::pairs(&files), |_| true).is_err());
    }
}
