//! Where each of the installed seed's checks stands in logic for what Link
//! holds: the Checks tab's colours, age badges and what a check lacks.

use std::collections::{BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use serde::Serialize;

use crate::entrances::Spawns;
use crate::gamedata::GameData;
use crate::generate::Extras;
use crate::generate::{Held, Spot};
use crate::inventory::held_key;
use crate::logic::{Fewest, Source, World};
use crate::rules::vocab::{self, Done};
use crate::rules::{Have, Words};
use crate::savefile::Change;
use crate::settings::Settings;
use crate::world::Era;
use ounce_formats::Romfs;

mod details;
pub use details::Details;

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
    keys: Vec<(String, u32)>,
    /// Each event and boss defeat, and the save value that says it's done.
    events: Vec<Event>,
    /// The save's last value for each of `keys` and `events`.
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

/// An event or boss defeat as the save shows it ([`vocab::Done`]).
struct Event {
    /// The item its source gives: `Beat_` or `Event_` and its name.
    item: String,
    /// The save value that says it's done.
    key: u32,
    /// The values that say it's done: its quest's step and each one past
    /// it. None for a Bool, done once set.
    done: Option<HashSet<u32>>,
}

impl Event {
    /// Each [`vocab::done`] row, read against the game's data.
    fn all(gd: &GameData) -> Result<Vec<Self>> {
        let event = |(word, done): (&str, Done)| -> Result<Self> {
            let key = vocab::done_key(word, done)?;
            let done = match done {
                Done::Step(_, step) => {
                    let steps = (gd.enum_values(&key)).with_context(|| format!("no {key}"))?;
                    let at = (steps.iter().position(|s| s == step))
                        .with_context(|| format!("{key} has no {step}"))?;
                    Some(steps[at..].iter().map(|s| murmur3(s.as_bytes())).collect())
                }
                Done::Bool | Done::Played => None,
            };
            let key = murmur3(key.as_bytes());
            let item = vocab::id(word)?;
            Ok(Self { item, key, done })
        };
        vocab::done().map(event).collect()
    }

    /// Whether `value`, its save value, says it's done.
    fn by(&self, value: Option<u32>) -> bool {
        match (&self.done, value) {
            (_, None) => false,
            (Some(steps), Some(v)) => steps.contains(&v),
            (None, Some(v)) => v != 0,
        }
    }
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
        let (world, words) =
            crate::generate::known_world(romfs, seed, settings, extras, known, spawns)?;
        Self::new(world, words, gd)
    }

    fn new(world: World, mut words: Words, gd: &GameData) -> Result<Self> {
        let key = held_key(gd)?;
        words.place_events(event_areas(&world, &words));
        // An event's own save value says it's done ([`Event`]), never an
        // item's.
        let keys = (world.items().into_iter())
            .filter(|a| vocab::word_of(a).is_none())
            .map(|a| (a.to_owned(), key(a)))
            .collect();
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
            events: Event::all(gd)?,
            areas,
            fewest: Fewest::new(&world),
            world,
            words,
            keys,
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
    /// hash (`inventory::in_save`).
    pub fn load(&mut self, value: impl Fn(u32) -> Option<u32>) {
        self.values = (self.watched())
            .filter_map(|k| Some((k, value(k)?)))
            .collect();
    }

    /// Every save value it reads: each item's and each event's.
    fn watched(&self) -> impl Iterator<Item = u32> + '_ {
        let items = self.keys.iter().map(|(_, k)| *k);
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
        let keep = |s: &Source| !undone.contains(&s.item);
        let mut have = self.have(start, spots, checked);
        for e in self.events.iter().filter(|e| !undone.contains(&e.item)) {
            have.items.entry(e.item.clone()).or_insert(1);
        }
        let from = [self.world.start()];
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
        let withheld = |s: &Source| undone.contains(&s.item);
        self.needs = (self.fewest).count_in(&self.world, &self.have, &pool, &withheld);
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
            let n = saved.max(found.get(actor.as_str()).copied().unwrap_or(0));
            if n > 0 {
                have.items.insert(actor.clone(), n);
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
}

/// Each event's and boss defeat's item, and the areas its sources stand
/// in. A boss's room stands in no area of its own: it's in the area whose
/// door leads in, so with the bosses shuffled Volvagia fought behind the
/// Forest Temple's door is in the Forest Temple.
fn event_areas(world: &World, words: &Words) -> Vec<(String, Vec<String>)> {
    let area = |p: usize| -> Vec<String> {
        let node = &world.places[p].0;
        if let Some(area) = words.area_of(node) {
            return vec![area];
        }
        let doors = (world.edges.iter()).filter(|e| e.to == p && e.from != Some(p));
        let mut areas: Vec<String> = doors
            .filter_map(|e| words.area_of(&world.places[e.from?].0))
            .collect();
        if areas.is_empty() {
            areas.push(words.area(node));
        }
        areas
    };
    let mut at: Vec<(String, Vec<String>)> = Vec::new();
    for s in world
        .sources
        .iter()
        .filter(|s| vocab::word_of(&s.item).is_some())
    {
        let i = match at.iter().position(|(item, _)| *item == s.item) {
            Some(i) => i,
            None => {
                at.push((s.item.clone(), vec![]));
                at.len() - 1
            }
        };
        for found in s.places.iter().flat_map(|&p| area(p)) {
            if !at[i].1.contains(&found) {
                at[i].1.push(found);
            }
        }
    }
    at
}

/// The value a change set, as the save holds it: a Bool as 0 or 1, a
/// number, or an Enum's word, the hash of the step's name a live change
/// reads as.
fn raw(c: &Change) -> Option<u32> {
    if c.kind == "Enum" {
        let (_, name) = c.change.rsplit_once("-> ")?;
        return Some(murmur3(name.trim().as_bytes()));
    }
    Some(c.value()?.max(0) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::settings::Settings;

    /// Kokiri Forest's Mido's house chest, open to child Link with nothing.
    pub(super) const MIDO: u64 = 4555665598794293658;
    /// The Water Temple's fourth small key chest, under water: the Iron
    /// Boots, adult only.
    pub(super) const WATER: u64 = 3693930347660122883;
    /// The Sacred Forest Meadow north grotto chest, in a live area: no rule
    /// once beside it, in a part of the meadow past a cover to blow up.
    pub(super) const GROTTO: u64 = 1764383515296652106;
    /// The Business Scrub in the Lost Woods' rock grotto: child Link walks
    /// up to the rock but needs something to blow it up.
    pub(super) const ROCK_SCRUB: u64 = 2214083465643671502;
    /// Bottom of the Well's back left chest, behind a wall to blow up and
    /// fake walls the Lens of Truth shows. No rule names it: its need is
    /// what its room's obstacles compile to.
    pub(super) const BOTW_BOMBABLE: u64 = 10905582354954996284;
    /// The Deku Tree's 2F Map Chest: no rule once inside.
    pub(super) const DEKU_MAP: u64 = 8579518566955184384;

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
    pub(super) const DEKU_BASEMENT_GS: u64 = 16101480770659370603;
    /// The Gold Skulltula above Gohma's room: the Slingshot and a bomb bag.
    pub(super) const DEKU_GOHMA_GS: u64 = 17501688996789643983;
    /// Gerudo Valley's rock past the big bridge in the child's map, listed
    /// impossible (its `[[check]]`).
    pub(super) const CHILD_ROCK: u64 = 239101719535991464;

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

    #[test]
    fn a_check_generation_left_as_impossible_reads_unknown() {
        let rocks = Settings::from([(crate::settings::ROCKS.into(), true.into())]);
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
    const BOWLING: u64 = 9935389509796719985;

    /// Settings dealing the NPC gifts, the bowling prizes among them.
    fn gifts() -> Settings {
        Settings::from([(crate::settings::NPC_GIFTS.into(), true.into())])
    }

    /// The Goron's Ruby quest's saved step.
    fn ruby_quest() -> u32 {
        let key = vocab::done_key(
            "beat:king-dodongo",
            vocab::done()
                .find(|(w, _)| *w == "beat:king-dodongo")
                .unwrap()
                .1,
        );
        murmur3(key.unwrap().as_bytes())
    }

    /// The live watcher's change of the Goron's Ruby quest to `step`.
    fn ruby_step(step: &str) -> Change {
        Change {
            hash: ruby_quest(),
            name: String::new(),
            label: None,
            kind: "Enum".into(),
            change: format!("BossBattle -> {step}"),
        }
    }

    #[test]
    fn a_check_behind_a_boss_not_beaten_yet_needs_the_boss_until_the_quest_completes() {
        let Some(mut s) = standing(&gifts(), &[]) else {
            return;
        };
        // Every item: King Dodongo is Link's to beat, but he hasn't yet.
        holding_all_but(&mut s, "");
        let king = vocab::id("beat:king-dodongo").unwrap();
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
        assert!(s.change(&ruby_step("EscapeDungeon")));
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(needs(&s, BOWLING), Some(vec![king]));
        // The scene after the blue warp completes the quest.
        assert!(s.change(&ruby_step("Complete")));
        assert!(!s.change(&ruby_step("Complete")), "no change twice");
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
        let saved = |step: &'static str| {
            let all = all.clone();
            move |k: u32| match k == ruby_quest() {
                true => Some(murmur3(step.as_bytes())),
                false => all.contains(&k).then_some(9),
            }
        };
        s.load(saved("Complete"));
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(s.status(BOWLING, false), CheckStatus::InLogic);
        s.load(saved("DungeonStart"));
        s.update(&[], &[], &BTreeSet::new());
        let king = vocab::id("beat:king-dodongo").unwrap();
        assert_eq!(needs(&s, BOWLING), Some(vec![king]));
    }

    #[test]
    fn a_live_enum_change_reads_as_the_word_the_save_holds() {
        let change = ruby_step("Complete");
        assert_eq!(raw(&change), Some(murmur3(b"Complete")));
        let flag = Change {
            kind: "Bool".into(),
            change: "false -> true".into(),
            ..change
        };
        assert_eq!(raw(&flag), Some(1));
    }

    #[test]
    fn a_check_behind_one_item_needs_that_item() {
        let skulltulas = Settings::from([(crate::settings::SKULLTULAS.into(), true.into())]);
        let Some(mut s) = standing(&skulltulas, &[]) else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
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
            (crate::settings::SKULLTULAS.into(), true.into()),
            (crate::settings::SHUFFLE_STICK_BAG.into(), true.into()),
        ]);
        let Some(mut s) = standing(&skulltulas, &[]) else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
        let mut items = needs(&s, DEKU_GOHMA_GS).expect("Needs");
        items.sort();
        let bombs = crate::known::item::BOMB_BAG_SMALL.get();
        let slingshot = crate::known::item::RANGE_SLING_SHOT.get();
        let sticks = crate::known::item::STICK_BAG_SMALL.get();
        assert_eq!(items, [bombs, slingshot, sticks]);
    }

    /// Times a tracker update on a seed with every check kind dealt, from
    /// a new file: the counts' budget is 50 ms (needs-n-items spec). Run
    /// it in release: `cargo test --release -p zootr --lib -- --ignored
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
        let (ring, key) = (s.keys.iter())
            .find(|(a, _)| a.starts_with(crate::key_tints::ring(0).trim_end_matches('0')))
            .cloned()
            .expect("the rules name small keys");
        // The save holds none: both were spent on doors.
        s.load(|k| (k == key).then_some(0));
        let have = s.have(
            &[],
            &[spot(1, &ring), spot(2, &ring)],
            &BTreeSet::from([1, 2]),
        );
        assert_eq!(have.items.get(&ring), Some(&2));
    }

    #[test]
    fn a_got_spots_item_counts_once_beside_the_saves() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let (actor, key) = s.keys[0].clone();
        // Got by hand, and the save holds it too: one, not two.
        s.load(|k| (k == key).then_some(1));
        let have = s.have(&[], &[spot(1, &actor)], &BTreeSet::from([1]));
        assert_eq!(have.items.get(&actor), Some(&1));
    }

    #[test]
    fn a_save_only_item_and_a_starting_item_count() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let (actor, key) = s.keys.first().unwrap().clone();
        s.load(|k| (k == key).then_some(1));
        let have = s.have(&[], &[], &BTreeSet::new());
        assert_eq!(
            have.items.get(&actor),
            Some(&1),
            "an Archipelago or given item"
        );
        s.load(|_| None);
        let start = [Held {
            item: actor.clone(),
            name: String::new(),
            count: 1,
            from: vec![],
            via: None,
        }];
        let have = s.have(&start, &[], &BTreeSet::new());
        assert_eq!(have.items.get(&actor), Some(&1), "a starting item");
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
    pub(super) fn word_items(s: &Standing, settings: &Settings, word: &str) -> BTreeSet<String> {
        let settings = crate::settings::favorites::randomizer_and(settings.clone());
        let new_game = crate::settings::NewGame::from_settings(&settings, &[]).unwrap();
        let need = (s.words.book())
            .resolve(word, &crate::rules::Ctx::new(&new_game))
            .unwrap();
        let mut items = BTreeSet::new();
        need.items(&mut items);
        items.into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn both_deku_tree_basement_blocks_ask_a_push() {
        let on = Settings::from([
            (crate::settings::SKULLTULAS.into(), true.into()),
            (crate::settings::SHUFFLE_LIFT.into(), true.into()),
        ]);
        let Some(mut s) = standing(&on, &[]) else {
            return;
        };
        let push = word_items(&s, &on, "push");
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
    pub(super) const DEKU_STICKS_CHEST: u64 = 12889104996486369065;

    #[test]
    fn the_deku_tree_basement_asks_a_swim_and_its_sticks_chest_nothing_more() {
        let swim = Settings::from([(crate::settings::SHUFFLE_SWIM.into(), true.into())]);
        let Some(mut s) = standing(&swim, &[]) else {
            return;
        };
        let held = word_items(&s, &swim, "swim");
        s.update(&[sword()], &[], &BTreeSet::new());
        let lacks = needs(&s, DEKU_STICKS_CHEST).expect("Needs");
        assert!(
            lacks.len() == 1 && held.contains(&lacks[0]),
            "a scale, and no bomb or fire for the web: {lacks:?}"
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
        assert_eq!(chest.needs, "always", "the switch candle burns its web");
        let swims = |room: &crate::rules::rooms::RoomFile, to: u32, via: &str| {
            (room.link.iter())
                .filter(|l| l.to == to && l.via.word() == via)
                .all(|l| l.needs.contains("swim"))
        };
        assert!(swims(room(0), 4, "climb"), "the ivy down to the basement");
        assert!(swims(room(4), 9, "drop"), "the drop into B2's pit of water");
        assert!(
            swims(room(6), 7, "walk") && swims(room(6), 7, "jump"),
            "past the pool and the turning spike"
        );
    }

    #[test]
    fn a_hidden_door_closes_its_dungeon_and_a_known_one_opens_it() {
        let shuffled = Settings::from([(crate::settings::DUNGEON_ENTRANCES.into(), "on".into())]);
        let deku = crate::entrances::DUNGEONS[0].id;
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
}
