//! The checks no age can ever get, as `logic/impossible.toml` lists them
//! after review. Generation leaves one out of the shuffle with its own
//! item only when it's listed and logic, holding every item, reaches no
//! copy of it (`fill::impossible`), so a gap in logic never pins an item.
//! `logic/gaps.toml` lists the unreached checks that are gaps in logic
//! still to fix: only the test reads it, and they stay shuffled.

use std::collections::HashSet;
use std::sync::LazyLock;

use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    #[serde(default)]
    check: Vec<Entry>,
}

/// One listed check.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    hash: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    name: String,
    /// Why no age gets it, in the game's terms.
    #[cfg_attr(not(test), allow(dead_code))]
    reason: String,
}

/// The list's file in the data tree.
pub(crate) const FILE: &str = "impossible.toml";

/// The known gaps' file in the data tree, read only by the test.
#[cfg(test)]
pub(crate) const GAPS_FILE: &str = "gaps.toml";

static LISTED: LazyLock<Vec<Entry>> =
    LazyLock::new(|| load(crate::rules::data::built_in(FILE)).expect(FILE));

fn load(text: &str) -> Result<Vec<Entry>> {
    let table: Table = toml::from_str(text)?;
    let mut seen = HashSet::new();
    for e in &table.check {
        ensure!(seen.insert(e.hash), "{} ({}) twice", e.name, e.hash);
        ensure!(!e.reason.trim().is_empty(), "{} gives no reason", e.name);
    }
    Ok(table.check)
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

#[cfg(test)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Gaps {
    #[serde(default)]
    check: Vec<Gap>,
}

/// One unreached check logic should reach: a gap still to fix.
#[cfg(test)]
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gap {
    hash: u64,
    name: String,
    #[allow(dead_code)]
    area: String,
    /// What logic lacks to reach it.
    why: String,
}

#[cfg(test)]
fn load_gaps(text: &str) -> Result<Vec<Gap>> {
    let table: Gaps = toml::from_str(text)?;
    let mut seen = HashSet::new();
    for g in &table.check {
        ensure!(seen.insert(g.hash), "{} ({}) twice", g.name, g.hash);
        ensure!(!g.why.trim().is_empty(), "{} gives no why", g.name);
    }
    Ok(table.check)
}

/// The list and the known gaps as loaded, for the logic snapshot: each
/// check's hash and why, by hash. Where an entry is written means nothing,
/// and its name is the names file's.
#[cfg(test)]
pub(crate) fn snapshot() -> (String, String) {
    let gaps = load_gaps(crate::rules::data::built_in(GAPS_FILE)).expect(GAPS_FILE);
    let mut listed: Vec<(u64, &str)> = LISTED.iter().map(|e| (e.hash, e.reason.as_str())).collect();
    let mut gaps: Vec<(u64, &str)> = gaps.iter().map(|g| (g.hash, g.why.as_str())).collect();
    listed.sort();
    gaps.sort();
    (format!("{listed:?}"), format!("{gaps:?}"))
}

/// Whether the check `hash` is listed as impossible.
pub fn listed(hash: u64) -> bool {
    LISTED.iter().any(|e| e.hash == hash)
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
    fn the_list_reads() {
        assert!(LISTED.iter().all(|e| !e.name.is_empty()));
    }

    #[test]
    fn a_check_twice_or_without_a_reason_is_refused() {
        let twice = "[[check]]\nhash = 1\nname = \"Fake\"\nreason = \"x\"\n";
        assert!(load(&twice.repeat(2)).is_err());
        assert!(load("[[check]]\nhash = 1\nname = \"Fake\"\nreason = \" \"\n").is_err());
    }

    fn gaps() -> Vec<Gap> {
        load_gaps(crate::rules::data::built_in(GAPS_FILE)).expect(GAPS_FILE)
    }

    #[test]
    fn the_gaps_read_and_none_is_also_listed_impossible() {
        let gaps = gaps();
        assert!(gaps.iter().all(|g| !g.name.is_empty()));
        let both: Vec<&str> = (gaps.iter())
            .filter(|g| listed(g.hash))
            .map(|g| g.name.as_str())
            .collect();
        assert!(both.is_empty(), "both a gap and impossible: {both:?}");
    }

    #[test]
    fn a_gap_twice_or_without_a_why_is_refused() {
        let twice = "[[check]]\nhash = 1\nname = \"Fake\"\narea = \"Fake\"\nwhy = \"x\"\n";
        assert!(load_gaps(&twice.repeat(2)).is_err());
        let blank = "[[check]]\nhash = 1\nname = \"Fake\"\narea = \"Fake\"\nwhy = \"\"\n";
        assert!(load_gaps(blank).is_err());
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
        let gaps = gaps();
        let gap = |h: u64| gaps.iter().any(|g| g.hash == h);
        let unreached: BTreeSet<String> = (deal.free.iter())
            .filter(|c| !provable.contains(&c.hash) && !listed(c.hash) && !gap(c.hash))
            .map(|c| name(c.hash))
            .collect();
        let closed: BTreeSet<String> = (gaps.iter())
            .filter(|g| provable.contains(&g.hash))
            .map(|g| name(g.hash))
            .collect();
        let reached: BTreeSet<String> = (LISTED.iter())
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
            "listed gaps logic now reaches: take them out of logic/gaps.toml:\n{}",
            closed.into_iter().collect::<Vec<_>>().join("\n")
        );
    }
}
