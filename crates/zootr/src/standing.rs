//! Where each of the installed seed's checks stands in logic for what Link
//! holds: the Checks tab's colours, age badges and what a check lacks.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::Result;
use serde::Serialize;

use crate::gamedata::GameData;
use crate::generate::Extras;
use crate::generate::{Held, Spot};
use crate::inventory::held_key;
use crate::ledger::{WayIn, ways_by_node, ways_in};
use crate::logic::World;
use crate::rules::{Have, Need, Term, Words};
use crate::savefile::Change;
use crate::settings::Settings;
use crate::world::Era;
use ounce_formats::Romfs;

/// A check's standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Done,
    InLogic,
    OutOfLogic,
    /// Logic has it, but nothing reaches it at either age.
    Never,
    /// No seed's logic to ask, or logic has no copy of it.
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
        let ways = (ways_by_node(words.book()).into_iter())
            .map(|(node, ways)| (node.to_owned(), ways))
            .collect();
        Ok(Self {
            world,
            words,
            keys,
            ways,
            values: HashMap::new(),
            have: Have::default(),
            reached: HashSet::new(),
            first: HashMap::new(),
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
        let mut changed = vec![];
        for spot in spots {
            let status = self.status(spot.hash, checked.contains(&spot.hash));
            if self.statuses.insert(spot.hash, status) != Some(status) {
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
        } else if !self.world.locations.iter().any(|l| l.hash == hash) {
            CheckStatus::Unknown
        } else if self.world.never(hash) {
            CheckStatus::Never
        } else if self.reached.contains(&hash) {
            CheckStatus::InLogic
        } else {
            CheckStatus::OutOfLogic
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
        let copies: Vec<(Era, bool)> = (self.world.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| (self.world.places[l.place].1, seen[l.place]))
            .collect();
        let era = (copies.iter().find(|(_, s)| *s).or(copies.first())).map(|(e, _)| *e);
        let Some(era) = era else {
            return Details::default();
        };
        let needs = (self.words.needs(hash, &self.have, era)).unwrap_or_default();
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
            return Details {
                needs,
                ways_in: ways_in(&self.world, &ways, hash),
                ..Details::default()
            };
        }
        if unmet.iter().any(|(n, _)| *n == Need::Always) {
            return Details {
                needs,
                ..Details::default()
            };
        }
        let missing = (self.words.missing(hash, &self.have, era))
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
    /// The Sacred Forest Meadow grotto chest past a bomb and a song: child
    /// Link reaches its grotto with nothing.
    const GROTTO: u64 = 1764383515296652106;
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
        assert_eq!(s.status(WATER, false), CheckStatus::OutOfLogic);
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
        assert_eq!(s.status(GROTTO, false), CheckStatus::OutOfLogic);
        let lacks = s.details(GROTTO);
        assert!(lacks.ways_in.is_empty(), "Link stands beside it: {lacks:?}");
        let ocarina = crate::known::item::OCARINA_FAIRY.as_ref();
        assert!(
            (lacks.missing.iter()).any(|t| t.items.iter().any(|a| a == ocarina)),
            "{lacks:?}"
        );
        assert!(
            (lacks.needs.iter()).any(|t| !t.met),
            "its hand rule, unmet: {lacks:?}"
        );
        let saria = s.details(SARIA);
        assert!(!saria.missing.is_empty(), "the Deku Tree beaten");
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
        assert_eq!(text, "Lenses of Truth", "{items:?}");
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
            CheckStatus::OutOfLogic,
            "nobody knows where its door leads"
        );
        assert_eq!(map_chest(&[(deku, deku)]), Some(CheckStatus::InLogic));
    }
}
