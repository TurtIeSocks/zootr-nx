//! The checks no age can ever get, as `logic/impossible.toml` lists them
//! after review. Generation leaves one out of the shuffle with its own
//! item only when it's listed and logic, holding every item, reaches no
//! copy of it (`fill::impossible`), so a gap in logic never pins an item.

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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    hash: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    name: String,
    /// Why no age gets it, in the game's terms.
    #[cfg_attr(not(test), allow(dead_code))]
    reason: String,
}

/// The list's file in `logic/`, built in here rather than with the rules.
#[cfg(test)]
pub(crate) const FILE: &str = "impossible.toml";

static LISTED: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    load(include_str!("../logic/impossible.toml")).expect("logic/impossible.toml")
});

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
        let unreached: BTreeSet<String> = (deal.free.iter())
            .filter(|c| !provable.contains(&c.hash) && !listed(c.hash))
            .map(|c| name(c.hash))
            .collect();
        let reached: BTreeSet<String> = (LISTED.iter())
            .filter(|e| provable.contains(&e.hash))
            .map(|e| name(e.hash))
            .collect();
        assert!(
            unreached.is_empty(),
            "logic reaches no copy of these, unlisted: a gap to fix, or a check to list after review:\n{}",
            unreached.into_iter().collect::<Vec<_>>().join("\n")
        );
        assert!(
            reached.is_empty(),
            "listed, but logic reaches them:\n{}",
            reached.into_iter().collect::<Vec<_>>().join("\n")
        );
    }
}
