//! The world the bypass audit and the always list play (leak net spec):
//! every check and loose item in logic, as `logic sample` has them, with
//! the Randomizer favorite and every ability shuffle on, so holding
//! nothing means nothing.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use ounce_formats::Romfs;

use super::scope::Scope;
use super::{Data, World, rooms};
use crate::entrances::DUNGEONS;
use crate::rules::rooms::{Place, place_of, room_part};
use crate::rules::{Book, Ctx, Have, Need};
use crate::settings::{self, NewGame, Settings};
use crate::world::Era;
use crate::{checks, fill};

/// The shuffles that take an ability away until its item is found.
pub const ABILITY_SHUFFLES: [&str; 6] = [
    settings::SHUFFLE_NUT_BAG,
    settings::SHUFFLE_STICK_BAG,
    settings::SHUFFLE_KOKIRI_WALLET,
    settings::SHUFFLE_LIFT,
    settings::SHUFFLE_SWIM,
    settings::SHUFFLE_JUMP,
];

/// The Randomizer favorite with every ability shuffle on.
pub fn settings() -> Settings {
    let mut out = settings::favorites::randomizer();
    out.extend(ABILITY_SHUFFLES.map(|s| (s.to_owned(), true.into())));
    out
}

/// Each item the checks hold and the shuffles' bags add, a copy a line.
fn pool<'a>(new_game: &NewGame, checks: &'a [checks::ItemCheck]) -> impl Iterator<Item = &'a str> {
    let added = crate::starter_bags::added(new_game);
    checks.iter().map(crate::keys::held).chain(added)
}

/// The world with [`settings`], and where its live checks stand.
pub struct Bare {
    pub new_game: NewGame,
    pub ctx: Ctx,
    pub world: World,
    /// The start, every check's item and the items the shuffles add.
    pub everything: Have,
    pub(super) rooms: rooms::RoomPlaces,
    /// Every check and pickup the world places.
    pub checks: Vec<checks::ItemCheck>,
}

impl Bare {
    pub fn build(romfs: &Romfs, book: &Book) -> Result<Self> {
        Self::build_with(romfs, book, Settings::new())
    }

    /// [`Self::build`] with `extra` over [`settings`] (`cows` on).
    pub fn build_with(romfs: &Romfs, book: &Book, extra: Settings) -> Result<Self> {
        let mut settings = settings();
        settings.extend(extra);
        let new_game = NewGame::from_settings(&settings, &[])?;
        let ctx = Ctx::new(&new_game);
        let mut every = checks::all(romfs)?;
        every.extend(crate::pickups::every(romfs)?);
        // The checks a setting adds, none under [`settings`].
        every.extend(crate::cows::dealt(romfs, new_game.cows)?);
        every.extend(crate::fish::dealt(romfs, new_game.fishsanity)?);
        let mut data = Data::read(romfs, &every)?;
        let world = World::from_data(&mut data, book, &ctx, &every)?;
        let rooms = rooms::RoomPlaces::new(&book.rooms, &book.places, &data.exits)?;
        let everything = fill::everything(&fill::start(&new_game), pool(&new_game, &every));
        Ok(Self {
            new_game,
            ctx,
            world,
            everything,
            rooms,
            checks: every,
        })
    }

    /// The copies of each item the checks and the shuffles' bags give.
    pub fn pool(&self) -> HashMap<&str, u32> {
        let mut out = HashMap::new();
        for item in pool(&self.new_game, &self.checks) {
            *out.entry(item).or_default() += 1;
        }
        out
    }

    /// What Link holds at `scope` at `era`: the favorite's start, which is
    /// nothing, and the cheapest set a dungeon's inside rule asks. `None`
    /// when `era` has no way in.
    pub fn at(&self, scope: &Scope, era: Era) -> Option<Have> {
        if scope.from[era as usize].is_empty() {
            return None;
        }
        let mut have = fill::start(&self.new_game);
        if let Some(enter) = &scope.enter {
            cheapest(enter, era)?.add_to(&mut have);
        }
        Some(have)
    }

    /// Every scope a check stands in: each dungeon's id (`deku-tree`),
    /// then each overworld area's folder (`kokiri-forest`).
    pub fn ids(&self) -> Vec<String> {
        let world = &self.world;
        let dungeon = |map: &str| {
            (DUNGEONS.iter()).any(|d| d.node == map || d.boss.is_some_and(|b| b == map))
        };
        let areas: BTreeSet<String> = (world.locations.iter())
            .map(|l| world.places[l.place].0.as_str())
            .map(|n| n.split_once('#').map_or(n, |(map, _)| map))
            .filter(|map| !dungeon(map))
            .map(super::regions::area)
            .collect();
        (DUNGEONS.iter().map(|d| d.id.to_owned()))
            .chain(areas)
            .collect()
    }

    /// The room and part, as room files write them (`12b`), of the check
    /// `hash` at the place `place`: a hand region's name, or `-` where no
    /// live room holds it.
    pub fn part(&self, place: usize, hash: u64) -> String {
        let node = &self.world.places[place].0;
        let live = self.rooms.parts(hash).into_iter();
        match live.into_iter().find(|(n, _)| n == node) {
            Some((_, (room, part))) => room_part(room, part),
            None => node.split_once('#').map_or("-", |(_, p)| p).to_owned(),
        }
    }
}

/// The scope id `logic sample` takes for `place`: a dungeon's id, or its
/// maps' area.
fn scope_id(place: &Place) -> Option<String> {
    match &place.rooms {
        Some(node) => (DUNGEONS.iter())
            .find(|d| d.node == node.as_str())
            .map(|d| d.id.to_owned()),
        None => (place.maps.first()).map(|(_, node)| super::regions::area(node)),
    }
}

/// Each place's folder under `areas/` (`haunted-wasteland`), by its scope id.
pub fn folders(book: &Book) -> BTreeMap<String, String> {
    (book.places.iter())
        .filter_map(|p| Some((scope_id(p)?, p.folder.clone())))
        .collect()
}

/// Each live place by its folder (`dodongos-cavern`): its scope id, and
/// its rooms' derive folder.
pub fn live(book: &Book) -> BTreeMap<String, (String, String)> {
    (book.rooms.iter().filter(|r| r.live))
        .filter_map(|r| {
            let place = place_of(&book.places, &r.node)?;
            let dungeon = DUNGEONS.iter().find(|d| d.node == r.node.as_str());
            let id = dungeon.map_or(r.folder.clone(), |d| d.id.to_owned());
            Some((place.folder.clone(), (id, r.folder.clone())))
        })
        .collect()
}

/// Items by actor, with copies, and flags: what [`cheapest`] makes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Set {
    pub items: BTreeMap<String, u32>,
    pub flags: BTreeSet<String>,
}

impl Set {
    fn size(&self) -> u32 {
        self.items.values().sum::<u32>() + self.flags.len() as u32
    }

    /// Both at once: each actor's larger count, every flag.
    pub(crate) fn and(mut self, other: Set) -> Set {
        for (a, n) in other.items {
            let have = self.items.entry(a).or_default();
            *have = (*have).max(n);
        }
        self.flags.extend(other.flags);
        self
    }

    pub fn add_to(&self, have: &mut Have) {
        for (a, n) in &self.items {
            (0..*n).for_each(|_| have.add(a));
        }
        self.flags.iter().for_each(|f| have.set(f));
    }
}

/// The smallest set that meets `need` at `era`, from nothing: the first
/// actor of an item choice, the smallest way of an `or`. `None` when
/// nothing meets it there.
pub fn cheapest(need: &Need, era: Era) -> Option<Set> {
    match need {
        Need::Always => Some(Set::default()),
        Need::Never | Need::Setting(_) => None,
        Need::Era(e) => (*e == era).then(Set::default),
        Need::Flag(f) => Some(Set {
            flags: BTreeSet::from([f.clone()]),
            ..Set::default()
        }),
        Need::Items { count: 0, .. } => Some(Set::default()),
        Need::Items { actors, count } => Some(Set {
            items: BTreeMap::from([(actors.first()?.clone(), *count)]),
            ..Set::default()
        }),
        Need::All(needs) => (needs.iter()).try_fold(Set::default(), |set, n| {
            cheapest(n, era).map(|more| set.and(more))
        }),
        Need::Any(needs) => (needs.iter())
            .filter_map(|n| cheapest(n, era))
            .min_by_key(Set::size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(actors: &[&str], count: u32) -> Need {
        Need::Items {
            actors: actors.iter().map(|a| a.to_string()).collect(),
            count,
        }
    }

    #[test]
    fn the_cheapest_set_takes_the_smallest_way_and_both_halves() {
        let need = Need::All(vec![
            Need::Any(vec![items(&["Item_FakeA"], 2), items(&["Item_FakeB"], 1)]),
            Need::Flag("#0000002a".into()),
        ]);
        let set = cheapest(&need, Era::Child).unwrap();
        assert_eq!(set.items, BTreeMap::from([("Item_FakeB".into(), 1)]));
        assert_eq!(set.flags, BTreeSet::from(["#0000002a".to_owned()]));
        let mut have = Have::default();
        set.add_to(&mut have);
        assert!(need.met(&have, Era::Child));
    }

    #[test]
    fn an_age_the_need_shuts_out_has_no_set() {
        let need = Need::All(vec![Need::Era(Era::Adult), items(&["Item_FakeA"], 1)]);
        assert_eq!(cheapest(&need, Era::Child), None);
        assert!(cheapest(&need, Era::Adult).is_some());
        assert_eq!(cheapest(&Need::Setting("fake".into()), Era::Adult), None);
    }

    #[test]
    fn nothing_held_shuffles_every_ability() {
        let new_game = NewGame::from_settings(&settings(), &[]).unwrap();
        assert!(new_game.shuffle_lift && new_game.shuffle_swim && new_game.shuffle_jump);
        assert!(new_game.shuffle_nut_bag && new_game.shuffle_stick_bag);
        assert!(new_game.shuffle_kokiri_wallet);
    }
}
