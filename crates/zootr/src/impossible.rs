//! The checks no age can ever get, each with its reason, reviewed by
//! hand: `impossible = "reason"` on the check's own `[[check]]` in its
//! place's `checks.toml`. Logic holding every item in the pool reaches no
//! copy of them, and each reason says why that's the game and not a gap
//! in the logic. Generation leaves one out of the shuffle with its own
//! item only when it's listed and logic, holding every item, reaches no
//! copy of it (`fill::impossible`), so a gap in logic never pins an item,
//! and the tracker shows none (needs-n-items spec, maintainer 2026-12-01).
//!
//! `gap = "why"` marks an unreached check that is a gap in logic still to
//! fix, which the maintainer doesn't hold impossible: logic should reach
//! it. Only the test reads it, and such checks stay shuffled. The test
//! fails on an unreachable check neither marks, on a listed one logic
//! reaches, and on a gap logic now reaches, so a fix takes its `gap` out.
//!
//! An entry with only the hash and one of the two (and the check's name,
//! where it's written) leaves the check's rule to the room layer or its
//! other entry.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::rules::data::{Lines, Origin};
use crate::rules::rooms::tree::AREAS;

/// What this module reads of a checks file.
#[derive(Deserialize)]
struct Table {
    #[serde(default)]
    check: Vec<toml::Spanned<Note>>,
}

#[derive(Deserialize)]
struct Note {
    hash: u64,
    impossible: Option<String>,
    gap: Option<String>,
}

/// One marked check: its hash and why.
#[derive(Debug)]
struct Entry {
    hash: u64,
    /// Why no age gets it, in the game's terms, or what logic lacks.
    why: String,
    origin: Origin,
}

/// Both lists: the impossible checks and the gaps.
struct Lists {
    impossible: Vec<Entry>,
    gaps: Vec<Entry>,
}

/// A check marked `impossible` or `gap`, as dev mode's map shows it.
#[derive(Clone, Debug)]
pub struct Mark {
    /// Marked impossible, else a gap.
    pub impossible: bool,
    pub why: String,
    pub origin: Origin,
}

/// Each check `tree`'s checks files mark, by hash: [`listed`]'s list and
/// the gaps, read from any data tree (a worktree's on disk).
pub fn marks(tree: &[(&str, &str)]) -> Result<BTreeMap<u64, Mark>> {
    let lists = load(tree)?;
    let both = (lists.impossible.into_iter().map(|e| (e, true)))
        .chain(lists.gaps.into_iter().map(|e| (e, false)));
    Ok(both
        .map(|(e, impossible)| {
            let mark = Mark {
                impossible,
                why: e.why,
                origin: e.origin,
            };
            (e.hash, mark)
        })
        .collect())
}

static LISTS: LazyLock<Lists> =
    LazyLock::new(|| load(crate::rules::data::BUILT_IN).expect("the impossible checks and gaps"));

/// Each `impossible` and `gap` of the checks files of yours under
/// `areas/` in `tree`. A check marked twice, both ways or without a why
/// is refused.
fn load(tree: &[(&str, &str)]) -> Result<Lists> {
    let mut lists = Lists {
        impossible: vec![],
        gaps: vec![],
    };
    let mut seen: BTreeMap<u64, Origin> = BTreeMap::new();
    let files = (tree.iter()).filter(|(p, _)| p.starts_with(AREAS) && p.ends_with("/checks.toml"));
    for (path, text) in files {
        let table: Table = toml::from_str(text).with_context(|| path.to_string())?;
        let lines = Lines::new(path, text);
        for spanned in table.check {
            let (note, origin) = lines.take(spanned);
            for (why, list) in [
                (note.impossible, &mut lists.impossible),
                (note.gap, &mut lists.gaps),
            ] {
                let Some(why) = why else { continue };
                ensure!(
                    !why.trim().is_empty(),
                    "{origin}: check {} gives no why",
                    note.hash
                );
                if let Some(other) = seen.insert(note.hash, origin.clone()) {
                    anyhow::bail!(
                        "check {} is marked twice, at {other} and {origin}",
                        note.hash
                    );
                }
                list.push(Entry {
                    hash: note.hash,
                    why,
                    origin: origin.clone(),
                });
            }
        }
    }
    Ok(lists)
}

/// Every check kind a setting deals, on: the seed the list is checked
/// against.
#[cfg(test)]
pub(crate) fn every_kind() -> crate::settings::Settings {
    const KINDS: &[&str] = &[
        "boss-hearts",
        "chests",
        "cows",
        "crates",
        "day-skulltulas",
        "fishsanity",
        "freestanding",
        "gold-skulltulas",
        "grass",
        "hives",
        "hundred-token-reward",
        "loose-items",
        "master-sword-shuffle",
        "merchants",
        "npc-gifts",
        "pots",
        "rocks",
        "running-race",
        "scrubs",
        "shopsanity",
        "songs",
        "trade-chain",
    ];
    let mut settings: crate::settings::Settings = (KINDS.iter())
        .map(|k| (k.to_string(), true.into()))
        .collect();
    settings.insert("beans".into(), "shuffled".into());
    settings
}

/// The list and the known gaps as loaded, for the logic snapshot: each
/// check's hash and why, by hash. Where an entry is written means nothing,
/// and its name is the snapshot's names section's.
#[cfg(test)]
pub(crate) fn snapshot() -> (String, String) {
    let sorted = |list: &[Entry]| {
        let mut out: Vec<(u64, &str)> = list.iter().map(|e| (e.hash, e.why.as_str())).collect();
        out.sort();
        format!("{out:?}")
    };
    (sorted(&LISTS.impossible), sorted(&LISTS.gaps))
}

/// Whether the check `hash` is listed as impossible.
pub fn listed(hash: u64) -> bool {
    LISTS.impossible.iter().any(|e| e.hash == hash)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::fill;
    use crate::game::dev_dump;
    use crate::logic::World;
    use crate::rules::{Book, Ctx};
    use crate::settings::NewGame;
    use crate::shuffle::{Fixed, deal};

    #[test]
    fn the_lists_read() {
        assert!(!LISTS.impossible.is_empty() && !LISTS.gaps.is_empty());
    }

    /// A checks file of a fake place holding `text`.
    fn one(text: &str) -> Result<Lists> {
        load(&[("areas/fake-hill/checks.toml", text)])
    }

    #[test]
    fn a_check_marked_twice_both_ways_or_without_a_why_is_refused() {
        let impossible = "[[check]]\nhash = 1\nname = \"Fake\"\nimpossible = \"x\"\n";
        let gap = "[[check]]\nhash = 1\nname = \"Fake\"\ngap = \"x\"\n";
        let got = one(&format!("{impossible}{gap}")).err().unwrap();
        assert!(
            format!("{got:#}")
                .contains("at areas/fake-hill/checks.toml:1 and areas/fake-hill/checks.toml:5"),
            "{got:#}"
        );
        assert!(one(&impossible.repeat(2)).is_err());
        assert!(one("[[check]]\nhash = 1\nimpossible = \" \"\n").is_err());
        let lists = one(&format!("{impossible}[[check]]\nhash = 2\ngap = \"y\"\n")).unwrap();
        assert_eq!((lists.impossible.len(), lists.gaps.len()), (1, 1));
        // A derived file holds no marks.
        assert!(
            (load(&[("areas/fake-hill/checks.derived.toml", impossible)])
                .unwrap()
                .impossible)
                .is_empty()
        );
    }

    #[test]
    fn marks_say_which_way_why_and_where() {
        let text = "[[check]]\nhash = 1\nimpossible = \"x\"\n\n[[check]]\nhash = 2\ngap = \"y\"\n";
        let marks = marks(&[("areas/fake-hill/checks.toml", text)]).unwrap();
        let one = &marks[&1];
        assert!(one.impossible);
        assert_eq!(one.why, "x");
        assert_eq!(one.origin.to_string(), "areas/fake-hill/checks.toml:1");
        assert!(!marks[&2].impossible);
        assert_eq!(marks[&2].origin.line, 5);
    }

    #[test]
    fn the_list_is_every_check_logic_reaches_no_copy_of() {
        let Some(romfs) = dev_dump() else { return };
        let settings = crate::settings::favorites::randomizer_and(every_kind());
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let fixed = Fixed::new();
        let deal = deal(&checks, &fixed, &new_game).unwrap();
        let start = fill::start(&new_game);
        let provable = fill::provable(&world, &checks, &deal, &start);
        let name = |h: u64| {
            let c = checks.iter().find(|c| c.hash == h);
            let named = Book::name(h).map(str::to_owned);
            let what = c.map(|c| format!("{} {}", c.area, c.holder));
            format!("{} ({h})", named.or(what).unwrap_or_default())
        };
        let gaps = &LISTS.gaps;
        let gap = |h: u64| gaps.iter().any(|g| g.hash == h);
        let unreached: BTreeSet<String> = (deal.free.iter())
            .filter(|c| !provable.contains(&c.hash) && !listed(c.hash) && !gap(c.hash))
            .map(|c| name(c.hash))
            .collect();
        let closed: BTreeSet<String> = (gaps.iter())
            .filter(|g| provable.contains(&g.hash))
            .map(|g| name(g.hash))
            .collect();
        let reached: BTreeSet<String> = (LISTS.impossible.iter())
            .filter(|e| provable.contains(&e.hash))
            .map(|e| name(e.hash))
            .collect();
        assert!(
            unreached.is_empty(),
            "logic reaches no copy of these, in neither list: a new gap to fix, or a check to list after review:\n{}",
            unreached.into_iter().collect::<Vec<_>>().join("\n")
        );
        assert!(
            reached.is_empty(),
            "listed, but logic reaches them:\n{}",
            reached.into_iter().collect::<Vec<_>>().join("\n")
        );
        assert!(
            closed.is_empty(),
            "listed gaps logic now reaches: take their `gap` out:\n{}",
            closed.into_iter().collect::<Vec<_>>().join("\n")
        );
    }
}
