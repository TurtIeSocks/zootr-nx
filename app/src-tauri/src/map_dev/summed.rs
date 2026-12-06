//! A check's "Summed up" in dev mode (logic layout spec, phase 2): the
//! item sets that get it, for the installed seed's settings or, with none,
//! every shuffle on, and whether that seed has it in logic. The search
//! runs over the whole world once for the logic and the seed, the first
//! time a card asks, and every card after reads it.

use std::collections::{HashMap, HashSet};

use ounce_formats::Romfs;
use serde::Serialize;
use specta::Type;
use zootr::checks;
use zootr::history::History;
use zootr::logic::World;
use zootr::logic::sets::{KEEP, Sets};
use zootr::names::Names;
use zootr::rules::{Book, Ctx};
use zootr::settings::NewGame;

/// The sets a card lists. It counts the rest.
pub(crate) const SHOWN: usize = 8;

/// The installed seed, as a card names it.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct SeedLabel {
    id: u32,
    /// Its name in the history, empty when it has none.
    name: String,
}

/// The game a card reads the code's pieces and the sets for.
pub(crate) struct Seed {
    /// The installed seed. None for a game with every shuffle on.
    pub(crate) label: Option<SeedLabel>,
    pub(crate) new_game: NewGame,
    /// What the seed put at each check.
    placed: HashMap<u64, String>,
}

/// The installed seed's game, its doors where it rolled them, or with none
/// a game with every shuffle on.
pub(crate) fn seed(romfs: &Romfs) -> anyhow::Result<Seed> {
    let history = History::load()?;
    let Some(id) = history.installed().id else {
        return Ok(Seed {
            label: None,
            new_game: NewGame::from_settings(&zootr::ledger::every_shuffle(), &[])?,
            placed: HashMap::new(),
        });
    };
    let entry = history.get(id)?;
    let report = history.report(id)?;
    let doors: Vec<(&str, &str)> = (report.entrances.iter())
        .map(|d| (d.id.as_str(), d.dungeon.as_str()))
        .collect();
    let new_game = zootr::generate::known_game(
        romfs,
        entry.brief.seed,
        &entry.settings,
        &entry.extras,
        &doors,
        &report.spawns,
    )?;
    Ok(Seed {
        label: Some(SeedLabel {
            id,
            name: entry.label.name.clone(),
        }),
        new_game,
        placed: (report.spots.into_iter())
            .map(|s| (s.hash, s.item))
            .collect(),
    })
}

/// The world's sets for one logic and one game, and what the seed reaches.
pub(crate) struct Summed {
    world: World,
    sets: Sets,
    names: Names,
    label: Option<SeedLabel>,
    /// The checks the seed's playthrough reaches, with every item where it
    /// put it. None with no seed.
    reached: Option<HashSet<u64>>,
}

/// Searches the world `book` builds for `seed`'s game. Its pool is what
/// the seed dealt, or with no seed what each check it deals holds in the
/// vanilla game.
pub(crate) fn summed(romfs: &Romfs, book: &Book, seed: &Seed) -> anyhow::Result<Summed> {
    let dealt = checks::dealt(romfs, &seed.new_game)?;
    let world = World::build(romfs, book, &Ctx::new(&seed.new_game), &dealt)?;
    let held: HashMap<u64, &str> = match seed.label {
        Some(_) => (seed.placed.iter())
            .map(|(h, i)| (*h, i.as_str()))
            .collect(),
        None => (dealt.iter())
            .map(|c| (c.hash, zootr::keys::held(c)))
            .collect(),
    };
    let mut pool: HashMap<&str, u32> = HashMap::new();
    for item in held.values() {
        *pool.entry(item).or_default() += 1;
    }
    let start = zootr::fill::start(&seed.new_game);
    let sets = Sets::new(&world, &start, &pool, KEEP);
    let reached = (seed.label.is_some()).then(|| world.play(&start, &held).reached);
    // An event has no actor to name it by: it reads as its id made readable.
    let names = Names::load(romfs, pool.keys().copied())?.keys(seed.new_game.key_modes());
    Ok(Summed {
        sets,
        names,
        label: seed.label.clone(),
        reached,
        world,
    })
}

/// One item of a set, named as the app names it elsewhere.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct SetItem {
    name: String,
    /// Copies of it the set asks for.
    count: u32,
}

/// A check's "Summed up".
#[derive(Debug, PartialEq, Serialize, Type)]
pub(crate) struct DevSets {
    /// The sets that get it, smallest first, at most [`SHOWN`].
    sets: Vec<Vec<SetItem>>,
    /// How many more sets the search found.
    more: u32,
    /// The search kept as many sets as it keeps a node: there may be more.
    capped: bool,
    /// The installed seed, whose settings the sets are for. None for every
    /// shuffle on.
    seed: Option<SeedLabel>,
    /// The seed deals the check.
    dealt: bool,
    /// The seed's playthrough reaches it, every item where it put it. None
    /// with no seed.
    in_logic: Option<bool>,
}

impl Summed {
    /// Check `hash`'s sets, and whether the seed has it in logic.
    pub(crate) fn of(&self, hash: u64) -> DevSets {
        let found = self.sets.of(&self.world, hash);
        let capped = found.len() == KEEP;
        let more = found.len().saturating_sub(SHOWN) as u32;
        let sets = (found.into_iter().take(SHOWN))
            .map(|set| {
                (set.into_iter())
                    .map(|(actor, count)| SetItem {
                        name: self.names.item(&actor),
                        count,
                    })
                    .collect()
            })
            .collect();
        DevSets {
            sets,
            more,
            capped,
            seed: self.label.clone(),
            dealt: self.world.locations.iter().any(|l| l.hash == hash),
            in_logic: (self.reached.as_ref()).map(|r| r.contains(&hash)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dev dump, whose names the rules' game names come from (zootr's
    /// `needs_names!`).
    fn dump() -> Option<Romfs> {
        let dump = std::path::Path::new("../../dump/oot.nup");
        let run = zootr::progress::Run::silent();
        dump.exists()
            .then(|| zootr::game::prepare(dump, None, &run).unwrap())
    }

    fn every_shuffle(label: Option<SeedLabel>, romfs: &Romfs) -> Seed {
        let new_game = NewGame::from_settings(&zootr::ledger::every_shuffle(), &[]).unwrap();
        let placed = (checks::dealt(romfs, &new_game).unwrap().iter())
            .map(|c| (c.hash, zootr::keys::held(c).to_owned()))
            .collect();
        Seed {
            label,
            new_game,
            placed,
        }
    }

    #[test]
    fn a_seed_says_whether_its_playthrough_reaches_each_check() {
        let Some(romfs) = dump() else {
            return;
        };
        let label = SeedLabel {
            id: 7,
            name: "Fake Seed".into(),
        };
        let seed = every_shuffle(Some(label.clone()), &romfs);
        let summed = summed(&romfs, &Book::load().unwrap(), &seed).unwrap();
        let hashes: Vec<u64> = summed.world.locations.iter().map(|l| l.hash).collect();
        let cards: Vec<DevSets> = hashes.iter().map(|&h| summed.of(h)).collect();
        assert!(cards.iter().all(|c| c.seed.as_ref() == Some(&label)));
        assert!(cards.iter().any(|c| c.in_logic == Some(true)));
        assert!(cards.iter().any(|c| c.in_logic == Some(false)));
        for c in &cards {
            assert!(
                c.in_logic == Some(false) || !c.sets.is_empty(),
                "in logic with no set: {c:?}"
            );
        }
    }

    #[test]
    fn every_shuffle_on_lists_named_sets_and_no_status() {
        let Some(romfs) = dump() else {
            return;
        };
        let seed = every_shuffle(None, &romfs);
        let summed = summed(&romfs, &Book::load().unwrap(), &seed).unwrap();
        let hashes: Vec<u64> = summed.world.locations.iter().map(|l| l.hash).collect();
        let cards: Vec<DevSets> = hashes.iter().map(|&h| summed.of(h)).collect();
        assert!(cards.iter().all(|c| c.dealt && c.in_logic.is_none()));
        assert!(cards.iter().all(|c| c.sets.len() <= SHOWN));
        let full = (cards.iter().find(|c| c.more > 0)).expect("a check with more sets than shown");
        assert_eq!(full.sets.len(), SHOWN);
        let items = cards.iter().flat_map(|c| c.sets.iter().flatten());
        for item in items {
            assert!(!item.name.contains('_'), "{} reads as an id", item.name);
        }
        let sizes = |c: &DevSets| -> Vec<u32> {
            (c.sets.iter())
                .map(|s| s.iter().map(|i| i.count).sum())
                .collect()
        };
        assert!(cards.iter().all(|c| sizes(c).is_sorted()), "cheapest first");
        let undealt = summed.of(1);
        assert!(!undealt.dealt && undealt.sets.is_empty());
    }
}
