//! Where each of the installed seed's checks stands in logic for what Link
//! holds: the Checks tab's colours, age badges and what a check lacks.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::Result;
use serde::Serialize;

use crate::gamedata::GameData;
use crate::generate::Extras;
use crate::generate::{Held, Spot};
use crate::inventory::held_key;
use crate::ledger::{WayIn, place_name, ways_by_node};
use crate::logic::{Edge, Fewest, World};
use crate::rules::{Have, Need, Term, Words};
use crate::savefile::Change;
use crate::settings::Settings;
use crate::world::Era;
use ounce_formats::Romfs;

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

/// What a check lacks: its rule's unmet parts where Link reaches it, or
/// the ways in when he reaches none of its places.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Details {
    /// The check's rule in its rule file's words, each `and` part a term.
    /// Empty when the book has no rule for it.
    pub needs: Vec<Term>,
    /// What the rule lacks where Link reaches it. Empty when nothing's
    /// lacking or he reaches none of its places.
    pub missing: Vec<Term>,
    pub ways_in: Vec<WayIn>,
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
    ways: BTreeMap<String, Vec<WayIn>>,
    /// The save's last value for each of `keys`.
    values: HashMap<u32, u32>,
    /// What Link holds, with every event and flag he reaches by it.
    have: Have,
    reached: HashSet<u64>,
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
    /// knows them (`generate::known_world`), Link holding nothing yet.
    pub fn known(
        romfs: &Romfs,
        seed: u64,
        settings: &Settings,
        extras: &Extras,
        known: &[(&str, &str)],
        gd: &GameData,
    ) -> Result<Self> {
        let (world, words) = crate::generate::known_world(romfs, seed, settings, extras, known)?;
        Self::new(world, words, gd)
    }

    fn new(world: World, words: Words, gd: &GameData) -> Result<Self> {
        let key = held_key(gd)?;
        let keys = (world.items().into_iter())
            .map(|a| (a.to_owned(), key(a)))
            .collect();
        let mut all = Have::default();
        for actor in world.items() {
            all.items.insert(actor.to_owned(), 9);
        }
        let ever = world.seen(&world.play(&all, &HashMap::new()).have);
        let ways = (ways_by_node(words.book()).into_iter())
            .map(|(node, ways)| (node.to_owned(), ways))
            .collect();
        Ok(Self {
            fewest: Fewest::new(&world),
            world,
            words,
            keys,
            ways,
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
        self.values = (self.keys.iter())
            .filter_map(|(_, k)| Some((*k, value(*k)?)))
            .collect();
    }

    /// The save's last value at `hash`, of those [`Standing::load`] read.
    pub fn value(&self, hash: u32) -> Option<u32> {
        self.values.get(&hash).copied()
    }

    /// Takes one change the watcher saw. True when it's something Link
    /// holds that changed.
    pub fn change(&mut self, c: &Change) -> bool {
        if !self.keys.iter().any(|(_, k)| *k == c.hash) {
            return false;
        }
        let Some(value) = c.value() else {
            return false;
        };
        let value = value.max(0) as u32;
        self.values.insert(c.hash, value) != Some(value)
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
        // Play's own have adds every event and flag reached on the way.
        let have = self.have(start, spots, checked);
        let play = self.world.play(&have, &HashMap::new());
        self.first = (self.world.firsts(&have, &play.reached).into_iter())
            .map(|(h, era)| (h, Age::of(era)))
            .collect();
        (self.have, self.reached) = (play.have, play.reached);
        self.left = (spots.iter().filter(|s| s.impossible))
            .map(|s| s.hash)
            .collect();
        // What there is still to find: the items at the checks left.
        let mut pool: HashMap<&str, u32> = HashMap::new();
        let open = |s: &&Spot| !s.impossible && !checked.contains(&s.hash);
        for spot in spots.iter().filter(open) {
            *pool.entry(&spot.item).or_default() += 1;
        }
        self.needs = self.fewest.count(&self.world, &self.have, &pool);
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

    /// What the check `hash` lacks as of the last [`Standing::update`].
    pub fn details(&self, hash: u64) -> Details {
        let seen = self.world.seen(&self.have);
        let copies: Vec<(Era, usize)> = (self.world.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| (self.world.places[l.place].1, l.place))
            .collect();
        // The rule reads at each age Link could ever get it at, the lack at
        // each he reaches it at; failing those, its first copy's.
        let eras = |keep: &dyn Fn(usize) -> bool| {
            let mut eras: Vec<Era> = (copies.iter().filter(|(_, p)| keep(*p)))
                .map(|(e, _)| *e)
                .collect();
            eras.sort();
            eras.dedup();
            if eras.is_empty() {
                eras.extend(copies.first().map(|(e, _)| *e));
            }
            eras
        };
        let (ever, seen_eras) = (eras(&|p| self.ever[p]), eras(&|p| seen[p]));
        if ever.is_empty() {
            return Details::default();
        }
        let needs = (self.words.needs(hash, &self.have, &ever)).unwrap_or_default();
        let unmet: Vec<(Need, Era)> = (self.world.locations.iter())
            .filter(|l| l.hash == hash && seen[l.place])
            .map(|l| {
                let era = self.world.places[l.place].1;
                (l.need.unmet(&self.have, era), era)
            })
            .collect();
        if unmet.is_empty() {
            let ways = (self.ways.iter())
                .map(|(n, w)| (n.as_str(), w.clone()))
                .collect();
            let mut ways_in = self.links_in(hash, &seen);
            if ways_in.is_empty() {
                ways_in = crate::ledger::ways_in(&self.world, &ways, hash);
            }
            return Details {
                needs,
                ways_in,
                ..Details::default()
            };
        }
        if unmet.iter().any(|(n, _)| *n == Need::Always) {
            return Details {
                needs,
                ..Details::default()
            };
        }
        let missing = (self.words.missing(hash, &self.have, &seen_eras))
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| {
                let unmet: Vec<(&Need, Era)> = unmet.iter().map(|(n, e)| (n, *e)).collect();
                let (text, items) = self.words.texts(&unmet);
                vec![Term {
                    text,
                    items,
                    ..Term::default()
                }]
            });
        Details {
            needs,
            missing,
            ways_in: vec![],
        }
    }

    /// The links in the check `hash`'s map that Link must open next on
    /// his way to it: from a place he reaches into one that leads on to the
    /// check, needing what he doesn't hold. A live area's part has no way
    /// in in the rule files, only its map's links.
    fn links_in(&self, hash: u64, seen: &[bool]) -> Vec<WayIn> {
        let places = &self.world.places;
        let map = |p: usize| places[p].0.split('#').next();
        let mut behind: BTreeSet<usize> = (self.world.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| l.place)
            .collect();
        let mut into: HashMap<usize, Vec<&Edge>> = HashMap::new();
        for e in &self.world.edges {
            into.entry(e.to).or_default().push(e);
        }
        let mut todo: Vec<usize> = behind.iter().copied().collect();
        while let Some(p) = todo.pop() {
            for f in (into.get(&p).into_iter().flatten()).filter_map(|e| e.from) {
                if !seen[f] && map(f) == map(p) && behind.insert(f) {
                    todo.push(f);
                }
            }
        }
        let mut out: Vec<WayIn> = Vec::new();
        for &p in &behind {
            for e in into.get(&p).into_iter().flatten() {
                let Some(from) = e.from.filter(|f| seen[*f] && map(*f) == map(p)) else {
                    continue;
                };
                let (to, era) = &places[p];
                if e.need.met(&self.have, *era) {
                    continue;
                }
                let way = WayIn {
                    from: Some(place_name(&places[from].0)),
                    to: place_name(to),
                    needs: self.words.texts(&[(&e.need, *era)]).0,
                };
                if !out.contains(&way) {
                    out.push(way);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::settings::Settings;

    /// Kokiri Forest's Mido's house chest, open to child Link with nothing.
    const MIDO: u64 = 4555665598794293658;
    /// The Water Temple's fourth small key chest, under water: the Iron
    /// Boots, adult only.
    const WATER: u64 = 3693930347660122883;
    /// The Sacred Forest Meadow north grotto chest, in a live area: no rule
    /// once beside it, in a part of the meadow past a cover to blow up.
    const GROTTO: u64 = 1764383515296652106;
    /// The Business Scrub in the Lost Woods' rock grotto: child Link walks
    /// up to the rock but needs something to blow it up.
    const ROCK_SCRUB: u64 = 2214083465643671502;
    /// Saria's gift in the Lost Woods, once the Deku Tree is beaten.
    const SARIA: u64 = 129299066248871900;
    /// Bottom of the Well's back left chest, behind a wall to blow up and
    /// fake walls the Lens of Truth shows. No rule names it: its need is
    /// what its room's obstacles compile to.
    const BOTW_BOMBABLE: u64 = 10905582354954996284;
    /// The Deku Tree's 2F Map Chest: no rule once inside.
    const DEKU_MAP: u64 = 8579518566955184384;

    /// A vanilla seed's standing, its doors as the player knows them.
    fn standing(settings: &Settings, known: &[(&str, &str)]) -> Option<Standing> {
        let romfs = dev_dump()?;
        let settings = crate::settings::favorites::randomizer_and(settings.clone());
        let extras = Default::default();
        let gd = GameData::load(&romfs).unwrap();
        Some(Standing::known(&romfs, 1, &settings, &extras, known, &gd).unwrap())
    }

    /// Link holds nine of every item the rules name but `except`.
    fn holding_all_but(s: &mut Standing, except: &str) {
        let keep: HashSet<u32> = (s.keys.iter())
            .filter(|(a, _)| except.is_empty() || !a.contains(except))
            .map(|(_, k)| *k)
            .collect();
        s.load(|k| keep.contains(&k).then_some(9));
        s.update(&[], &[], &BTreeSet::new());
    }

    /// The items the check `hash` needs as of the last update, when it
    /// reads Needs.
    fn needs(s: &Standing, hash: u64) -> Option<Vec<String>> {
        match s.status(hash, false) {
            CheckStatus::Needs { items } => Some(items),
            _ => None,
        }
    }

    /// The Deku Tree basement's first Gold Skulltula, behind the Slingshot
    /// once inside.
    const DEKU_BASEMENT_GS: u64 = 16101480770659370603;
    /// The Gold Skulltula above Gohma's room: the Slingshot and a bomb bag.
    const DEKU_GOHMA_GS: u64 = 17501688996789643983;
    /// Gerudo Valley's rock past the big bridge in the child's map, listed
    /// impossible (its `[[check]]`).
    const CHILD_ROCK: u64 = 239101719535991464;

    /// Link starts with the Kokiri Sword, as test seeds do.
    fn sword() -> Held {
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
        // the Skulltula past it wants a bomb and the Slingshot.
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
        assert_eq!(items, [bombs, slingshot]);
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

    fn spot(hash: u64, item: &str) -> Spot {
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

    #[test]
    fn a_reached_check_says_what_it_lacks() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        holding_all_but(&mut s, "");
        let held = s.details(GROTTO);
        assert!(
            held.missing.is_empty() && held.ways_in.is_empty(),
            "{held:?}"
        );
        assert!(held.needs.iter().all(|t| t.met), "{held:?}");
        s.load(|_| None);
        s.update(&[], &[], &BTreeSet::new());
        assert!(needs(&s, GROTTO).is_some(), "{:?}", s.status(GROTTO, false));
        let lacks = s.details(GROTTO);
        assert!(
            (lacks.ways_in.iter()).any(|w| w.needs.contains("Explosives")),
            "its part's link in, the cover unblown: {lacks:?}"
        );
        let saria = s.details(SARIA);
        assert!(!saria.missing.is_empty(), "the Deku Tree beaten");
        assert!(
            (saria.needs.iter()).any(|t| !t.met),
            "its rule in a live map, unmet: {saria:?}"
        );
        assert!(
            (saria.missing.iter()).all(|t| !t.text.to_lowercase().contains("never")),
            "a copy no item opens drops out: {saria:?}"
        );
    }

    #[test]
    fn a_rule_in_words_drops_the_age_and_opens_abilities_in_missing() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        holding_all_but(&mut s, "GlassTruth");
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(BOTW_BOMBABLE);
        let texts: Vec<&str> = chest.needs.iter().map(|t| t.text.as_str()).collect();
        assert!(
            !texts.contains(&"Child"),
            "a child map settles the age: {texts:?}"
        );
        assert!((chest.needs.iter()).any(|t| !t.met), "{chest:?}");
        let lens = crate::known::item::GLASS_TRUTH.as_ref();
        assert!(
            (chest.missing.iter()).any(|t| t.items == [lens] && t.more.is_none()),
            "the lens word opens to its item: {chest:?}"
        );
        assert!(
            (chest.missing.iter().chain(&chest.needs)).all(|t| !t.text.contains('_')),
            "in words, not ids: {chest:?}"
        );
        holding_all_but(&mut s, "");
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(BOTW_BOMBABLE);
        assert!((chest.needs.iter()).all(|t| t.met), "{chest:?}");
    }

    #[test]
    fn an_or_reads_without_a_level_a_lower_one_covers() {
        let on = [crate::settings::GRASS, crate::settings::SHUFFLE_LIFT];
        let Some(s) = standing(&Settings::from(on.map(|k| (k.into(), true.into()))), &[]) else {
            return;
        };
        // An adult Kokiri Forest grass tuft: `break-grass`.
        let m = (s.details(4350448546553475237).needs.into_iter()).filter_map(|t| t.more);
        let m = m.collect::<Vec<_>>().join(" ");
        assert!(m.contains("Hookshot") && !m.contains("Longshot"), "{m}");
    }

    #[test]
    fn a_check_without_a_rule_reads_in_ability_words() {
        let keys = Settings::from([(crate::settings::KEYS.into(), "singles".into())]);
        let Some(s) = standing(&keys, &[]) else {
            return;
        };
        let needs: Vec<(&Need, Era)> = (s.world.locations.iter())
            .filter(|l| l.hash == BOTW_BOMBABLE)
            .map(|l| (&l.need, s.world.places[l.place].1))
            .collect();
        let (text, items) = s.words.texts(&needs);
        assert_eq!(text, "Lens", "{items:?}");
        let lens = crate::known::item::GLASS_TRUTH.as_ref();
        assert!(
            items.iter().any(|i| i == lens),
            "its items still link: {items:?}"
        );
        let missing = s.details(BOTW_BOMBABLE).missing;
        assert!(
            (missing.iter()).all(|t| !t.text.contains('_')),
            "in words, not ids: {missing:?}"
        );
    }

    /// Dodongo's Cavern's 2F Upper Lizalfos Chest: its rule the flag
    /// beating both Lizalfos sets.
    const LIZALFOS_CHEST: u64 = 850464708089653824;

    #[test]
    fn a_flag_reads_as_its_own_rule_never_its_hash() {
        let Some(mut s) = standing(&crate::impossible::every_kind(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(LIZALFOS_CHEST);
        let texts: Vec<&str> = (chest.needs.iter().chain(&chest.missing))
            .map(|t| t.text.as_str())
            .collect();
        assert!(texts.iter().all(|t| !t.contains('#')), "{texts:?}");
        assert!(
            (chest.needs.iter()).any(|t| t.text.contains("Explosives") && !t.items.is_empty()),
            "the flag's own rule, its items listed: {chest:?}"
        );
        // A compiled need naming every room flag reads it the same way.
        let flags: Vec<Need> = (s.words.book().rooms.iter())
            .flat_map(|r| &r.file.flag)
            .map(|f| Need::Flag(format!("#{:08x}", f.hash)))
            .collect();
        assert!(!flags.is_empty());
        for flag in &flags {
            let (text, _) = s.words.texts(&[(flag, Era::Child), (flag, Era::Adult)]);
            assert!(
                !text.contains('#') && !text.contains("flag:"),
                "{flag}: {text}"
            );
        }
    }

    #[test]
    fn a_check_both_ages_reach_reads_both_ages_ways() {
        let read = |adult_deku: bool| {
            let on = Settings::from([
                (crate::settings::SKULLTULAS.into(), true.into()),
                (crate::presets::ADULT_DEKU_TREE.into(), adult_deku.into()),
            ]);
            let mut s = standing(&on, &[])?;
            s.update(&[sword()], &[], &BTreeSet::new());
            let needs = s.details(DEKU_BASEMENT_GS).needs;
            Some(needs.into_iter().map(|t| t.text).collect::<Vec<_>>())
        };
        let Some(both) = read(true) else {
            return;
        };
        assert!(
            both.iter()
                .any(|t| t.contains("Slingshot") && t.contains("Bow")),
            "the child's slingshot and the adult's bow: {both:?}"
        );
        let child = read(false).unwrap();
        assert!(
            child.iter().all(|t| !t.contains("Bow")),
            "no adult gets in without the setting: {child:?}"
        );
    }

    /// Every check's text the Checks tab can print with Link holding
    /// nothing: its rule, what it lacks and the ways in. Each one that
    /// reads wrong is named by check, place and why.
    fn needs_text_offenders(adult_deku: bool) -> Option<Vec<String>> {
        let mut on = crate::impossible::every_kind();
        on.insert(crate::presets::ADULT_DEKU_TREE.into(), adult_deku.into());
        let mut s = standing(&on, &[])?;
        s.update(&[], &[], &BTreeSet::new());
        let hashes: BTreeSet<u64> = s.world.locations.iter().map(|l| l.hash).collect();
        assert!(hashes.len() > 1000, "{} checks", hashes.len());
        let items_of = |terms: &[Term]| -> BTreeSet<String> {
            (terms.iter())
                .flat_map(|t| t.items.iter().cloned())
                .collect()
        };
        let mut out = Vec::new();
        for hash in hashes {
            let name = (s.words.book().check(hash)).map_or("(no rule)", |c| c.name.as_str());
            let place = (s.world.locations.iter())
                .find(|l| l.hash == hash)
                .map_or("", |l| s.world.places[l.place].0.as_str());
            let who = format!("{name} [{hash}] in {place}");
            let details = s.details(hash);
            let texts = (details.needs.iter().chain(&details.missing))
                .flat_map(|t| [Some(&t.text), t.more.as_ref()])
                .flatten()
                .chain(details.ways_in.iter().map(|w| &w.needs));
            for text in texts {
                if text.contains("flag:") || has_hash(text) {
                    out.push(format!("{who}: raw flag in \"{text}\""));
                }
            }
            // The eras Link could ever get the check at: its text reads
            // each one's rule, not just the first copy's.
            let mut eras: Vec<Era> = (s.world.locations.iter())
                .filter(|l| l.hash == hash && s.ever[l.place])
                .map(|l| s.world.places[l.place].1)
                .collect();
            eras.sort();
            eras.dedup();
            let shown = items_of(&details.needs);
            for era in &eras {
                let own = s.words.needs(hash, &s.have, &[*era]).unwrap_or_default();
                let own = items_of(&own);
                let lacks: Vec<&String> = own.difference(&shown).collect();
                if eras.len() > 1 && !lacks.is_empty() {
                    out.push(format!(
                        "{who}: reachable at {eras:?}, its text leaves out {era:?}'s {lacks:?}"
                    ));
                }
            }
        }
        Some(out)
    }

    /// Whether `text` holds a `#` and hex digits the way a raw flag hash
    /// prints.
    fn has_hash(text: &str) -> bool {
        text.split('#')
            .skip(1)
            .any(|rest| rest.chars().take_while(char::is_ascii_hexdigit).count() >= 4)
    }

    #[test]
    fn no_needs_text_has_a_raw_hash_or_leaves_out_an_age() {
        assert!(has_hash("Flag #0123abcd or Bow") && !has_hash("Slingshot or Bow"));
        let mut offenders = Vec::new();
        for adult_deku in [false, true] {
            let Some(found) = needs_text_offenders(adult_deku) else {
                return;
            };
            offenders.extend(
                found
                    .into_iter()
                    .map(|o| format!("adult Deku Tree {adult_deku}: {o}")),
            );
        }
        assert!(
            offenders.is_empty(),
            "{} offending checks:\n{}",
            offenders.len(),
            offenders.join("\n")
        );
    }

    /// The item actors ability `word` comes down to under `settings`.
    fn word_items(s: &Standing, settings: &Settings, word: &str) -> BTreeSet<String> {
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
    const DEKU_STICKS_CHEST: u64 = 12889104996486369065;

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
    fn an_unreached_check_gives_its_ways_in() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let lacks = s.details(WATER);
        assert!(
            lacks.missing.is_empty() && !lacks.ways_in.is_empty(),
            "{lacks:?}"
        );
    }

    #[test]
    fn an_unreached_part_of_a_live_area_gives_the_link_it_lacks() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let lacks = s.details(ROCK_SCRUB);
        let [way] = &lacks.ways_in[..] else {
            panic!("one link, from beside the rock: {lacks:?}");
        };
        assert_eq!(way.needs, "Explosives", "{lacks:?}");
        assert!(
            way.from
                .as_ref()
                .is_some_and(|f| f.starts_with("lost-woods"))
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
