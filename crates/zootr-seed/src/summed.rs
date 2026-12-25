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
use crate::{ledger, start_edits};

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
        Ok(Self {
            checks: ledger::dealt_and_listed(romfs)?,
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
    use crate::known::item;
    use crate::rules::{Have, Need, data, waterfall};
    use crate::settings::NewGame;
    use zootr_logic::engine::fixture::{at, hill, item as one};

    /// A hill with a check that takes nothing, one that takes the Hookshot
    /// or a Bow and a Bomb Bag, and one nothing opens.
    #[test]
    fn a_check_lists_its_sets_by_name_and_whether_the_seed_reaches_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let hookshot = one(item::HOOKSHOT.get());
        let bow = one(item::WEAPON_RANGE_BOW.get());
        let both = Need::All(vec![bow, one(item::BOMB_BAG_SMALL.get())]);
        let checks = vec![
            at(1, 0, Need::Always),
            at(2, 0, Need::Any(vec![both, hookshot])),
            at(3, 0, Need::Never),
        ];
        let world = World::of(hill(Need::Always, checks, vec![]));
        let items = [item::HOOKSHOT, item::WEAPON_RANGE_BOW, item::BOMB_BAG_SMALL];
        let pool = items.iter().map(|i| (i.get(), 1)).collect();
        let label = SeedLabel {
            id: 7,
            name: "Fake Seed".into(),
        };
        let mut summed = Summed {
            sets: Sets::new(&world, &Have::default(), &pool, KEEP),
            names: SeedNames::load(&romfs, items).unwrap(),
            label: Some(label.clone()),
            reached: Some(HashSet::from([1])),
            world,
        };
        let read = |summed: &Summed, hash| {
            let card = summed.of(hash);
            assert!(!card.capped);
            assert_eq!(card.dealt, hash < 4);
            let sets = card.sets.iter();
            let sets = sets.map(|s| s.iter().map(|i| (i.name.clone(), i.count)).collect());
            (sets.collect::<Vec<Vec<_>>>(), card.seed, card.in_logic)
        };
        let one_of = |name: &str| (name.to_owned(), 1);
        let hookshot = vec![one_of("Hookshot")];
        let both = vec![one_of("Bomb Bag"), one_of("Fairy Bow")];
        let seed = Some(label);
        assert_eq!(
            read(&summed, 1),
            (vec![vec![]], seed.clone(), Some(true)),
            "one set, with nothing in it"
        );
        assert_eq!(
            read(&summed, 2),
            (vec![hookshot, both], seed.clone(), Some(false)),
            "the smallest first"
        );
        assert_eq!(read(&summed, 3), (vec![], seed.clone(), Some(false)));
        assert_eq!(read(&summed, 4), (vec![], seed, Some(false)), "not dealt");
        (summed.label, summed.reached) = (None, None);
        assert_eq!(read(&summed, 1), (vec![vec![]], None, None), "no seed");
    }

    #[test]
    fn a_check_the_game_doesnt_deal_still_reads_its_waterfall_and_code() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Checks::read(&romfs).unwrap();
        let book = Book::built_in().unwrap();
        let marks = crate::impossible::marks(data::tree()).unwrap();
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
            let fall = waterfall::waterfall(book, &marks, hash);
            ruled += usize::from(
                fall.place.is_some() && (!fall.copies.is_empty() || fall.hand.is_some()),
            );
            let lines = game.added(book, &ctx, hash);
            added += lines.unwrap_or_else(|e| panic!("{hash}: {e:#}")).len();
        }
        assert!(ruled > 0, "an undealt check's place, room and rule read");
        assert!(added > 0, "an undealt check has pieces the code adds");
    }
}
