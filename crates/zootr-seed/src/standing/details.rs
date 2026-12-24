//! What a check takes, for the check panel: its area's door, the words on
//! its best way from there inside its area and in its own rule, and the
//! items that meet each at each age.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{Age, Standing};
use crate::logic::Source;
use crate::rules::{Expr, Need};
use crate::world::Era;

/// What a check takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Details {
    /// Its area's door unless Link spawns in its area, the steps of its
    /// best way inside its area that need something, then its own rule.
    /// Empty when it takes nothing.
    pub steps: Vec<NeedStep>,
    /// Each age that could ever get it, with what meets each step there.
    pub ages: Vec<AgeItems>,
}

/// One step on a check's way, or its own rule.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct NeedStep {
    /// The places it leads from and to, by name. Both `None` for the
    /// check's own rule, `to` alone for its area's door.
    pub from: Option<String>,
    pub to: Option<String>,
    /// Its rule in its rule file's words, then what else logic asks there.
    pub words: String,
    /// Whether Link meets it.
    pub met: bool,
    /// The item actors its rule comes down to, for the spoilers' Where.
    pub items: Vec<String>,
    /// The check's area's door: `Enter <area>`, `to` the area. Met when
    /// logic reaches any place of the area, by any way.
    pub reach: bool,
    /// The flag this step is on the way to setting, by name: the steps to
    /// where it's set, then what setting it takes (`to` alone). `None` for
    /// the check's own way and rule.
    pub flag: Option<String>,
}

/// What meets each of a check's steps at one age.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct AgeItems {
    pub age: Age,
    /// By step, in order: the items that meet it, by name. `None` where
    /// nothing can at this age.
    pub items: Vec<Option<String>>,
}

impl Standing {
    /// What the check `hash` takes as of the last [`Standing::update`].
    pub fn details(&self, hash: u64) -> Details {
        let (world, words) = (&self.world, &self.words);
        // A copy at a water level its rule never holds at only where
        // there's no other.
        let at = |era: Era, held: bool| {
            (world.locations.iter()).find(|l| {
                l.hash == hash
                    && self.ever[l.place]
                    && world.places[l.place].1 == era
                    && (!held || l.need.ever(era))
            })
        };
        let [child, adult] = Era::BOTH.map(|e| at(e, true).or_else(|| at(e, false)));
        let ever = |era: Era| match era {
            Era::Child => child,
            Era::Adult => adult,
        };
        let eras: Vec<Era> = Era::BOTH
            .into_iter()
            .filter(|e| ever(*e).is_some())
            .collect();
        if eras.is_empty() {
            return Details::default();
        }
        let areas = &self.areas;
        let homes: Vec<&str> = (eras.iter())
            .filter_map(|&era| ever(era))
            .map(|l| areas[l.place].as_str())
            .collect();
        let inside = |p: usize| homes.contains(&areas[p].as_str());
        let (open, seen, ever_seen) = (&self.open, &self.open_seen, &self.ever);
        let path = world.way_in(open, hash, &inside, seen, ever_seen);
        let first = path
            .as_ref()
            .map_or_else(|| ever(eras[0]), |(l, _)| Some(&world.locations[*l]));
        // Each age's copy: the one the way leads to, at its age.
        let copy = |era: Era| {
            let led = first.filter(|l| world.places[l.place].1 == era);
            led.or_else(|| ever(era))
        };
        let mut steps: Vec<(NeedStep, Option<&Need>)> = Vec::new();
        // Its area's door, by the age of the copy its way leads to, unless
        // that age spawns there.
        if let Some(l) = first {
            let (area, era) = (&areas[l.place], world.places[l.place].1);
            let spawn = (world.starts.returns.iter())
                .find(|(e, _)| *e == era)
                .map(|&(_, i)| world.edges[i].to);
            if spawn.is_none_or(|s| areas[s] != *area) {
                let met = (0..world.places.len())
                    .any(|p| self.seen[p] && world.places[p].1 == era && areas[p] == *area);
                let step = NeedStep {
                    to: Some(area.clone()),
                    words: format!("Enter {area}"),
                    met,
                    reach: true,
                    ..NeedStep::default()
                };
                steps.push((step, None));
            }
        }
        // A step of a way: an edge that needs something.
        let edge_step = |e: usize, flag: Option<&String>| {
            let edge = &world.edges[e];
            let era = world.places[edge.to].1;
            let own = (edge.words.as_ref()).map(|w| words.at_water(w, &world.places[edge.to].0));
            let said = words.said(&[(own.as_ref(), &edge.need, era)])?;
            let step = NeedStep {
                from: edge.from.map(|f| words.place(&world.places[f].0)),
                to: Some(words.place(&world.places[edge.to].0)),
                words: said,
                met: edge.need.met(&self.have, era),
                items: words.actors(&edge.need, era),
                reach: false,
                flag: flag.cloned(),
            };
            Some((step, Some(&edge.need)))
        };
        for &e in path.as_ref().map_or(&[][..], |(_, edges)| edges) {
            steps.extend(edge_step(e, None));
        }
        // Each flag the check waits on that Link hasn't set: the way to
        // where it's set, then what setting it takes.
        let mut flags = BTreeSet::new();
        if let Some(l) = first {
            l.need.flags(&mut flags);
        }
        let level = first.and_then(|l| level_of(&world.places[l.place].0));
        for flag in flags.into_iter().filter(|f| !self.have.flag(f)) {
            let Some(at) = source_of(&world.places, &world.sources, flag, level) else {
                continue;
            };
            let source = &world.sources[at];
            let name = Some(&source.name);
            let homes: Vec<&str> = (source.places.iter()).map(|&p| areas[p].as_str()).collect();
            let home = |p: usize| homes.contains(&areas[p].as_str());
            let way = world.way_to_source(open, at, &home, seen, ever_seen);
            let way = way.unwrap_or_default();
            for &e in &way {
                steps.extend(edge_step(e, name));
            }
            let Some(place) =
                (way.last().map(|&e| world.edges[e].to)).or_else(|| source.places.first().copied())
            else {
                continue;
            };
            let era = world.places[place].1;
            let step = NeedStep {
                to: Some(words.place(&world.places[place].0)),
                words: (words.said(&[(None, &source.need, era)]))
                    .unwrap_or_else(|| "nothing".into()),
                met: source.need.met(&self.have, era),
                items: words.actors(&source.need, era),
                flag: name.cloned(),
                ..NeedStep::default()
            };
            steps.push((step, Some(&source.need)));
        }
        // The check's own rule, read across every age that gets it, with
        // what swaps its map in: the area's door is met by the plain one.
        let copies: Vec<(Option<Expr>, Need, Era)> = (eras.iter())
            .filter_map(|&era| Some((copy(era)?, era)))
            .map(|(l, era)| {
                let node = &world.places[l.place].0;
                let own = (l.words.as_ref()).map(|w| words.at_water(w, node));
                let need = match words.swapped_in(node) {
                    Some(swap) => Need::All(vec![l.need.clone(), swap]),
                    None => l.need.clone(),
                };
                (own, need, era)
            })
            .collect();
        let rules: Vec<_> = (copies.iter())
            .map(|(own, need, era)| (own.as_ref(), need, *era))
            .collect();
        if let Some(said) = words.said(&rules) {
            let met = copies
                .iter()
                .any(|(_, need, era)| need.met(&self.have, *era));
            let mut items: Vec<String> = (copies.iter())
                .flat_map(|(_, need, era)| words.actors(need, *era))
                .collect();
            items.sort();
            items.dedup();
            let step = NeedStep {
                words: said,
                met,
                items,
                ..NeedStep::default()
            };
            steps.push((step, None));
        }
        let ages = (eras.iter())
            .map(|&era| AgeItems {
                age: Age::of(era),
                items: (steps.iter())
                    .map(|(step, need)| {
                        if step.reach {
                            return None;
                        }
                        let own = || copies.iter().find(|(.., e)| *e == era);
                        let need = need.or_else(|| own().map(|(_, need, _)| need))?;
                        words.items_at(need, era)
                    })
                    .collect(),
            })
            .collect();
        Details {
            steps: steps.into_iter().map(|(s, _)| s).collect(),
            ages,
        }
    }
}

/// The water level of a part's copy by its place node, `None` for the
/// start level's copy or a place without water levels.
fn level_of(node: &str) -> Option<&str> {
    node.split_once(crate::logic::LEVEL).map(|(_, level)| level)
}

/// The source of `flag` to show: of those whose need can ever hold at a
/// place they stand in, one at the water `level` the check's way leads
/// to, else the first. A rule that names `water:` makes a source per
/// level, and the one at a level it never holds at would read as never.
fn source_of(
    places: &[(String, Era)],
    sources: &[Source],
    flag: &str,
    level: Option<&str>,
) -> Option<usize> {
    let can = |s: &Source| (s.places.iter()).any(|&p| s.need.ever(places[p].1));
    let at = |s: &Source| (s.places.iter()).any(|&p| level_of(&places[p].0) == level);
    let sources = || (sources.iter().enumerate()).filter(|(_, s)| same_flag(&s.item, flag));
    (sources().find(|(_, s)| can(s) && at(s)))
        .or_else(|| sources().find(|(_, s)| can(s)))
        .or_else(|| sources().next())
        .map(|(i, _)| i)
}

/// Whether `a` and `b` name the same flag, by name or as `#hash`.
fn same_flag(a: &str, b: &str) -> bool {
    a == b || crate::rules::flag_hash(a).is_some_and(|h| crate::rules::flag_hash(b) == Some(h))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use oot_api::{Ability, Check};

    use super::super::tests::*;
    use super::*;
    use crate::known::MapName;
    use crate::rules::rooms::BEAN;
    use crate::settings::{DoorOfTime, OpenForest, Setting, Settings};
    use crate::standing::CheckStatus;

    /// The Deku Tree's Slingshot Chest, behind the first scrub's door.
    const SLINGSHOT_CHEST: u64 = Check::DekuTree2FSlingshotChest.hash();

    /// Dodongo's Cavern's 2F Upper Lizalfos Chest: its rule the flag
    /// beating both Lizalfos sets.
    const LIZALFOS_CHEST: u64 = Check::DodongosCavern2FUpperLizalfosChest.hash();

    /// Dodongo's Cavern's 1F Map Chest, in its lobby: no rule of its own.
    const DC_MAP: u64 = Check::DodongosCavern1FMapChest.hash();
    /// The chest by the west wall of Dodongo's Cavern's lobby.
    const DC_LOBBY_SIDE: u64 = Check::DodongosCavern1FLobbySideChest.hash();

    /// A flag set at each water level, its rule met only at the low one:
    /// the low copy's source is shown, wherever it stands in the list, and
    /// of those that can hold, one at the level the way leads to.
    #[test]
    fn a_flags_source_is_one_its_need_can_hold_at() {
        use crate::logic::Gives;
        let place = |name: &str| (name.to_owned(), Era::Adult);
        let source = |place: usize, need: Need| Source {
            name: "FakeFlag".into(),
            places: vec![place],
            item: "#0d00d00d".into(),
            gives: Gives::Flag,
            need,
            words: None,
        };
        let places = [
            place("FakeKeep"),
            place("FakeKeep#01~middle"),
            place("FakeKeep#01~low"),
            place("FakeKeep#02~low"),
            place("FakeKeep#03~middle"),
        ];
        let sources = [
            source(0, Need::Never),
            source(1, Need::Never),
            source(2, Need::Always),
            source(3, Need::Always),
            source(4, Need::Always),
        ];
        let of = |level| source_of(&places, &sources, "#0d00d00d", level);
        assert_eq!(of(None), Some(2));
        assert_eq!(of(Some("middle")), Some(4));
        assert_eq!(of(Some("low")), Some(2));
        assert_eq!(
            source_of(&places, &sources[..2], "#0d00d00d", None),
            Some(0)
        );
        assert_eq!(source_of(&places, &sources, "#0dead", None), None);
    }

    fn words(d: &Details) -> Vec<&str> {
        d.steps.iter().map(|s| s.words.as_str()).collect()
    }

    /// Seed #1875's shape: child Link starts in the Desert Colossus, adult
    /// in Zora's Fountain, and swimming, jumping and lifting are shuffled.
    fn colossus_and_fountain() -> Option<Standing> {
        use crate::entrances::{SpawnPool, Spawns, Table};
        use crate::known::map;
        let romfs = crate::game::dev_dump()?;
        let book = crate::rules::Book::load().unwrap();
        let pool = SpawnPool::read(&romfs, &Table::read(&romfs).unwrap(), &book).unwrap();
        let start = |era: Era, map: &MapName| {
            let found = (pool.starts().iter()).find(|(e, s)| *e == era && s.map == map.get());
            found.expect("a start on the map").1.clone()
        };
        let spawns = Spawns {
            child: start(Era::Child, map::DESERT_COLOSSUS_CHILD),
            adult: start(Era::Adult, map::ZORA_FOUNTAIN_ADULT),
        };
        let mut on = crate::impossible::every_kind();
        for shuffle in [
            Setting::ShuffleSwim,
            Setting::ShuffleJump,
            Setting::ShuffleLift,
        ] {
            on.set(shuffle, true);
        }
        standing_at(&on, &[], &spawns)
    }

    /// Seed #1875 asked an ocarina and a warp song for every one of
    /// Dodongo's Cavern's checks (#1334): now its door, then its entrance's
    /// wall crack, inside it.
    #[test]
    fn dodongos_cavern_asks_its_door_and_never_a_warp_link_cant_play() {
        let Some(mut s) = colossus_and_fountain() else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
        let map = s.details(DC_MAP);
        assert_eq!(
            words(&map),
            ["Enter Dodongo's Cavern", "explosives or Goron Bracelet"],
            "{map:?}"
        );
        let reach = &map.steps[0];
        assert!(
            reach.reach && !reach.met && reach.items.is_empty(),
            "{reach:?}"
        );
        assert_eq!(reach.to.as_deref(), Some("Dodongo's Cavern"), "{reach:?}");
        assert!(
            map.ages.iter().all(|a| a.items[0].is_none()),
            "no items for a door: {map:?}"
        );
        let side = s.details(DC_LOBBY_SIDE);
        assert_eq!(
            words(&side),
            [
                "Enter Dodongo's Cavern",
                "explosives or Goron Bracelet",
                "explosives or Megaton Hammer"
            ],
            "{side:?}"
        );
        for d in [&map, &side] {
            let items = d.steps.iter().flat_map(|s| &s.items);
            assert!(
                items
                    .clone()
                    .all(|i| !i.contains("Ocarina") && !i.contains("Melody")),
                "{d:?}"
            );
        }
        holding_all_but(&mut s, "");
        let map = s.details(DC_MAP);
        assert!(map.steps[0].reach && map.steps[0].met, "{map:?}");
    }

    /// Death Mountain Trail's bean patch Gold Skulltula, behind the bomb
    /// flower's boulder by Dodongo's Cavern.
    const DMT_BEAN_GS: u64 = Check::DMTGSBeanPatch.hash();
    /// The Colossus Skulltula on the sand fall's cliff, which the bean
    /// plant's leaf reaches.
    const COLOSSUS_SANDFALL_GS: u64 = Check::ColossusGSSandfall.hash();

    /// Dodongo's Cavern's way out lands by the bean patch: a door Link
    /// doesn't reach yet must not hide the boulder on the way he walks.
    #[test]
    fn a_way_past_a_boulder_beats_a_door_link_cant_reach() {
        let gate = Settings::from([
            (Setting::OpenForest, OpenForest::Open.into()),
            (Setting::KakarikoGate, true.into()),
            (Setting::GoldSkulltulas, true.into()),
        ]);
        let Some(mut s) = standing(&gate, &[]) else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
        let gs = s.details(DMT_BEAN_GS);
        assert!(
            gs.steps
                .iter()
                .any(|s| !s.met && s.words.contains("Goron Bracelet")),
            "{gs:?}"
        );
    }

    /// The boulder before Dodongo's Cavern breaks only to its bomb flower
    /// (#1433): child Link with bombs, the Kokiri Sword and a bottled bug
    /// still waits on the Goron Bracelet for the bean patch's Skulltula.
    #[test]
    fn only_the_bomb_flower_breaks_the_cavern_s_boulder() {
        let gate = Settings::from([
            (Setting::OpenForest, OpenForest::Open.into()),
            (Setting::KakarikoGate, true.into()),
            (Setting::GoldSkulltulas, true.into()),
        ]);
        let Some(mut s) = standing(&gate, &[]) else {
            return;
        };
        let held = |item: &crate::known::ItemName| crate::generate::Held {
            item: item.get().into(),
            ..sword()
        };
        let mut start = vec![
            sword(),
            held(crate::known::item::BOMB_BAG_SMALL),
            held(crate::known::item::BOTTLE_BUG),
        ];
        s.update(&start, &[], &BTreeSet::new());
        let gs = s.details(DMT_BEAN_GS);
        assert!(
            (gs.steps.iter()).any(|s| !s.met && s.words.contains("Goron Bracelet")),
            "bombs open the boulder: {gs:?}"
        );
        start.push(held(crate::known::item::GAUNTLET_GORON));
        s.update(&start, &[], &BTreeSet::new());
        let gs = s.details(DMT_BEAN_GS);
        assert!(gs.steps.iter().all(|s| s.met), "{gs:?}");
    }

    #[test]
    fn a_check_in_the_spawns_area_has_no_door_to_enter() {
        let Some(mut s) = colossus_and_fountain() else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
        let colossus: BTreeSet<u64> = (s.world.locations.iter())
            .filter(|l| s.world.places[l.place].1 == Era::Child)
            .filter(|l| s.words.area(&s.world.places[l.place].0) == "Desert Colossus")
            .map(|l| l.hash)
            .collect();
        let mut child_only = 0;
        for hash in colossus {
            let d = s.details(hash);
            if d.ages.iter().map(|a| a.age).ne([Age::Child]) {
                continue;
            }
            child_only += 1;
            assert!(d.steps.iter().all(|s| !s.reach), "{hash}: {d:?}");
        }
        assert!(child_only > 0, "no child check in the Desert Colossus");
    }

    #[test]
    fn no_way_steps_through_a_warp() {
        let Some(mut s) = colossus_and_fountain() else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
        let hashes: BTreeSet<u64> = s.world.locations.iter().map(|l| l.hash).collect();
        let warps: Vec<String> = (hashes.into_iter())
            .flat_map(|h| s.details(h).steps.into_iter().map(move |s| (h, s)))
            .filter(|(_, s)| !s.reach && s.flag.is_none() && s.from.is_none() && s.to.is_some())
            .map(|(h, s)| format!("{h}: {s:?}"))
            .collect();
        assert!(warps.is_empty(), "{}", warps.join("\n"));
    }

    #[test]
    fn the_slingshot_chest_takes_the_scrub_and_nothing_of_its_own() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(SLINGSHOT_CHEST);
        let [.., step] = &chest.steps[..] else {
            panic!("{chest:?}");
        };
        assert_eq!(
            step.words,
            Ability::BeatDekuScrub.word(),
            "the scrub's door, and nothing of its own: {chest:?}"
        );
        assert!(
            !step.met && step.to.as_deref().is_some_and(|t| t.contains("Slingshot")),
            "{step:?}"
        );
        let [child] = &chest.ages[..] else {
            panic!("only a child gets in: {chest:?}");
        };
        assert_eq!(child.age, Age::Child);
        let items = child.items.last().cloned().flatten().unwrap_or_default();
        assert!(
            items.contains("Slingshot") && items.contains("Shield"),
            "{items}"
        );
        assert!(
            !items.contains("Bigger"),
            "one name for an upgrade line: {items}"
        );
        assert!(!items.contains('_'), "by name, not id: {items}");
        holding_all_but(&mut s, "");
        let chest = s.details(SLINGSHOT_CHEST);
        assert!(chest.steps.iter().all(|s| s.met), "{chest:?}");
    }

    #[test]
    fn a_flag_reads_as_its_own_rule_never_its_hash() {
        let Some(mut s) = standing(&crate::impossible::every_kind(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(LIZALFOS_CHEST);
        assert!(!chest.steps.is_empty(), "{chest:?}");
        assert!(
            words(&chest)
                .iter()
                .all(|w| !w.contains('#') && !w.contains("flag:")),
            "{chest:?}"
        );
    }

    #[test]
    fn a_check_both_ages_reach_lists_each_ages_items() {
        let on = Settings::from([
            (Setting::GoldSkulltulas, true.into()),
            (Setting::AdultDekuTree, true.into()),
        ]);
        let Some(mut s) = standing(&on, &[]) else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
        let gs = s.details(DEKU_BASEMENT_GS);
        let ages: Vec<Age> = gs.ages.iter().map(|a| a.age).collect();
        assert_eq!(ages, [Age::Child, Age::Adult], "{gs:?}");
        let all = |age: usize| {
            gs.ages[age]
                .items
                .iter()
                .flatten()
                .cloned()
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert!(
            all(0).contains("Slingshot") && all(1).contains("Bow"),
            "{gs:?}"
        );
    }

    #[test]
    fn an_unreached_check_names_the_steps_it_lacks() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        for hash in [WATER, ROCK_SCRUB, GROTTO] {
            let d = s.details(hash);
            assert!(d.steps.iter().any(|s| !s.met), "{hash}: {d:?}");
        }
    }

    #[test]
    fn a_check_without_a_rule_reads_its_compiled_need_in_words() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        holding_all_but(&mut s, "GlassTruth");
        let chest = s.details(BOTW_BOMBABLE);
        let lacks: Vec<&NeedStep> = chest.steps.iter().filter(|s| !s.met).collect();
        assert!(!lacks.is_empty(), "{chest:?}");
        assert!(
            words(&chest).iter().all(|w| !w.contains('_')),
            "in words, not ids: {chest:?}"
        );
        let items = (chest.ages.iter())
            .flat_map(|a| a.items.iter().flatten())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            items.contains("of Truth") && !items.contains("Melody"),
            "{items}"
        );
    }

    /// Whether `text` holds a `#` and hex digits the way a raw flag hash
    /// prints.
    fn has_hash(text: &str) -> bool {
        text.split('#')
            .skip(1)
            .any(|rest| rest.chars().take_while(char::is_ascii_hexdigit).count() >= 4)
    }

    /// Whether `text` lists what a group or a level says in one name (a
    /// Bombchu pack, a bottle's contents, a count of an upgrade line), or
    /// names a key copy or a place by its id.
    fn noisy(text: &str) -> bool {
        [
            "Five Bombchus",
            "Empty Bottle or",
            "× Hookshot",
            "× Goron Bracelet",
            "Key Ring",
            "-adult",
            "-child",
        ]
        .iter()
        .any(|n| text.contains(n))
    }

    #[test]
    fn no_check_reads_a_raw_hash_id_or_item_group_or_leaves_out_an_age() {
        assert!(has_hash("Flag #0123abcd or Bow") && !has_hash("Slingshot or Bow"));
        let mut on = crate::impossible::every_kind();
        on.set(Setting::AdultDekuTree, true);
        let Some(mut s) = standing(&on, &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let hashes: BTreeSet<u64> = s.world.locations.iter().map(|l| l.hash).collect();
        assert!(hashes.len() > 1000, "{} checks", hashes.len());
        let mut out = Vec::new();
        for hash in hashes {
            let name = (s.words.book().check(hash)).map_or("(no rule)", |c| c.name.as_str());
            let d = s.details(hash);
            let texts = (d.steps.iter())
                .flat_map(|s| [Some(&s.words), s.from.as_ref(), s.to.as_ref()])
                .chain(
                    d.ages
                        .iter()
                        .flat_map(|a| a.items.iter().map(Option::as_ref)),
                )
                .flatten();
            for text in texts {
                if text.contains("flag:") || has_hash(text) || text.contains("Item_") || noisy(text)
                {
                    out.push(format!("{name} [{hash}]: \"{text}\""));
                }
            }
            let eras = (s.world.locations.iter())
                .filter(|l| l.hash == hash && s.ever[l.place])
                .map(|l| s.world.places[l.place].1)
                .collect::<BTreeSet<_>>();
            if eras.len() != d.ages.len() {
                out.push(format!(
                    "{name} [{hash}]: ages {:?}, reached at {eras:?}",
                    d.ages
                ));
            }
        }
        assert!(
            out.is_empty(),
            "{} offenders:\n{}",
            out.len(),
            out.join("\n")
        );
    }

    /// Seed #1916's shape: child Link holds the Kokiri Sword, a bottled
    /// bug and the Goron Bracelet, with the Door of Time closed and jumping
    /// shuffled. The bean patch's flag is set at its soil, by Dodongo's
    /// Cavern, not at the map's root up past the summit's gap, so the
    /// Skulltula never asks the Roc's Feather.
    #[test]
    fn a_soil_s_bugs_are_dropped_at_the_soil() {
        let closed = Settings::from([
            (Setting::OpenForest, OpenForest::Open.into()),
            (Setting::KakarikoGate, true.into()),
            (Setting::GoldSkulltulas, true.into()),
            (Setting::ShuffleJump, true.into()),
            (Setting::DoorOfTime, DoorOfTime::Closed.into()),
        ]);
        let Some(mut s) = standing(&closed, &[]) else {
            return;
        };
        let held = |item: &crate::known::ItemName| crate::generate::Held {
            item: item.get().into(),
            ..sword()
        };
        let start = [
            sword(),
            held(crate::known::item::BOTTLE_BUG),
            held(crate::known::item::GAUNTLET_GORON),
        ];
        s.update(&start, &[], &BTreeSet::new());
        let status = s.status(DMT_BEAN_GS, false);
        assert_eq!(status, CheckStatus::InLogic, "{:?}", s.details(DMT_BEAN_GS));
    }

    /// A bean's ride reads as what planting it takes, never as its soil's
    /// word: the Colossus sand fall Skulltula's way up says `Magic Beans`.
    #[test]
    fn a_bean_reads_as_planting_it() {
        let skulltulas = Settings::from([(Setting::GoldSkulltulas, true.into())]);
        let Some(mut s) = standing(&skulltulas, &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let hashes: BTreeSet<u64> = s.world.locations.iter().map(|l| l.hash).collect();
        for hash in hashes {
            let d = s.details(hash);
            let bean = d.steps.iter().find(|st| st.words.contains(BEAN));
            assert!(bean.is_none(), "{hash}: {bean:?}");
        }
        let gs = s.details(COLOSSUS_SANDFALL_GS);
        let words: Vec<&str> = gs.steps.iter().map(|st| st.words.as_str()).collect();
        assert!(words.iter().any(|w| w.contains("Magic Beans")), "{words:?}");
    }

    /// A flag the check waits on reads as steps of its own: the way to
    /// where it's set, then what setting it takes, named for the flag.
    /// With nothing held, every check waiting on a flag a source sets and
    /// Link hasn't shows that source's step.
    #[test]
    fn a_flag_the_check_waits_on_shows_where_it_s_set() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let mut shown = 0;
        let hashes: BTreeSet<u64> = s.world.locations.iter().map(|l| l.hash).collect();
        for hash in hashes {
            let d = s.details(hash);
            let Some(l) = (s.world.locations.iter()).find(|l| l.hash == hash && s.ever[l.place])
            else {
                continue;
            };
            let mut flags = BTreeSet::new();
            l.need.flags(&mut flags);
            for flag in flags.into_iter().filter(|f| !s.have.flag(f)) {
                let Some(source) = (s.world.sources.iter()).find(|x| same_flag(&x.item, flag))
                else {
                    continue;
                };
                let set = (d.steps.iter())
                    .find(|st| st.flag.as_ref() == Some(&source.name) && st.from.is_none());
                assert!(set.is_some(), "{hash} waits on {flag}: {d:#?}");
                shown += 1;
            }
        }
        assert!(shown > 0, "no check waits on a flag Link hasn't set");
    }
}
