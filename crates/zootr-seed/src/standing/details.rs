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
    /// The room or map it's in, by name: where its way leads. A zone its
    /// overworld map names says what the step into it asks too: `The Lab's
    /// Pool (Iron Boots)`. `None` when no age could ever get it.
    pub room: Option<String>,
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
        // What the step into its zone asks, where its map names the zone.
        let gate = first.zip(path.as_ref()).and_then(|(l, (_, edges))| {
            words.zone(&world.places[l.place].0)?;
            let into = edges.last().filter(|&&e| world.edges[e].to == l.place)?;
            Some(edge_step(*into, None)?.0.words)
        });
        let room = first.map(|l| {
            let name = words.place(&world.places[l.place].0);
            match &gate {
                Some(gate) => format!("{name} ({gate})"),
                None => name,
            }
        });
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
            room,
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
    use zootr_logic::engine::fixture::{at, item as one, source};

    use super::super::tests::*;
    use super::*;
    use crate::known::item;
    use crate::logic::{Gives, World};

    /// A flag set at each water level, its rule met only at the low one:
    /// the low copy's source is shown, wherever it stands in the list, and
    /// of those that can hold, one at the level the way leads to.
    #[test]
    fn a_flags_source_is_one_its_need_can_hold_at() {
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

    /// A check in the keep past `gate`, which asks `need`, and `sources`.
    /// Each age is back at its hill on Return to Start.
    fn in_the_keep(gate: Need, need: Need, sources: Vec<Source>) -> Option<Standing> {
        let mut world = World::of(hills(gate, vec![at(1, KEEP, need)], sources));
        let back = |to| crate::logic::Edge {
            from: None,
            to,
            need: Need::Always,
            words: None,
        };
        world.edges.extend([back(HILL), back(OLD_HILL)]);
        world.starts.returns = vec![(Era::Child, 2), (Era::Adult, 3)];
        standing_of(world, false)
    }

    fn words(d: &Details) -> Vec<&str> {
        d.steps.iter().map(|s| s.words.as_str()).collect()
    }

    #[test]
    fn a_check_asks_its_area_s_door_then_its_own_rule() {
        let (hookshot, bow) = (one(item::HOOKSHOT.get()), one(item::RANGE_BOW.get()));
        let Some(mut s) = in_the_keep(hookshot, bow, vec![]) else {
            return;
        };
        saved(&mut s, &[]);
        let d = s.details(1);
        assert_eq!(words(&d), ["Enter FakeKeep", "Fairy Bow"], "{d:?}");
        let [door, own] = &d.steps[..] else {
            panic!("{d:?}")
        };
        assert!(door.reach && !door.met && door.items.is_empty(), "{door:?}");
        assert_eq!(door.to.as_deref(), Some("FakeKeep"), "{door:?}");
        assert_eq!(d.room.as_deref(), Some("FakeKeep"), "the check's room");
        assert_eq!(own.items, [item::RANGE_BOW.get()], "{own:?}");
        let [adult] = &d.ages[..] else {
            panic!("{d:?}")
        };
        assert_eq!(adult.age, Age::Adult);
        assert_eq!(
            adult.items,
            [None, Some("Fairy Bow".into())],
            "none for a door"
        );
        let hookshot = key(&s, item::HOOKSHOT);
        saved(&mut s, &[hookshot]);
        let met: Vec<bool> = s.details(1).steps.iter().map(|s| s.met).collect();
        assert_eq!(met, [true, false], "in, without the bow");
    }

    #[test]
    fn a_check_in_the_spawns_area_has_no_door_to_enter() {
        let bow = one(item::RANGE_BOW.get());
        let Some(mut s) = in_the_keep(Need::Always, bow, vec![]) else {
            return;
        };
        s.world.edges[3].to = KEEP;
        saved(&mut s, &[]);
        assert_eq!(words(&s.details(1)), ["Fairy Bow"]);
    }

    #[test]
    fn a_check_both_ages_reach_lists_each_ages_items() {
        let checks = vec![
            at(1, HILL, one(item::RANGE_SLING_SHOT.get())),
            at(1, OLD_HILL, one(item::RANGE_BOW.get())),
        ];
        let Some(mut s) = standing(Need::Always, checks, vec![]) else {
            return;
        };
        saved(&mut s, &[]);
        let d = s.details(1);
        let last = |age: Age| {
            let of = d.ages.iter().find(|a| a.age == age);
            of.and_then(|a| a.items.last().cloned().flatten())
        };
        assert_eq!(
            last(Age::Child).as_deref(),
            Some("Fairy Slingshot"),
            "{d:?}"
        );
        assert_eq!(last(Age::Adult).as_deref(), Some("Fairy Bow"), "{d:?}");
    }

    /// A flag the check waits on reads as steps of its own: the way to
    /// where it's set, then what setting it takes, named for the flag.
    #[test]
    fn a_flag_the_check_waits_on_shows_where_it_s_set() {
        let flag = "#0d00d00d";
        let bow = one(item::RANGE_BOW.get());
        let set = source(OLD_HILL, flag, Gives::Flag, bow);
        let waits = Need::Flag(flag.into());
        let Some(mut s) = in_the_keep(Need::Always, waits, vec![set]) else {
            return;
        };
        saved(&mut s, &[]);
        let d = s.details(1);
        let step = d.steps.iter().find(|s| s.flag.is_some());
        let step = step.unwrap_or_else(|| panic!("{d:?}"));
        assert_eq!(step.flag.as_deref(), Some("Fake Source"));
        assert_eq!(step.to.as_deref(), Some("FakeHill_Adult"));
        assert_eq!((step.words.as_str(), step.met), ("Fairy Bow", false));
        let bow = key(&s, item::RANGE_BOW);
        saved(&mut s, &[bow]);
        assert!(s.details(1).steps.iter().all(|s| s.flag.is_none()), "set");
    }
}
