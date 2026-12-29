//! Where each of the installed seed's checks stands in logic for what Link
//! holds: the Checks tab's colours, age badges and what a check lacks.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use anyhow::Result;
use serde::Serialize;

use crate::entrances::Spawns;
use crate::gamedata::GameData;
use crate::gamedata::{got_key, has_got_flag, held_key};
use crate::generate::{Extras, Held, Spot, known_game};
use crate::inventory::kept_as;
use crate::known::{ItemName, item};
use crate::logic::{Fewest, Gives, Source, World, regions};
use crate::rules::{Have, Words};
use crate::savefile::Change;
use crate::settings::Settings;
use crate::vocab::Deed;
use crate::world::Era;
use ounce_romfs::Romfs;
use zootr_ids::dogs::Spots;

mod details;
mod events;
pub use details::Details;
use events::{Event, event_areas, raw};

/// A check's standing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Done,
    InLogic,
    /// The fewest items found that get Link to it and get it, from what he
    /// holds: each item actor, once per copy (`logic::Fewest`).
    Needs {
        items: Vec<String>,
    },
    /// No seed's logic to ask, logic has no copy of it, no items get Link
    /// to it, or generation left it out as impossible.
    Unknown,
}

/// The one age that can get a check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Age {
    Child,
    Adult,
}

impl Age {
    fn of(era: Era) -> Self {
        match era {
            Era::Child => Self::Child,
            Era::Adult => Self::Adult,
        }
    }
}

/// A seed's logic, what Link holds by it, and where each check stood when
/// last asked.
pub struct Standing {
    world: World,
    fewest: Fewest,
    words: Words,
    /// Each item actor the rules name, and the save value that says Link
    /// holds it.
    keys: Vec<(ItemName, u32)>,
    /// Each of those items the save marks as got, and the value that marks
    /// it (its `IsGet`), which stays set once a count is spent.
    got: Vec<(String, u32)>,
    /// Each event, boss defeat and planted soil, and the save value that
    /// says it's done.
    events: Vec<Event>,
    /// The save's last value for each of `keys`, `got` and `events`.
    values: HashMap<u32, u32>,
    /// What Link holds, with every event the save says he has done and
    /// every flag he reaches by it.
    have: Have,
    /// [`Self::have`] with every event he could go and do as well: the
    /// ways a check's details route along.
    open: Have,
    /// The places Link reaches with [`Self::open`], by index.
    open_seen: Vec<bool>,
    reached: HashSet<u64>,
    /// The places Link reaches with what he holds, by index.
    seen: Vec<bool>,
    /// Each place's area by name ([`Words::area`]), by index.
    areas: Vec<String>,
    /// The age each one-age check reached needs something done as first.
    first: HashMap<u64, Age>,
    /// The fewest items found that get each check Link can't get yet.
    needs: HashMap<u64, Vec<String>>,
    /// The checks generation left out as impossible (`Spot::impossible`).
    left: HashSet<u64>,
    /// The checks its seed leaves unshuffled whose standing it says beside
    /// the seed's own ([`Standing::beside`]).
    beside: Vec<u64>,
    /// The places Link reaches holding every item the rules name.
    ever: Vec<bool>,
    statuses: HashMap<u64, CheckStatus>,
}

impl Standing {
    /// The standing of seed `seed`'s logic, its dungeon doors as the player
    /// knows them, its starts `spawns` and its moved dogs `dogs`
    /// ([`known_game`]), Link holding nothing yet. `spots` are the seed's,
    /// for the keys it lays ([`crate::layouts::book`]): none for a game with
    /// no seed.
    #[allow(clippy::too_many_arguments)]
    pub fn known(
        romfs: &Romfs,
        seed: u64,
        settings: &Settings,
        extras: &Extras,
        known: &[(&str, &str)],
        spawns: &Spawns,
        dogs: &Spots,
        spots: &[Spot],
        gd: &GameData,
    ) -> Result<Self> {
        let new_game = known_game(romfs, seed, settings, extras, known, spawns, dogs)?;
        let held = crate::layouts::held(spots);
        let (world, words) = crate::generate::world_of(romfs, &new_game, &held)?;
        Self::new(world, words, new_game.plant_beans, gd)
    }

    /// The standing of a game dealt in memory, `new_game`, its logic read
    /// from `book`, Link holding nothing: the Dev map's bench seed, which
    /// has no save, asks it for each card's way in.
    pub fn dealt(
        romfs: &Romfs,
        book: &Arc<crate::rules::Book>,
        new_game: &crate::settings::NewGame,
        spots: &[Spot],
        gd: &GameData,
    ) -> Result<Self> {
        let checks = crate::holders::roster::dealt(romfs, new_game)?;
        let ctx = crate::rules::Ctx::unrolled(new_game);
        let data = &mut crate::logic::Data::read(romfs, &checks)?;
        let held = crate::layouts::held(spots);
        let laid = crate::layouts::book(data, book, &ctx, &checks, new_game, &held)?;
        let book = laid.as_ref().unwrap_or(book);
        let world = World::from_data(data, book, &ctx, &checks)?;
        let words = Words::new(romfs, book.clone(), ctx)?;
        let mut standing = Self::new(world, words, new_game.plant_beans, gd)?;
        standing.update(&[], spots, &BTreeSet::new());
        Ok(standing)
    }

    /// With `plant`, a soil is planted once Link has held a bean
    /// ([`crate::beans::plant`]).
    fn new(world: World, mut words: Words, plant: bool, gd: &GameData) -> Result<Self> {
        let key = held_key(gd)?;
        words.place_events(event_areas(&world, &words));
        // An event's own save value says it's done ([`Event`]), never an
        // item's.
        let keys: Vec<(ItemName, u32)> = (world.items().into_iter())
            .filter(|a| Deed::from_id(a).is_none())
            .map(ItemName::of)
            .map(|a| (a, key(kept_as(gd, &a))))
            .collect();
        let got = (keys.iter())
            .map(|(a, k)| (a, k, kept_as(gd, a)))
            .filter(|(_, k, kept)| **k == got_key(kept) || has_got_flag(gd, kept))
            .map(|(a, _, kept)| (a.to_string(), got_key(kept)))
            .collect();
        let mut events = Event::all()?;
        events.extend(Event::soils(&world, words.book(), gd, plant)?);
        let mut all = Have::default();
        for actor in world.items() {
            all.items.insert(actor.to_owned(), 9);
        }
        let ever = world.seen(&world.play(&all, &HashMap::new()).have);
        let areas = world.places.iter().map(|(p, _)| words.area(p)).collect();
        Ok(Self {
            seen: world.seen(&Have::default()),
            open_seen: world.seen(&Have::default()),
            open: Have::default(),
            events,
            areas,
            fewest: Fewest::new(&world),
            world,
            words,
            keys,
            got,
            values: HashMap::new(),
            have: Have::default(),
            reached: HashSet::new(),
            first: HashMap::new(),
            needs: HashMap::new(),
            left: HashSet::new(),
            beside: Vec::new(),
            ever,
            statuses: HashMap::new(),
        })
    }

    /// Says where `spots` stand too, which the seed leaves unshuffled
    /// ([`crate::unshuffled`]).
    pub fn beside(&mut self, spots: &[Spot]) {
        self.beside = spots.iter().map(|s| s.hash).collect();
    }

    /// Reads what Link holds from a save, `value` giving a save value by
    /// hash (`savefile::in_save`).
    pub fn load(&mut self, value: impl Fn(u32) -> Option<u32>) {
        self.values = (self.watched())
            .filter_map(|k| Some((k, value(k)?)))
            .collect();
    }

    /// Every save value it reads: each item's, whether it was ever got,
    /// and each event's.
    fn watched(&self) -> impl Iterator<Item = u32> + '_ {
        let keys = self.keys.iter().map(|(_, k)| *k);
        let items = keys.chain(self.got.iter().map(|(_, k)| *k));
        items.chain(self.events.iter().map(|e| e.key))
    }

    /// The save's last value at `hash`, of those [`Standing::load`] read.
    pub fn value(&self, hash: u32) -> Option<u32> {
        self.values.get(&hash).copied()
    }

    /// Takes one change the watcher saw. True when it's something Link
    /// holds or an event's save value that changed.
    pub fn change(&mut self, c: &Change) -> bool {
        if !self.watched().any(|k| k == c.hash) {
            return false;
        }
        let Some(value) = raw(c) else {
            return false;
        };
        self.values.insert(c.hash, value) != Some(value)
    }

    /// The items of the events the save says Link hasn't done yet.
    fn undone(&self) -> HashSet<String> {
        (self.events.iter())
            .filter(|e| !e.by(self.values.get(&e.key).copied()))
            .map(|e| e.item.clone())
            .collect()
    }

    /// The items Link has never had: none in `have`, and the save doesn't
    /// mark them as got. One he had and spent isn't here. Nor is one the
    /// save only counts (a small key), which nothing says he ever had.
    fn unheld(&self, have: &Have) -> HashSet<String> {
        (self.got.iter())
            .filter(|(a, k)| !have.items.contains_key(a) && self.value(*k).unwrap_or(0) == 0)
            .map(|(a, _)| a.clone())
            .collect()
    }

    /// Asks logic again for what Link holds now: the start's items, what
    /// the `checked` spots held, and the save. Returns each spot whose
    /// status changed since the last time, those [beside](Self::beside)
    /// the seed's too.
    pub fn update(
        &mut self,
        start: &[Held],
        spots: &[Spot],
        checked: &BTreeSet<u64>,
    ) -> Vec<(u64, CheckStatus)> {
        // Play's own have adds every flag reached on the way, and each
        // event the save says is done. An event not done yet is held back
        // even where Link could go and do it: it's still to do.
        let undone = self.undone();
        let mut have = self.have(start, spots, checked);
        // An item no check shuffles waits where the game gives it, as an
        // event does: Link holds it once the save says so, not once he
        // can walk up to it.
        let unheld = self.unheld(&have);
        // A Gold Skulltula's token waits however many Link holds: the save
        // counts them, and one within reach may be one already killed.
        let waits = |item: &str| unheld.contains(item) || item == item::TOKEN_GOLD.get();
        let held_back =
            |s: &Source| undone.contains(&s.item) || (s.gives == Gives::Item && waits(&s.item));
        let keep = |s: &Source| !held_back(s);
        for e in self.events.iter().filter(|e| !undone.contains(&e.item)) {
            e.give(&mut have);
        }
        let from = [self.world.start];
        let play = (self.world).play_in(&from, &|_| true, &keep, &have, &HashMap::new());
        let firsts = self.world.firsts_in(&have, &play.reached, &keep);
        self.first = (firsts.into_iter())
            .map(|(h, era)| (h, Age::of(era)))
            .collect();
        (self.have, self.reached) = (play.have, play.reached);
        self.seen = self.world.seen(&self.have);
        self.open = self.world.play(&self.have, &HashMap::new()).have;
        self.open_seen = self.world.seen(&self.open);
        self.left = (spots.iter().filter(|s| s.impossible))
            .map(|s| s.hash)
            .collect();
        // What there is still to find: the items at the checks left.
        let mut pool: HashMap<&str, u32> = HashMap::new();
        let open = |s: &&Spot| !s.impossible && !checked.contains(&s.hash);
        for spot in spots.iter().filter(open) {
            *pool.entry(&spot.item).or_default() += 1;
        }
        self.needs = (self.fewest).count_in(&self.world, &self.have, &pool, &held_back);
        let mut changed = vec![];
        let hashes = spots.iter().map(|s| s.hash);
        for hash in hashes.chain(self.beside.iter().copied()) {
            let status = self.status(hash, checked.contains(&hash));
            if self.statuses.get(&hash) != Some(&status) {
                self.statuses.insert(hash, status.clone());
                changed.push((hash, status));
            }
        }
        changed
    }

    /// For each item the rules name, the larger of the save's count and
    /// the start's plus what the checked spots held. The save keeps the
    /// keys Link still holds, not the ones he found; it alone has what came
    /// from elsewhere (Archipelago, a give).
    fn have(&self, start: &[Held], spots: &[Spot], checked: &BTreeSet<u64>) -> Have {
        let mut found: HashMap<&str, u32> = HashMap::new();
        for held in start {
            *found.entry(&held.item).or_default() += held.count;
        }
        for spot in spots.iter().filter(|s| checked.contains(&s.hash)) {
            *found.entry(&spot.item).or_default() += 1;
        }
        let mut have = Have::default();
        for (actor, key) in &self.keys {
            let saved = self.values.get(key).copied().unwrap_or(0);
            let n = saved.max(found.get(actor.get()).copied().unwrap_or(0));
            if n > 0 {
                have.items.insert(actor.to_string(), n);
            }
        }
        have
    }

    /// Where the check `hash` stands as of the last [`Standing::update`].
    /// A check behind an event the save says isn't done yet needs it.
    pub fn status(&self, hash: u64, checked: bool) -> CheckStatus {
        if checked {
            CheckStatus::Done
        } else if self.left.contains(&hash) {
            CheckStatus::Unknown
        } else if self.reached.contains(&hash) {
            CheckStatus::InLogic
        } else {
            match self.needs.get(&hash) {
                Some(items) if !items.is_empty() => CheckStatus::Needs {
                    items: items.clone(),
                },
                _ => CheckStatus::Unknown,
            }
        }
    }

    /// The one age that can get the check `hash`, none when both can.
    pub fn age(&self, hash: u64) -> Option<Age> {
        self.world
            .only_child(hash)
            .map(|child| if child { Age::Child } else { Age::Adult })
    }

    /// The age Link must do something as before he can get the check
    /// `hash` at its one age, as of the last [`Standing::update`].
    pub fn first(&self, hash: u64) -> Option<Age> {
        self.first.get(&hash).copied()
    }

    /// The game maps Link can't get into with what he holds, as of the last
    /// [`Standing::update`], for the child, then the adult: each map logic
    /// has a place of that age in and reaches none of. A map logic has no
    /// place in isn't listed, since logic can't say.
    pub fn unreached(&self) -> [Vec<String>; 2] {
        let mut known: [BTreeSet<&str>; 2] = Default::default();
        let mut reached: [BTreeSet<&str>; 2] = Default::default();
        for (p, (node, era)) in self.world.places.iter().enumerate() {
            let map = regions::map_of(node);
            let age = *era as usize;
            known[age].insert(map);
            if self.seen[p] {
                reached[age].insert(map);
            }
        }
        [0, 1].map(|age| {
            (known[age].difference(&reached[age]))
                .map(|m| (*m).to_owned())
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::logic::{Graph, Location};
    use crate::rules::{Book, Ctx, Need};
    use crate::vocab::{self, Beat};
    use oot_api::{GetStoneOfFire, Step};
    use ounce_formats::murmur3;
    use zootr_logic::engine::fixture::{at, edge, item as one, source};

    /// The places of [`hills`], by index.
    pub(super) const HILL: usize = 0;
    pub(super) const OLD_HILL: usize = 1;
    pub(super) const KEEP: usize = 2;

    /// A hill child Link starts on, the same hill once he's grown, and a
    /// keep off the grown one past `gate`, with `locations` and `sources`.
    pub(super) fn hills(gate: Need, locations: Vec<Location>, sources: Vec<Source>) -> Graph {
        let place = |name: &str, era| (name.to_owned(), era);
        Graph {
            places: vec![
                place("FakeHill_Child", Era::Child),
                place("FakeHill_Adult", Era::Adult),
                place("FakeKeep", Era::Adult),
            ],
            edges: vec![
                edge(HILL, OLD_HILL, Need::Always),
                edge(OLD_HILL, KEEP, gate),
            ],
            locations,
            sources,
            ..Graph::default()
        }
    }

    /// The standing of a made-up world, Link holding nothing: `None`
    /// without the dump, whose names and saved values it reads. With
    /// `plant`, as Plant Beans has it.
    pub(super) fn standing_of(world: World, plant: bool) -> Option<Standing> {
        let romfs = dev_dump()?;
        let book = Book::built_in().unwrap().clone();
        let words = Words::new(&romfs, book, Ctx::for_checks()).unwrap();
        let gd = GameData::load(&romfs).unwrap();
        Some(Standing::new(world, words, plant, &gd).unwrap())
    }

    /// The standing on [`hills`].
    pub(super) fn standing(
        gate: Need,
        locations: Vec<Location>,
        sources: Vec<Source>,
    ) -> Option<Standing> {
        standing_of(World::of(hills(gate, locations, sources)), false)
    }

    /// The save value that says Link holds `item`.
    pub(super) fn key(s: &Standing, item: &ItemName) -> u32 {
        let found = s.keys.iter().find(|(a, _)| a == item);
        found.expect("an item the world names").1
    }

    /// The save holds 1 at each of `keys` and nothing else.
    pub(super) fn saved(s: &mut Standing, keys: &[u32]) {
        s.load(|k| keys.contains(&k).then_some(1));
        s.update(&[], &[], &BTreeSet::new());
    }

    /// The items the check `hash` needs as of the last update, when it
    /// reads Needs.
    pub(super) fn needs(s: &Standing, hash: u64) -> Option<Vec<String>> {
        match s.status(hash, false) {
            CheckStatus::Needs { items } => Some(items),
            _ => None,
        }
    }

    pub(super) fn spot(hash: u64, item: &str) -> Spot {
        Spot {
            hash,
            item: item.into(),
            ..Spot::default()
        }
    }

    /// Link starts with `item`.
    fn held(item: &ItemName) -> Held {
        Held {
            item: item.to_string(),
            name: String::new(),
            count: 1,
            from: vec![],
            via: None,
        }
    }

    #[test]
    fn an_area_out_of_reach_is_listed_by_its_map_and_age() {
        let gate = one(item::HOOKSHOT.get());
        let Some(mut s) = standing(gate, vec![], vec![]) else {
            return;
        };
        saved(&mut s, &[]);
        assert_eq!(s.unreached(), [vec![], vec!["FakeKeep".to_owned()]]);
        let hookshot = key(&s, item::HOOKSHOT);
        saved(&mut s, &[hookshot]);
        assert_eq!(s.unreached(), [vec![], Vec::<String>::new()]);
    }

    #[test]
    fn a_check_generation_left_as_impossible_reads_unknown() {
        let Some(mut s) = standing(Need::Always, vec![at(1, HILL, Need::Always)], vec![]) else {
            return;
        };
        let left = Spot {
            impossible: true,
            ..spot(1, "")
        };
        s.update(&[], &[left], &BTreeSet::new());
        assert_eq!(s.status(1, false), CheckStatus::Unknown);
    }

    /// A check past King Dodongo, whom Link can walk up to and beat.
    fn past_king_dodongo() -> Option<Standing> {
        let king = Beat::KingDodongo.id();
        let beaten = source(HILL, &king, Gives::Item, Need::Always);
        standing(
            Need::Always,
            vec![at(1, OLD_HILL, one(&king))],
            vec![beaten],
        )
    }

    /// The Goron's Ruby quest's saved step.
    fn ruby_quest() -> u32 {
        let king = Deed::Beat(Beat::KingDodongo);
        let (_, done) = vocab::done().find(|(deed, _)| *deed == king).unwrap();
        murmur3(vocab::done_key(king, done).unwrap())
    }

    /// The live watcher's change of the Goron's Ruby quest to `step`.
    fn ruby_step(step: Step) -> Change {
        Change {
            hash: ruby_quest(),
            name: String::new(),
            label: None,
            kind: "Enum".into(),
            change: format!("{} -> {}", GetStoneOfFire::BossBattle.name(), step.name()),
        }
    }

    #[test]
    fn a_check_behind_a_boss_needs_the_boss_until_the_quest_completes() {
        let Some(mut s) = past_king_dodongo() else {
            return;
        };
        let king = Some(vec![Beat::KingDodongo.id()]);
        saved(&mut s, &[]);
        assert_eq!(needs(&s, 1), king, "his to beat, but he hasn't yet");
        // Killed, not warped out.
        assert!(s.change(&ruby_step(GetStoneOfFire::EscapeDungeon)));
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(needs(&s, 1), king);
        // The scene after the blue warp completes the quest.
        let over = ruby_step(GetStoneOfFire::Complete);
        assert!(s.change(&over));
        assert!(!s.change(&over), "no change twice");
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(s.status(1, false), CheckStatus::InLogic);
    }

    #[test]
    fn a_save_with_the_quest_complete_opens_the_check_behind_its_boss() {
        let Some(mut s) = past_king_dodongo() else {
            return;
        };
        let mut at_step = |step: Step| {
            s.load(|k| (k == ruby_quest()).then(|| murmur3(step.name())));
            s.update(&[], &[], &BTreeSet::new());
            s.status(1, false)
        };
        assert_eq!(at_step(GetStoneOfFire::Complete), CheckStatus::InLogic);
        assert_ne!(at_step(GetStoneOfFire::DungeonStart), CheckStatus::InLogic);
    }

    /// An item no check holds stays where the game gives it, a song left
    /// out of the shuffle or the Master Sword: within reach, it's still not
    /// Link's until the save has it.
    #[test]
    fn an_item_the_game_gives_counts_once_the_save_holds_it() {
        let storm = item::MELODY_STORM_SONG;
        let taught = source(HILL, storm.get(), Gives::Item, Need::Always);
        let past = at(1, HILL, one(storm.get()));
        let Some(mut s) = standing(Need::Always, vec![past], vec![taught]) else {
            return;
        };
        saved(&mut s, &[]);
        assert_eq!(needs(&s, 1), Some(vec![storm.to_string()]));
        assert!(!s.have.items.contains_key(storm.get()));
        let learned = key(&s, storm);
        saved(&mut s, &[learned]);
        assert_eq!(s.status(1, false), CheckStatus::InLogic);
    }

    /// A Gold Skulltula's token is Link's as the save counts it, however
    /// many he holds: one within reach may be one he has killed already.
    #[test]
    fn a_token_counts_as_the_save_has_it() {
        let token = item::TOKEN_GOLD;
        let dropped = source(HILL, token.get(), Gives::Item, Need::Always);
        let two = Need::Items {
            actors: vec![token.to_string()],
            count: 2,
        };
        let Some(mut s) = standing(Need::Always, vec![at(1, HILL, two)], vec![dropped]) else {
            return;
        };
        let held = key(&s, token);
        saved(&mut s, &[held]);
        assert_eq!(s.have.items.get(token.get()), Some(&1));
        assert_ne!(s.status(1, false), CheckStatus::InLogic);
    }

    /// Darunia hands over the Goron Bracelet under one name and the save
    /// keeps it under another: it's Link's once the save has that one.
    #[test]
    fn the_goron_bracelet_counts_once_the_save_has_it() {
        let bracelet = item::GAUNTLET_GORON.get();
        let given = source(HILL, bracelet, Gives::Item, Need::Always);
        let past = at(1, HILL, one(bracelet));
        let Some(mut s) = standing(Need::Always, vec![past], vec![given]) else {
            return;
        };
        saved(&mut s, &[got_key(bracelet)]);
        assert_ne!(s.status(1, false), CheckStatus::InLogic);
        saved(&mut s, &[got_key(item::ARMOR_CHILD_GAUNTLET_GORON.get())]);
        assert_eq!(s.status(1, false), CheckStatus::InLogic);
    }

    /// The check in the keep: the hookshot to get in, and the bow.
    fn in_the_keep() -> Option<Standing> {
        let check = at(1, KEEP, one(item::RANGE_BOW.get()));
        standing(one(item::HOOKSHOT.get()), vec![check], vec![])
    }

    #[test]
    fn a_check_needs_what_its_way_and_its_own_rule_still_ask() {
        let Some(mut s) = in_the_keep() else {
            return;
        };
        let (hookshot, bow) = (item::HOOKSHOT.to_string(), item::RANGE_BOW.to_string());
        saved(&mut s, &[]);
        let both = needs(&s, 1).map(BTreeSet::from_iter);
        assert_eq!(both, Some(BTreeSet::from([hookshot, bow.clone()])));
        s.update(&[held(item::HOOKSHOT)], &[], &BTreeSet::new());
        assert_eq!(needs(&s, 1), Some(vec![bow]));
        let start = [held(item::HOOKSHOT), held(item::RANGE_BOW)];
        s.update(&start, &[], &BTreeSet::new());
        assert_eq!(s.status(1, false), CheckStatus::InLogic);
    }

    #[test]
    fn a_checks_standing_is_done_once_got_and_unknown_when_logic_has_none() {
        let Some(mut s) = in_the_keep() else {
            return;
        };
        saved(&mut s, &[]);
        assert_eq!(s.status(1, true), CheckStatus::Done);
        assert_eq!(s.age(1), Some(Age::Adult));
        assert_eq!(s.status(2, false), CheckStatus::Unknown, "no such check");
    }

    #[test]
    fn an_update_returns_only_the_statuses_that_changed() {
        let checks = vec![at(1, HILL, Need::Always), at(2, KEEP, Need::Always)];
        let Some(mut s) = standing(one(item::HOOKSHOT.get()), checks, vec![]) else {
            return;
        };
        let spots = [spot(1, ""), spot(2, "")];
        let first = s.update(&[], &spots, &BTreeSet::new());
        assert_eq!(first.len(), 2, "the first says every one");
        assert!(s.update(&[], &spots, &BTreeSet::new()).is_empty());
        let checked = BTreeSet::from([1]);
        assert_eq!(s.update(&[], &spots, &checked), [(1, CheckStatus::Done)]);
    }

    /// What [`Standing::have`] counts of the bow, by the save, the start
    /// and how many got spots held one.
    #[test]
    fn an_item_counts_by_the_larger_of_the_save_and_what_was_found() {
        let Some(mut s) = in_the_keep() else {
            return;
        };
        let bow = key(&s, item::RANGE_BOW);
        let mut count = |save: u32, start: &[Held], got: u64| {
            s.load(|k| (k == bow).then_some(save));
            let spots: Vec<Spot> = (1..=got).map(|h| spot(h, item::RANGE_BOW.get())).collect();
            let have = s.have(start, &spots, &(1..=got).collect());
            have.items.get(item::RANGE_BOW.get()).copied()
        };
        assert_eq!(count(0, &[], 0), None);
        assert_eq!(count(0, &[], 2), Some(2), "found, and spent like a key");
        assert_eq!(count(1, &[], 1), Some(1), "one, not two");
        assert_eq!(count(1, &[], 0), Some(1), "Archipelago's, or given");
        assert_eq!(
            count(0, &[held(item::RANGE_BOW)], 0),
            Some(1),
            "the start's"
        );
    }

    /// Gear, and whatever the game gives by a rule, is read from a value
    /// its save has.
    #[test]
    fn what_the_game_gives_is_read_from_a_value_it_saves() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let key = held_key(&gd).unwrap();
        let gear = (vocab::Item::all_held().map(|(_, actor)| *actor))
            .filter(|a| crate::starting::cell_actor(a).is_some());
        let given = (Book::built_in().unwrap().sources.iter())
            .filter(|s| Deed::from_id(&s.item).is_none())
            .map(|s| ItemName::of(&s.item));
        let lost: Vec<ItemName> = (gear.chain(given))
            .filter(|a| !crate::known::is_ours(a))
            .filter(|a| gd.kind(key(kept_as(&gd, a))).is_none())
            .collect();
        assert!(lost.is_empty(), "{lost:?}");
    }
}
