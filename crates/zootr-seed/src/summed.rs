//! A check's "Summed up" in dev mode (logic layout spec, phase 2): the
//! item sets that get it, for the installed seed's settings or, with none,
//! every shuffle on, and whether that seed has it in logic. The search
//! runs over the whole world once for the logic and the seed, the first
//! time a card asks, and every card after reads it.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use serde::Serialize;

use crate::checks::ItemCheck;
use crate::generate::{Extras, Report, Rolled, known_game};
use crate::holders::{roster, shops};
use crate::keys::KeyModes;
use crate::known::ItemName;
use crate::logic::World;
use crate::logic::added::{self, Added};
use crate::logic::sets::{KEEP, Sets};
use crate::rules::{Book, Ctx};
use crate::seed_names::SeedNames;
use crate::settings::{Settings, every_shuffle};
use crate::start_edits;

/// The installed seed, as a card names it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SeedLabel {
    pub id: u32,
    /// Its name in the history, empty when it has none.
    pub name: String,
}

/// The game a card reads the code's pieces and the sets for.
pub struct Seed {
    /// The run's seed. None for a game with every shuffle on.
    pub label: Option<SeedLabel>,
    pub new_game: Rolled,
    /// What the seed put at each check.
    placed: HashMap<u64, String>,
}

impl Seed {
    /// A game with every shuffle on.
    pub fn every() -> Result<Self> {
        Ok(Self {
            label: None,
            new_game: start_edits::new_game(&every_shuffle())?.into(),
            placed: HashMap::new(),
        })
    }

    /// The game of the seed `label` names, dealt with `settings` and
    /// `extras`, its doors and items where its `report` says.
    pub fn known(
        romfs: &Romfs,
        label: SeedLabel,
        settings: &Settings,
        extras: &Extras,
        report: Report,
    ) -> Result<Self> {
        let doors: Vec<(&str, &str)> = (report.entrances.iter())
            .map(|d| (d.id.as_str(), d.dungeon.as_str()))
            .collect();
        let new_game = known_game(romfs, report.seed, settings, extras, &doors, &report.spawns)?;
        Ok(Self {
            label: Some(label),
            new_game,
            placed: (report.spots.into_iter())
                .map(|s| (s.hash, s.item))
                .collect(),
        })
    }
}

/// What a card reads of the game: every check, and the shops' slots.
pub struct Checks {
    pub checks: Vec<ItemCheck>,
    slots: Vec<shops::Slot>,
}

impl Checks {
    /// Every check, dealt with every shuffle on or not, so a check no seed
    /// deals still has a card.
    pub fn read(romfs: &Romfs) -> Result<Self> {
        let every = start_edits::new_game(&every_shuffle())?;
        let checks = (roster::dealt(romfs, &every)?.into_iter())
            .chain(roster::all(romfs)?)
            .collect();
        Ok(Self {
            checks,
            slots: shops::slots(romfs)?,
        })
    }

    /// What the solver's code adds to check `hash` for `ctx`'s game, dealt
    /// in it or not.
    pub fn added(&self, book: &Book, ctx: &Ctx, hash: u64) -> Result<Vec<Added>> {
        let check = (self.checks.iter())
            .find(|c| c.hash == hash)
            .with_context(|| format!("{hash} isn't a check of the dump's"))?;
        added::of(book, ctx, check, &self.slots)
    }
}

/// The world's sets for one logic and one game, and what the seed reaches.
pub struct Summed {
    world: World,
    sets: Sets,
    names: SeedNames,
    label: Option<SeedLabel>,
    /// The checks the seed's playthrough reaches, with every item where it
    /// put it. None with no seed.
    reached: Option<HashSet<u64>>,
}

/// One item of a set, named as the app names it elsewhere.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SetItem {
    name: String,
    /// Copies of it the set asks for.
    count: u32,
}

/// A check's "Summed up".
#[derive(Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DevSets {
    /// Every set the search found that gets it, smallest first.
    sets: Vec<Vec<SetItem>>,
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
    /// Searches the world `book` builds for `seed`'s game. Its pool is what
    /// the seed dealt, or with no seed what each check it deals holds in the
    /// vanilla game.
    pub fn new(romfs: &Romfs, book: &Book, seed: &Seed) -> Result<Self> {
        let dealt = roster::dealt(romfs, &seed.new_game)?;
        let world = World::build(romfs, book, &seed.new_game.ctx(), &dealt)?;
        let held: HashMap<u64, &str> = match seed.label {
            Some(_) => (seed.placed.iter())
                .map(|(h, i)| (*h, i.as_str()))
                .collect(),
            None => (dealt.iter())
                .map(|c| (c.hash, crate::keys::held(c)))
                .collect(),
        };
        let mut pool: HashMap<&str, u32> = HashMap::new();
        for item in held.values() {
            *pool.entry(item).or_default() += 1;
        }
        let start = crate::logic::held::start(&seed.new_game);
        let sets = Sets::new(&world, &start, &pool, KEEP);
        let reached = (seed.label.is_some()).then(|| world.play(&start, &held).reached);
        // An event has no actor to name it by: it reads as its id made readable.
        let items: Vec<ItemName> = pool.keys().map(|i| ItemName::of(i)).collect();
        let names = SeedNames::load(romfs, &items)?.keys(KeyModes::of(&seed.new_game));
        Ok(Self {
            sets,
            names,
            label: seed.label.clone(),
            reached,
            world,
        })
    }

    /// Check `hash`'s sets, and whether the seed has it in logic.
    pub fn of(&self, hash: u64) -> DevSets {
        let found = self.sets.of(&self.world, hash);
        let capped = found.len() == KEEP;
        let sets = (found.into_iter())
            .map(|set| {
                (set.into_iter())
                    .map(|(actor, count)| SetItem {
                        name: self.names.item(&ItemName::of(&actor)),
                        count,
                    })
                    .collect()
            })
            .collect();
        DevSets {
            sets,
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
    use crate::rules::{data, waterfall};
    use crate::settings::NewGame;

    fn every_shuffle(label: Option<SeedLabel>, romfs: &Romfs) -> Seed {
        let new_game = crate::start_edits::new_game(&crate::settings::every_shuffle()).unwrap();
        let placed = (crate::holders::roster::dealt(romfs, &new_game)
            .unwrap()
            .iter())
        .map(|c| (c.hash, crate::keys::held(c).to_owned()))
        .collect();
        Seed {
            label,
            new_game: new_game.into(),
            placed,
        }
    }

    #[test]
    fn a_seed_says_whether_its_playthrough_reaches_each_check() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let label = SeedLabel {
            id: 7,
            name: "Fake Seed".into(),
        };
        let seed = every_shuffle(Some(label.clone()), &romfs);
        let summed = Summed::new(&romfs, &Book::load().unwrap(), &seed).unwrap();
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
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let seed = every_shuffle(None, &romfs);
        let summed = Summed::new(&romfs, &Book::load().unwrap(), &seed).unwrap();
        let hashes: Vec<u64> = summed.world.locations.iter().map(|l| l.hash).collect();
        let cards: Vec<DevSets> = hashes.iter().map(|&h| summed.of(h)).collect();
        assert!(cards.iter().all(|c| c.dealt && c.in_logic.is_none()));
        assert!(cards.iter().all(|c| c.sets.len() <= KEEP));
        let full = (cards.iter().find(|c| c.capped)).expect("a check with as many sets as kept");
        assert_eq!(full.sets.len(), KEEP);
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

    #[test]
    fn a_check_the_game_doesnt_deal_still_reads_its_waterfall_and_code() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Checks::read(&romfs).unwrap();
        let book = Book::load().unwrap();
        let marks = crate::impossible::marks(data::BUILT_IN).unwrap();
        // The vanilla game deals nothing: no shuffle is on.
        let vanilla = NewGame::default();
        let dealt: std::collections::HashSet<u64> =
            (crate::holders::roster::dealt(&romfs, &vanilla).unwrap())
                .iter()
                .map(|c| c.hash)
                .collect();
        let ctx = Ctx::unrolled(&vanilla);
        let undealt: Vec<u64> = (game.checks.iter())
            .map(|c| c.hash)
            .filter(|h| !dealt.contains(h))
            .collect();
        assert!(!undealt.is_empty());
        let (mut ruled, mut added) = (0, 0);
        for &hash in &undealt {
            let fall = waterfall::waterfall(&book, &marks, hash);
            ruled += usize::from(
                fall.place.is_some() && (!fall.copies.is_empty() || fall.hand.is_some()),
            );
            let lines = game.added(&book, &ctx, hash);
            added += lines.unwrap_or_else(|e| panic!("{hash}: {e:#}")).len();
        }
        assert!(ruled > 0, "an undealt check's place, room and rule read");
        assert!(added > 0, "an undealt check has pieces the code adds");
    }
}
