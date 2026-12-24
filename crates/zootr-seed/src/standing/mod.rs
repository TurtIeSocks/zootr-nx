//! Where each of the installed seed's checks stands in logic for what Link
//! holds: the Checks tab's colours, age badges and what a check lacks.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use anyhow::Result;
use serde::Serialize;

use crate::entrances::Spawns;
use crate::gamedata::GameData;
use crate::gamedata::{got_key, has_got_flag, held_key};
use crate::generate::Extras;
use crate::generate::{Held, Spot};
use crate::inventory::kept_as;
use crate::known::ItemName;
use crate::logic::{Fewest, Gives, Source, World, regions};
use crate::rules::{Have, Words};
use crate::savefile::Change;
use crate::settings::Settings;
use crate::vocab::Deed;
use crate::world::Era;
use ounce_romfs::Romfs;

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
    /// The places Link reaches holding every item the rules name.
    ever: Vec<bool>,
    statuses: HashMap<u64, CheckStatus>,
}

impl Standing {
    /// The standing of seed `seed`'s logic, its dungeon doors as the player
    /// knows them and its starts `spawns` (`generate::known_world`), Link
    /// holding nothing yet.
    pub fn known(
        romfs: &Romfs,
        seed: u64,
        settings: &Settings,
        extras: &Extras,
        known: &[(&str, &str)],
        spawns: &Spawns,
        gd: &GameData,
    ) -> Result<Self> {
        let new_game = crate::generate::known_game(romfs, seed, settings, extras, known, spawns)?;
        let (world, words) = crate::generate::world_of(romfs, &new_game)?;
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
        let world = World::build(romfs, book, &ctx, &checks)?;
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
            ever,
            statuses: HashMap::new(),
        })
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
    /// status changed since the last time.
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
        let held_back = |s: &Source| {
            undone.contains(&s.item) || (s.gives == Gives::Item && unheld.contains(&s.item))
        };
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
        for spot in spots {
            let status = self.status(spot.hash, checked.contains(&spot.hash));
            if self.statuses.get(&spot.hash) != Some(&status) {
                self.statuses.insert(spot.hash, status.clone());
                changed.push((spot.hash, status));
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
    use crate::settings::{DungeonEntrances, Setting, Settings};
    use crate::vocab::{self, Beat};
    use oot_api::{Ability, Check, GetStoneOfFire, Step};
    use ounce_formats::murmur3;

    /// Kokiri Forest's Mido's house chest, open to child Link with nothing.
    pub(super) const MIDO: u64 = Check::KFMidosTopRightChest.hash();
    /// The Water Temple's fourth small key chest, under water: the Iron
    /// Boots, adult only.
    pub(super) const WATER: u64 = Check::WaterTemple1FCentralBowTargetChest.hash();
    /// The Sacred Forest Meadow north grotto chest, in a live area: no rule
    /// once beside it, in a part of the meadow past a cover to blow up.
    pub(super) const GROTTO: u64 = Check::SFMNearFTGrottoChest.hash();
    /// The Business Scrub in the Lost Woods' rock grotto: child Link walks
    /// up to the rock but needs something to blow it up.
    pub(super) const ROCK_SCRUB: u64 = Check::LWDekuScrubGrottoRear.hash();
    /// Bottom of the Well's back left chest, behind a wall to blow up and
    /// fake walls the Lens of Truth shows. No rule names it: its need is
    /// what its room's obstacles compile to.
    pub(super) const BOTW_BOMBABLE: u64 = Check::BotWB1BackLeftBombableChest.hash();
    /// The Deku Tree's 2F Map Chest: no rule once inside.
    pub(super) const DEKU_MAP: u64 = Check::DekuTree2FMapChest.hash();

    /// A vanilla seed's standing, its doors as the player knows them.
    pub(super) fn standing(settings: &Settings, known: &[(&str, &str)]) -> Option<Standing> {
        standing_at(settings, known, &Spawns::default())
    }

    /// [`standing`], each age starting at its start in `spawns`.
    pub(super) fn standing_at(
        settings: &Settings,
        known: &[(&str, &str)],
        spawns: &Spawns,
    ) -> Option<Standing> {
        let romfs = dev_dump()?;
        let settings = crate::settings::favorites::randomizer_and(settings.clone());
        let extras = Default::default();
        let gd = GameData::load(&romfs).unwrap();
        Some(Standing::known(&romfs, 1, &settings, &extras, known, spawns, &gd).unwrap())
    }

    /// Link holds nine of every item the rules name but `except`.
    pub(super) fn holding_all_but(s: &mut Standing, except: &str) {
        let keep: HashSet<u32> = (s.keys.iter())
            .filter(|(a, _)| except.is_empty() || !a.contains(except))
            .map(|(_, k)| *k)
            .collect();
        s.load(|k| keep.contains(&k).then_some(9));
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

    /// The Deku Tree basement's first Gold Skulltula, behind the Slingshot
    /// once inside.
    pub(super) const DEKU_BASEMENT_GS: u64 = Check::DekuTreeB1GSBasementVines.hash();
    /// The Gold Skulltula above Gohma's room: the Slingshot and a bomb bag.
    pub(super) const DEKU_GOHMA_GS: u64 = Check::DekuTreeB1GSBasementBackRoom.hash();
    /// Gerudo Valley's rock past the big bridge in the child's map, listed
    /// impossible (its `[[check]]`).
    pub(super) const CHILD_ROCK: u64 = Check::GVNearBridgeChildRock.hash();

    /// Link starts with the Kokiri Sword, as test seeds do.
    pub(super) fn sword() -> Held {
        Held {
            item: crate::known::item::SWORD_KOKIRI.get().into(),
            name: String::new(),
            count: 1,
            from: vec![],
            via: None,
        }
    }

    /// The Kokiri Sword and the Deku Shield, as test seeds start: with the
    /// forest shut, the Deku Tree wants both.
    fn kit() -> [Held; 2] {
        let shield = crate::known::item::T_BOX_SHIELD_DEKU.get().into();
        [
            sword(),
            Held {
                item: shield,
                ..sword()
            },
        ]
    }

    #[test]
    fn an_area_out_of_reach_is_listed_by_its_map_and_age() {
        let Some(mut s) = standing(&Settings::default(), &[]) else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
        let [child, adult] = s.unreached();
        let forest = crate::known::map::KOKIRI_FOREST_CHILD.get();
        let water = crate::known::map::WATER_TEMPLE.get();
        assert!(
            !child.iter().any(|m| m == forest),
            "child Link stands in the forest"
        );
        assert!(
            adult.iter().any(|m| m == water),
            "no Iron Boots, no Water Temple"
        );
        holding_all_but(&mut s, "");
        let [_, adult] = s.unreached();
        assert!(!adult.iter().any(|m| m == water), "every item opens it");
    }

    #[test]
    fn a_check_generation_left_as_impossible_reads_unknown() {
        let rocks = Settings::from([(Setting::Rocks, true.into())]);
        let Some(mut s) = standing(&rocks, &[]) else {
            return;
        };
        let left = Spot {
            impossible: true,
            ..spot(CHILD_ROCK, "")
        };
        s.update(&[], &[left], &BTreeSet::new());
        assert_eq!(s.status(CHILD_ROCK, false), CheckStatus::Unknown);
    }

    /// Market Bombchu Bowling's first prize, the Bombchus: open once the
    /// Goron's Ruby quest is complete, after King Dodongo's blue warp.
    const BOWLING: u64 = Check::MarketBombchuBowlingBombchus.hash();

    /// Settings dealing the NPC gifts, the bowling prizes among them.
    fn gifts() -> Settings {
        Settings::from([(Setting::NpcGifts, true.into())])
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
    fn a_check_behind_a_boss_not_beaten_yet_needs_the_boss_until_the_quest_completes() {
        let Some(mut s) = standing(&gifts(), &[]) else {
            return;
        };
        // Every item: King Dodongo is Link's to beat, but he hasn't yet.
        holding_all_but(&mut s, "");
        let king = Beat::KingDodongo.id();
        assert_eq!(needs(&s, BOWLING), Some(vec![king.clone()]));
        let details = s.details(BOWLING);
        let rule = details.steps.last().expect("the check's own rule");
        assert!(!rule.met, "{rule:?}");
        assert!(
            rule.words.contains("Beat King Dodongo (Dodongo's Cavern)"),
            "{}",
            rule.words
        );
        // Killed, not warped out: the alley's still shut.
        assert!(s.change(&ruby_step(GetStoneOfFire::EscapeDungeon)));
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(needs(&s, BOWLING), Some(vec![king]));
        // The scene after the blue warp completes the quest.
        let over = ruby_step(GetStoneOfFire::Complete);
        assert!(s.change(&over));
        assert!(!s.change(&over), "no change twice");
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(s.status(BOWLING, false), CheckStatus::InLogic);
        assert!(s.details(BOWLING).steps.iter().all(|step| step.met));
    }

    #[test]
    fn a_save_with_the_quest_complete_opens_the_check_behind_its_boss() {
        let Some(mut s) = standing(&gifts(), &[]) else {
            return;
        };
        let all: HashSet<u32> = s.keys.iter().map(|(_, k)| *k).collect();
        let saved = |step: Step| {
            let all = all.clone();
            move |k: u32| match k == ruby_quest() {
                true => Some(murmur3(step.name())),
                false => all.contains(&k).then_some(9),
            }
        };
        s.load(saved(GetStoneOfFire::Complete));
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(s.status(BOWLING, false), CheckStatus::InLogic);
        s.load(saved(GetStoneOfFire::DungeonStart));
        s.update(&[], &[], &BTreeSet::new());
        let king = Beat::KingDodongo.id();
        assert_eq!(needs(&s, BOWLING), Some(vec![king]));
    }

    /// Gerudo Valley's storms grotto chest: the Song of Storms opens its
    /// grotto.
    const GV_STORMS: u64 = Check::GVStormsGrottoChest.hash();

    #[test]
    fn a_song_not_shuffled_counts_only_once_the_save_holds_it() {
        // Songs left out of the shuffle stay where the game teaches them,
        // and Link can reach the windmill: still, he hasn't learned it.
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let storm = crate::known::item::MELODY_STORM_SONG.get();
        holding_all_but(&mut s, storm);
        assert_eq!(needs(&s, GV_STORMS), Some(vec![storm.to_owned()]));
        let details = s.details(GV_STORMS);
        let rule = details.steps.last().expect("the check's own rule");
        assert!(!rule.met, "{rule:?}");
        // Learned at the windmill: the save holds it.
        holding_all_but(&mut s, "");
        assert_eq!(s.status(GV_STORMS, false), CheckStatus::InLogic);
    }

    #[test]
    fn a_check_behind_one_item_needs_that_item() {
        let skulltulas = Settings::from([(Setting::GoldSkulltulas, true.into())]);
        let Some(mut s) = standing(&skulltulas, &[]) else {
            return;
        };
        s.update(&kit(), &[], &BTreeSet::new());
        let slingshot = crate::known::item::RANGE_SLING_SHOT.get();
        assert_eq!(
            needs(&s, DEKU_BASEMENT_GS),
            Some(vec![slingshot.to_owned()])
        );
    }

    #[test]
    fn a_check_two_items_away_needs_both() {
        // With the stick bag shuffled a lit stick can't open the web, so
        // the Skulltula past it wants a bomb and the Slingshot, and the
        // stick bag besides: the torch room's door on to it waits for its
        // torches, which a stick lit at another one lights.
        let skulltulas = Settings::from([
            (Setting::GoldSkulltulas, true.into()),
            (Setting::ShuffleStickBag, true.into()),
        ]);
        let Some(mut s) = standing(&skulltulas, &[]) else {
            return;
        };
        s.update(&kit(), &[], &BTreeSet::new());
        let mut items = needs(&s, DEKU_GOHMA_GS).expect("Needs");
        items.sort();
        let bombs = crate::known::item::BOMB_BAG_SMALL.get();
        let slingshot = crate::known::item::RANGE_SLING_SHOT.get();
        let sticks = crate::known::item::STICK_BAG_SMALL.get();
        assert_eq!(items, [bombs, slingshot, sticks]);
    }

    /// Times a tracker update on a seed with every check kind dealt, from
    /// a new file: the counts' budget is 50 ms (needs-n-items spec). Run
    /// it in release: `cargo test --release -p zootr-seed --lib -- --ignored
    /// standing::tests::a_full_seed --nocapture`.
    #[test]
    #[ignore = "a timing run, in release"]
    fn a_full_seed_counts_within_its_budget() {
        let Some(mut s) = standing(&crate::impossible::every_kind(), &[]) else {
            return;
        };
        let hashes: BTreeSet<u64> = s.world.locations.iter().map(|l| l.hash).collect();
        let spots: Vec<Spot> = hashes.iter().map(|&h| spot(h, "")).collect();
        let runs = 10;
        let (mut update, mut count) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
        for _ in 0..runs {
            s.statuses.clear();
            let at = std::time::Instant::now();
            s.update(&[sword()], &spots, &BTreeSet::new());
            update += at.elapsed();
            let at = std::time::Instant::now();
            let n = s.fewest.count(&s.world, &s.have, &HashMap::new());
            count += at.elapsed();
            assert!(!n.is_empty());
        }
        let (update, count) = (update / runs, count / runs);
        eprintln!(
            "{} checks, {} places: update {update:?}, the count alone {count:?}",
            spots.len(),
            s.world.places.len()
        );
        assert!(count.as_millis() < 50, "{count:?}");
    }

    pub(super) fn spot(hash: u64, item: &str) -> Spot {
        Spot {
            hash,
            item: item.into(),
            ..Spot::default()
        }
    }

    #[test]
    fn a_found_key_still_counts_once_spent() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let rings = crate::keys::DUNGEONS.map(crate::keys::ring);
        let (ring, key) = (s.keys.iter())
            .find(|(a, _)| rings.contains(a))
            .cloned()
            .expect("the rules name small keys");
        // The save holds none: both were spent on doors.
        s.load(|k| (k == key).then_some(0));
        let have = s.have(
            &[],
            &[spot(1, &ring), spot(2, &ring)],
            &BTreeSet::from([1, 2]),
        );
        assert_eq!(have.items.get(ring.get()), Some(&2));
    }

    #[test]
    fn a_got_spots_item_counts_once_beside_the_saves() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let (actor, key) = s.keys[0];
        // Got by hand, and the save holds it too: one, not two.
        s.load(|k| (k == key).then_some(1));
        let have = s.have(&[], &[spot(1, &actor)], &BTreeSet::from([1]));
        assert_eq!(have.items.get(actor.get()), Some(&1));
    }

    #[test]
    fn a_save_only_item_and_a_starting_item_count() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let (actor, key) = *s.keys.first().unwrap();
        s.load(|k| (k == key).then_some(1));
        let have = s.have(&[], &[], &BTreeSet::new());
        assert_eq!(
            have.items.get(actor.get()),
            Some(&1),
            "an Archipelago or given item"
        );
        s.load(|_| None);
        let start = [Held {
            item: actor.to_string(),
            name: String::new(),
            count: 1,
            from: vec![],
            via: None,
        }];
        let have = s.have(&start, &[], &BTreeSet::new());
        assert_eq!(have.items.get(actor.get()), Some(&1), "a starting item");
    }

    #[test]
    fn what_link_holds_decides_a_checks_standing() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let spots = [spot(MIDO, ""), spot(WATER, "")];
        s.update(&[], &spots, &BTreeSet::new());
        assert_eq!(s.status(MIDO, false), CheckStatus::InLogic);
        assert_eq!(s.status(MIDO, true), CheckStatus::Done);
        assert!(
            needs(&s, WATER).is_some_and(|n| n.len() > 1),
            "the boots and the way there"
        );
        assert_eq!(s.age(WATER), Some(Age::Adult));
        assert_eq!(s.status(1, false), CheckStatus::Unknown, "no such check");
    }

    #[test]
    fn an_update_returns_only_the_statuses_that_changed() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let spots = [spot(MIDO, ""), spot(WATER, "")];
        let first = s.update(&[], &spots, &BTreeSet::new());
        assert_eq!(first.len(), 2, "the first says every one");
        assert!(s.update(&[], &spots, &BTreeSet::new()).is_empty());
        let checked = BTreeSet::from([MIDO]);
        assert_eq!(s.update(&[], &spots, &checked), [(MIDO, CheckStatus::Done)]);
    }

    /// The item actors ability `word` comes down to under `settings`.
    pub(super) fn word_items(
        s: &Standing,
        settings: &Settings,
        word: impl AsRef<str>,
    ) -> BTreeSet<String> {
        let settings = crate::settings::favorites::randomizer_and(settings.clone());
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let need = (s.words.book())
            .resolve(word, &crate::rules::Ctx::unrolled(&new_game))
            .unwrap();
        let mut items = BTreeSet::new();
        need.items(&mut items);
        items.into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn both_deku_tree_basement_blocks_ask_a_push() {
        let on = Settings::from([
            (Setting::GoldSkulltulas, true.into()),
            (Setting::ShuffleLift, true.into()),
        ]);
        let Some(mut s) = standing(&on, &[]) else {
            return;
        };
        let push = word_items(&s, &on, Ability::Push);
        assert!(!push.is_empty());
        s.update(&[sword()], &[], &BTreeSet::new());
        let lacks = needs(&s, DEKU_GOHMA_GS).expect("Needs");
        assert!(
            lacks.iter().any(|a| push.contains(a)),
            "above Gohma, past the torch room's block: {lacks:?}"
        );
        let deku = crate::known::map::INSIDE_THE_DEKU_TREE.get();
        let ledge = (s.words.book().rooms.iter())
            .find(|r| r.node == deku && r.file.room == 4)
            .unwrap();
        assert!(
            (ledge.file.link.iter())
                .filter(|l| l.to == 9)
                .all(|l| l.needs.contains("sticks and push")),
            "a stick climbs back to the floor web up the ledge's block"
        );
    }

    /// The Deku Tree basement's chest, behind the web its switch candle
    /// burns.
    pub(super) const DEKU_STICKS_CHEST: u64 = Check::DekuTreeB1BasementChest.hash();

    #[test]
    fn the_deku_tree_basement_asks_a_swim_and_a_way_through_the_lobby_web() {
        let swim = Settings::from([(Setting::ShuffleSwim, true.into())]);
        let Some(mut s) = standing(&swim, &[]) else {
            return;
        };
        let held = word_items(&s, &swim, Ability::Swim);
        let third = word_items(&s, &swim, "deku-tree-3f");
        s.update(&kit(), &[], &BTreeSet::new());
        let lacks = needs(&s, DEKU_STICKS_CHEST).expect("Needs");
        assert!(
            lacks.len() == 2
                && lacks.iter().any(|a| held.contains(a))
                && lacks.iter().any(|a| third.contains(a)),
            "a scale, and a way to 3F for the fall through the lobby's web: {lacks:?}"
        );
        holding_all_but(&mut s, "");
        assert_eq!(s.status(DEKU_STICKS_CHEST, false), CheckStatus::InLogic);
        let room = |n: u32| {
            (s.words.book().rooms.iter())
                .find(|r| {
                    r.node == crate::known::map::INSIDE_THE_DEKU_TREE.get() && r.file.room == n
                })
                .map(|r| &r.file)
                .unwrap()
        };
        let chest = (room(4).check.iter())
            .find(|c| c.hash == DEKU_STICKS_CHEST)
            .unwrap();
        assert!(
            matches!(chest.needs.as_str(), "" | "always"),
            "the switch candle burns its web, so the chest asks only its kind's need: {}",
            chest.needs
        );
        let swims = |room: &crate::rules::rooms::RoomFile, to: u32, via: &str| {
            (room.link.iter())
                .filter(|l| l.to == to && l.via.word() == via)
                .all(|l| l.needs.contains(Ability::Swim.word()))
        };
        assert!(
            swims(room(0), 4, "drop"),
            "the fall through the lobby's web"
        );
        assert!(
            (room(0).link.iter())
                .filter(|l| l.to == 4 && l.via.word() == "climb")
                .all(|l| l.needs == "never"),
            "the ivy runs under the web: never down past it"
        );
        assert!(swims(room(4), 9, "drop"), "the drop into B2's pit of water");
        assert!(
            swims(room(6), 7, "walk") && swims(room(6), 7, "jump"),
            "past the pool and the turning spike"
        );
    }

    #[test]
    fn a_hidden_door_closes_its_dungeon_and_a_known_one_opens_it() {
        let shuffled = Settings::from([(
            Setting::ShuffleDungeonEntrances,
            DungeonEntrances::On.into(),
        )]);
        let deku = crate::dungeon::Dungeon::DekuTree.word();
        let map_chest = |known: &[(&str, &str)]| {
            let mut s = standing(&shuffled, known)?;
            holding_all_but(&mut s, "");
            Some(s.status(DEKU_MAP, false))
        };
        let Some(hidden) = map_chest(&[]) else {
            return;
        };
        assert_eq!(
            hidden,
            CheckStatus::Unknown,
            "nobody knows where its door leads, so no items get there"
        );
        assert_eq!(map_chest(&[(deku, deku)]), Some(CheckStatus::InLogic));
    }

    /// The Master Sword waits in the Temple of Time, which child Link can
    /// walk into: it's his once the save says he drew it.
    #[test]
    fn the_master_sword_counts_once_link_has_drawn_it() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let sword = crate::known::item::WEAPON_SWORD_MASTER.get();
        s.update(&[], &[], &BTreeSet::new());
        assert!(s.needs.values().flatten().any(|i| i == sword));
        holding_all_but(&mut s, sword);
        assert!(!s.have.items.contains_key(sword), "within reach, not drawn");
        holding_all_but(&mut s, "");
        assert!(s.have.items.contains_key(sword));
    }

    /// Darunia hands over the Goron Bracelet under one name and the save
    /// keeps it under another: it's Link's once the save has that one.
    #[test]
    fn the_goron_bracelet_counts_once_the_save_has_it() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let bracelet = crate::known::item::GAUNTLET_GORON;
        let worn = got_key(crate::known::item::ARMOR_CHILD_GAUNTLET_GORON.get());
        // No gauntlets either: those lift what it does.
        let strength = crate::progressive::levels(bracelet);
        let kept: HashSet<u32> = (s.keys.iter())
            .filter(|(a, _)| !strength.contains(a))
            .map(|(_, k)| *k)
            .collect();
        let mut held = |saved: &[u32]| {
            s.load(|k| (kept.contains(&k) || saved.contains(&k)).then_some(9));
            s.update(&[], &[], &BTreeSet::new());
            (s.have.items.contains_key(bracelet.get()), s.reached.len())
        };
        let (without, before) = held(&[]);
        assert!(!without, "within reach, not given");
        let (with, after) = held(&[worn]);
        assert!(with && after > before, "{before} checks, then {after}");
    }

    /// Gear, and whatever the game gives with no check shuffling it, is
    /// read from a value its save has.
    #[test]
    fn what_the_game_gives_is_read_from_a_value_it_saves() {
        let Some(s) = standing(&crate::impossible::every_kind(), &[]) else {
            return;
        };
        let gd = GameData::load(&dev_dump().unwrap()).unwrap();
        let given = |a: &ItemName| s.world.sources.iter().any(|x| x.item == a.get());
        let gear = |a: &ItemName| crate::starting::cell_actor(a).is_some();
        let lost: Vec<&str> = (s.keys.iter())
            .filter(|(a, _)| !crate::known::is_ours(a) && (given(a) || gear(a)))
            .filter(|(_, k)| gd.kind(*k).is_none())
            .map(|(a, _)| a.get())
            .collect();
        assert!(lost.is_empty(), "{lost:?}");
    }
}
