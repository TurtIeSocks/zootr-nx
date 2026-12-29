//! Which hint each gossip stone reads. See
//! `docs/superpowers/specs/2026-12-04-stone-hints-design.md`.
//!
//! Two rules hold whatever the settings: no two stones say the same thing
//! while there's something else to say, and no stone names the area it
//! stands in while another can ([`apart`]).

use std::collections::{BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use super::dog::Hunted;
use super::{Hint, Kind, Place, STONES, area, barren};
use crate::check_names;
use crate::generate::Spot;
use crate::known::ItemName;
use crate::rng::Rng;
use crate::settings::{HintClarity, HintDistribution};

/// The stream the item hints are drawn from.
const DRAW: u64 = u64::from_le_bytes(*b"gossip!!");
/// The stream the kinds of hint are shuffled together from.
const JOIN: u64 = u64::from_le_bytes(*b"foolish!");

/// What a seed's stones are picked from, and how.
pub struct Pick<'a> {
    pub spots: &'a [Spot],
    /// Every item a rule names (`World::items`).
    pub wanted: &'a BTreeSet<&'a str>,
    /// The checks a [`super::Dedicated`] hint already names.
    pub named: &'a BTreeSet<u64>,
    /// How many stones name a barren area.
    pub barren: usize,
    /// Whether Link still wins with none of what these checks hold
    /// ([`crate::fill::skips`]).
    pub skips: &'a dyn Fn(&HashSet<u64>) -> bool,
    /// The entrance hints the stones tell too ([`super::door::drawn`]).
    pub doors: Vec<Hint>,
    /// The dogs a hunt asks for.
    pub dogs: Hunted,
    pub from: HintDistribution,
    pub clarity: HintClarity,
    pub seed: u64,
}

impl Pick<'_> {
    /// Each stone's hint, in the stones' order: the barren areas, the
    /// entrance hints and the dogs once each, then item hints that never name
    /// a barren one, repeating only when they run out. Empty with nothing to hint. `area_name` is an
    /// area's name as hints print it.
    pub fn stones(&self, romfs: &Romfs, area_name: impl Fn(&str) -> String) -> Result<Vec<Hint>> {
        let areas = area::of_spots(romfs, self.spots)?;
        let mut candidates = barren::candidates(self.spots, &areas);
        candidates.retain(|c| !self.dogs.areas.contains(&c.area));
        let drawn = barren::pick(&candidates, self.barren, self.seed);
        let drawn = self.together(drawn, &areas);
        let said: BTreeSet<String> = (drawn.iter())
            .filter_map(|h| h.place.area())
            .map(&area_name)
            .collect();
        let mut drawn = [drawn, self.doors.clone()].concat();
        let room = STONES - drawn.len();
        let mut items = self.items(&areas, area_name, &said, usize::MAX);
        let dogs = self.dogs.drawn(items.len(), room, self.seed);
        items.truncate(room - dogs.len());
        drawn.extend(dogs);
        laid_out(romfs, drawn, &items, self.seed)
    }

    /// The barren areas of `drawn` Link can skip together, in their
    /// order: one he can't skip with those before it is dropped. Nothing
    /// in one is on the Way of the Hero, but one or two may still hold
    /// every copy of an item between them, where a seed deals more copies
    /// than its rules ask. What Link has from the start is his whatever
    /// he skips.
    fn together(&self, drawn: Vec<Hint>, areas: &HashMap<u64, String>) -> Vec<Hint> {
        let held = |drawn: &[Hint]| -> HashSet<u64> {
            let named: BTreeSet<&str> = drawn.iter().filter_map(|h| h.place.area()).collect();
            let inside = |s: &&Spot| named.contains(&**areas.get(&s.hash).unwrap_or(&s.area));
            let found = self.spots.iter().filter(|s| !s.given);
            found.filter(inside).map(|s| s.hash).collect()
        };
        if drawn.is_empty() || (self.skips)(&held(&drawn)) {
            return drawn;
        }
        let mut kept: Vec<Hint> = Vec::new();
        for hint in drawn {
            kept.push(hint);
            if !(self.skips)(&held(&kept)) {
                kept.pop();
            }
        }
        kept
    }

    /// Up to `most` item hints, no two saying the same thing, none saying
    /// what a dedicated hint does and none naming an area of `barren`.
    /// `areas` is each spot's area.
    fn items(
        &self,
        areas: &HashMap<u64, String>,
        area_name: impl Fn(&str) -> String,
        barren: &BTreeSet<String>,
        most: usize,
    ) -> Vec<Hint> {
        let of = |s: &Spot| {
            let area = areas.get(&s.hash).unwrap_or(&s.area).clone();
            let name = area_name(&area);
            (area, name)
        };
        let at = |s: &'_ Spot| match self.clarity {
            HintClarity::Place => place_of(s).to_owned(),
            HintClarity::Area => String::new(),
        };
        // What the dedicated hints say is no news from a stone.
        let mut said: BTreeSet<(&str, String, String)> = (self.spots.iter())
            .filter(|s| self.named.contains(&s.hash))
            .map(|s| (s.item_name.as_str(), of(s).1, at(s)))
            .collect();
        let mut found: Vec<&Spot> = (self.spots.iter())
            .filter(|s| self.draws(s) && !self.named.contains(&s.hash))
            .collect();
        found.sort_by_key(|s| s.hash);
        Rng::new(self.seed ^ DRAW).shuffle(&mut found);
        if self.from == HintDistribution::TheWay {
            found.sort_by_key(|s| s.round.unwrap_or(u16::MAX));
        }
        (found.into_iter())
            .filter_map(|s| {
                let ((area, name), at) = (of(s), at(s));
                if barren.contains(&name) {
                    return None;
                }
                let new = said.insert((s.item_name.as_str(), name, at.clone()));
                new.then(|| Hint {
                    kind: Kind::Item,
                    place: match at.is_empty() {
                        true => Place::Area(area),
                        false => Place::Check { area, name: at },
                    },
                    item: Some(ItemName::of(&s.item)),
                    hash: Some(s.hash),
                })
            })
            .take(most)
            .collect()
    }

    /// Whether the distribution draws hints from `s`.
    fn draws(&self, s: &Spot) -> bool {
        match self.from {
            // A trap passes for another item until its get, so no stone
            // names one.
            HintDistribution::Everything => {
                !s.kept && !s.given && !s.impossible && s.passes_for.is_empty()
            }
            // Link already holds what the opening gives, and can't reach
            // an impossible check.
            HintDistribution::Needed => {
                self.wanted.contains(s.item.as_str()) && !s.given && !s.impossible
            }
            HintDistribution::TheWay => s.hero && !s.given,
        }
    }
}

/// Where `s` is inside its area, as the tracker names it but for the area.
fn place_of(s: &Spot) -> &str {
    match s.custom.as_str() {
        "" => &s.place,
        name => spoken(check_names::within(name)),
    }
}

/// `name` as a stone says it: "Ocarina of Time Item" reads "Ocarina of
/// Time". A one-word rest keeps its "Item" ("Underwater Item").
fn spoken(name: &str) -> &str {
    match name.strip_suffix(" Item") {
        Some(rest) if rest.contains(' ') => rest,
        _ => name,
    }
}

/// What the app adds to the hints an Archipelago seed came with.
pub struct Given<'a> {
    pub spots: &'a [Spot],
    /// The item and barren hints the world picked.
    pub hints: &'a [Hint],
    /// The entrance hints, which take the last items' stones.
    pub doors: Vec<Hint>,
    pub clarity: HintClarity,
    pub seed: u64,
}

/// Each stone's hint in an Archipelago seed: a check among the spots by its
/// pause-map area, and by its name with the clarity at Check, and a barren
/// area by the word the world has for it ([`area::word`]).
pub fn given(romfs: &Romfs, from: Given) -> Result<Vec<Hint>> {
    let areas = area::of_spots(romfs, from.spots)?;
    let spots: HashMap<u64, &Spot> = from.spots.iter().map(|s| (s.hash, s)).collect();
    let placed = |h: &Hint| -> Result<Hint> {
        let place = match (&h.kind, h.hash.and_then(|hash| spots.get(&hash))) {
            (Kind::Barren, _) => {
                let word = h.place.area().unwrap_or_default();
                let named = areas.values().find(|a| area::word(a) == word);
                Place::Area(
                    named
                        .with_context(|| format!("a hint names area {word}, which has no check"))?
                        .clone(),
                )
            }
            (_, Some(s)) => {
                let area = areas[&s.hash].clone();
                match from.clarity {
                    HintClarity::Area => Place::Area(area),
                    HintClarity::Place => Place::Check {
                        area,
                        name: place_of(s).to_owned(),
                    },
                }
            }
            (_, None) => h.place.clone(),
        };
        Ok(Hint { place, ..h.clone() })
    };
    let hints = from.hints.iter().map(placed).collect::<Result<Vec<_>>>()?;
    let (barren, items): (Vec<_>, Vec<_>) =
        (hints.into_iter()).partition(|h| h.kind == Kind::Barren);
    laid_out(romfs, [barren, from.doors].concat(), &items, from.seed)
}

/// Each stone's hint: the `drawn` ones once each, shuffled by `seed` among
/// the `items`, which repeat over the stones left.
fn laid_out(romfs: &Romfs, drawn: Vec<Hint>, items: &[Hint], seed: u64) -> Result<Vec<Hint>> {
    let room = STONES.saturating_sub(drawn.len());
    let mut hints: Vec<Hint> = items.iter().cycle().take(room).cloned().collect();
    if !drawn.is_empty() {
        hints.extend(drawn);
        Rng::new(seed ^ JOIN).shuffle(&mut hints);
    }
    settled(romfs, &hints)
}

/// `hints`, repeated to one for each stone, then moved [`apart`] from the
/// stones' own areas.
fn settled(romfs: &Romfs, hints: &[Hint]) -> Result<Vec<Hint>> {
    let mut hints: Vec<Hint> = hints.iter().cycle().take(STONES).cloned().collect();
    if !hints.is_empty() {
        apart(&mut hints, &area::of_stones(romfs, &super::names(romfs)?)?);
    }
    Ok(hints)
}

/// Swap `hints` until no stone reads one naming the area it stands in:
/// Link is there already. `stones` is each stone's areas, in order. Each
/// clash trades with the nearest stone that leaves neither clashing, so
/// the rest keep their order. One only stays when the other hints and the
/// other stones are all of that area too, which no order mends.
fn apart(hints: &mut [Hint], stones: &[BTreeSet<String>]) {
    let len = hints.len().min(stones.len());
    let clash = |h: &Hint, at: usize| h.place.area().is_some_and(|a| stones[at].contains(a));
    for at in 0..len {
        if !clash(&hints[at], at) {
            continue;
        }
        let trade = (0..len)
            .filter(|&to| !clash(&hints[to], at) && !clash(&hints[at], to))
            .min_by_key(|to| to.abs_diff(at));
        if let Some(to) = trade {
            hints.swap(at, to);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeMap;

    use zootr_ids::dogs::Dog;

    use super::*;
    use crate::known::{self, item};
    use crate::settings::Setting;

    #[test]
    fn a_stone_drops_item_from_a_name_that_reads_without_it() {
        assert_eq!(spoken("Ocarina of Time Item"), "Ocarina of Time");
        assert_eq!(spoken("Underwater Item"), "Underwater Item");
        assert_eq!(spoken("Fake Chest"), "Fake Chest");
    }

    fn spot(hash: u64, area: &str, item: &str) -> Spot {
        Spot {
            hash,
            area: area.into(),
            item: item.into(),
            item_name: item.into(),
            ..Default::default()
        }
    }

    fn pick<'a>(
        spots: &'a [Spot],
        wanted: &'a BTreeSet<&'a str>,
        named: &'a BTreeSet<u64>,
    ) -> Pick<'a> {
        Pick {
            spots,
            wanted,
            named,
            barren: 0,
            skips: &|_| true,
            doors: vec![],
            dogs: Hunted::default(),
            from: HintDistribution::Needed,
            clarity: HintClarity::Area,
            seed: 7,
        }
    }

    /// A dedicated hint names one copy, so the stones may name another,
    /// where that says something new.
    #[test]
    fn a_stone_names_the_copy_no_dedicated_hint_named() {
        needs_names!();
        let hook = item::HOOKSHOT.get();
        let near = spot(3, "Area1", hook);
        let spots = [spot(1, "Area1", hook), spot(2, "Area2", hook), near];
        let on = crate::settings::Words::of([Setting::DampesDiary]);
        let lines = crate::progressive::Lines::default();
        let keys = crate::keys::KeyModes::fixed(crate::settings::DungeonKeys::Vanilla);
        let answered = crate::hints::dedicated(&spots, &on, None, &[], lines, &keys);
        let (wanted, said) = (BTreeSet::from([hook]), crate::hints::named(&answered));
        let hints = items(&pick(&spots, &wanted, &said));
        assert_eq!(hints.iter().map(|h| h.hash).collect::<Vec<_>>(), [Some(2)]);
    }

    fn barren(area: &str) -> Hint {
        Hint {
            kind: Kind::Barren,
            place: Place::Area(area.into()),
            item: None,
            hash: None,
        }
    }

    /// One barren area holds both copies of a key, and Link needs one:
    /// neither is on the Way of the Hero, and the stones still don't name
    /// it. A copy he has from the start is his whatever they name.
    #[test]
    fn a_barren_area_link_can_t_skip_alone_is_dropped() {
        let mut spots = [
            spot(1, "FakeHill", "Item_FakeKey"),
            spot(2, "FakeHill", "Item_FakeKey"),
        ];
        let (wanted, none) = (BTreeSet::new(), BTreeSet::new());
        let drawn = vec![barren("FakeHill")];
        let skips = |checks: &HashSet<u64>| !(checks.contains(&1) && checks.contains(&2));
        let kept = |spots: &[Spot]| {
            let asked = Pick {
                skips: &skips,
                ..pick(spots, &wanted, &none)
            };
            asked.together(drawn.clone(), &HashMap::new())
        };
        assert_eq!(kept(&spots), []);
        spots[1].given = true;
        assert_eq!(kept(&spots), drawn);
    }

    /// Two barren areas hold both copies of a key between them, and Link
    /// needs one: the stones name the first drawn and not the other.
    #[test]
    fn barren_areas_link_can_t_skip_together_lose_the_later_one() {
        let spots = [
            spot(1, "FakeHill", "Item_FakeKey"),
            spot(2, "FakeLake", "Item_FakeKey"),
            spot(3, "FakeCave", "Item_FakeJunk"),
        ];
        let (wanted, none) = (BTreeSet::new(), BTreeSet::new());
        let drawn = ["FakeHill", "FakeLake", "FakeCave"].map(barren).to_vec();
        let skips = |checks: &HashSet<u64>| !(checks.contains(&1) && checks.contains(&2));
        let asked = Pick {
            skips: &skips,
            ..pick(&spots, &wanted, &none)
        };
        let kept = asked.together(drawn.clone(), &HashMap::new());
        assert_eq!(kept, [drawn[0].clone(), drawn[2].clone()]);
        // Areas he can skip together all stay, as does one alone.
        let all = pick(&spots, &wanted, &none);
        assert_eq!(all.together(drawn.clone(), &HashMap::new()), drawn);
        let alone = asked.together(drawn[..1].to_vec(), &HashMap::new());
        assert_eq!(alone, drawn[..1]);
    }

    /// One stone stands in the Lost Woods' maps and in Kokiri Forest's, so
    /// it names neither.
    #[test]
    fn a_stone_two_areas_place_names_neither() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let two = [known::area::LOST_WOOD, known::area::KOKIRI_FOREST];
        let names = crate::hints::names(&romfs).unwrap();
        let areas = area::of_stones(&romfs, &names).unwrap();
        let in_both = |areas: &BTreeSet<String>| two.iter().all(|a| areas.contains(a.get()));
        let at = areas.iter().position(in_both).unwrap();
        for area in two {
            let hint = |area: String| Hint {
                kind: Kind::Barren,
                place: Place::Area(area),
                item: None,
                hash: None,
            };
            let mut hints: Vec<Hint> = (0..STONES).map(|n| hint(format!("Fake{n}"))).collect();
            hints[at] = hint(area.to_string());
            let said = settled(&romfs, &hints).unwrap();
            assert_ne!(said[at].place.area(), Some(area.get()), "{}", names[at]);
        }
    }

    /// The stones are all filled before they're kept apart, so with two
    /// door hints the ones that repeat keep out of their stone's area too.
    #[test]
    fn a_seed_with_only_door_hints_fills_every_stone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let areas = area::of_stones(&romfs, &crate::hints::names(&romfs).unwrap()).unwrap();
        // Repeated, the first hint falls on every other stone from here.
        let near = (2..STONES).step_by(2).find_map(|at| areas[at].first());
        let door = |area: &str| Hint {
            kind: Kind::Door,
            place: Place::Area(area.into()),
            item: None,
            hash: None,
        };
        let (wanted, none) = (BTreeSet::new(), BTreeSet::new());
        let asked = Pick {
            doors: vec![door(near.unwrap()), door("FakeHill")],
            ..pick(&[], &wanted, &none)
        };
        let hints = asked.stones(&romfs, str::to_owned).unwrap();
        assert_eq!(hints.len(), STONES);
        for (at, (hint, areas)) in hints.iter().zip(&areas).enumerate() {
            assert!(!areas.contains(hint.place.area().unwrap()), "stone {at}");
        }
    }

    /// The dogs of a hunt, each in a made-up area of its own.
    fn hunted() -> Hunted {
        let told: BTreeMap<Dog, String> = (Dog::ALL.iter())
            .map(|dog| (*dog, format!("Fake{dog}")))
            .collect();
        let areas = told.values().cloned().collect();
        Hunted { told, areas }
    }

    /// Mixed with `count` items, over many seeds: a dog is told once at most,
    /// though the items repeat.
    #[test]
    fn a_dog_has_one_stone_at_most() {
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let names: Vec<String> = (0..60).map(|n| format!("Item_Fake{n}")).collect();
        let (wanted, none) = (names.iter().map(|n| n.as_str()).collect(), BTreeSet::new());
        let mut left_out = false;
        for count in [3, 60] {
            let spots: Vec<Spot> = (0..count)
                .map(|n| spot(n, &format!("Area{n}"), &names[n as usize]))
                .collect();
            for seed in 0..5 {
                let asked = Pick {
                    dogs: hunted(),
                    seed,
                    ..pick(&spots, &wanted, &none)
                };
                let hints = asked.stones(&romfs, str::to_owned).unwrap();
                assert_eq!(hints.len(), STONES);
                let dogs: Vec<&Place> = (hints.iter().filter(|h| h.kind == Kind::Dog))
                    .map(|h| &h.place)
                    .collect();
                let once: BTreeSet<String> = dogs.iter().map(|p| format!("{p:?}")).collect();
                assert_eq!(dogs.len(), once.len());
                // With few items each dog gets a stone, and with many some don't.
                assert!(!dogs.is_empty());
                if count == 3 {
                    assert_eq!(dogs.len(), Dog::ALL.len());
                }
                left_out |= dogs.len() < Dog::ALL.len();
            }
        }
        assert!(left_out);
    }

    #[test]
    fn an_area_with_a_dog_to_find_is_never_barren() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spots = [spot(1, "FakeHill", "Item_A"), spot(2, "FakeLake", "Item_A")];
        let (wanted, none) = (BTreeSet::new(), BTreeSet::new());
        let barren = |areas: BTreeSet<String>| -> BTreeSet<String> {
            let dogs = Hunted {
                areas,
                ..Hunted::default()
            };
            let asked = Pick {
                barren: 2,
                dogs,
                ..pick(&spots, &wanted, &none)
            };
            let hints = asked.stones(&romfs, str::to_owned).unwrap();
            hints
                .iter()
                .map(|h| h.place.area().unwrap().to_owned())
                .collect()
        };
        assert_eq!(barren(BTreeSet::new()).len(), 2);
        let left = barren(["FakeHill".to_owned()].into());
        assert_eq!(left, ["FakeLake".to_owned()].into());
    }

    /// `pick`'s item hints with nothing barren, up to a stone each.
    fn items(pick: &Pick) -> Vec<Hint> {
        pick.items(&HashMap::new(), str::to_owned, &BTreeSet::new(), STONES)
    }

    #[test]
    fn hints_name_wanted_items_only_and_follow_the_seed() {
        needs_names!();
        let spots: Vec<Spot> = (0..60)
            .map(|h| {
                let item = [item::HOOKSHOT.get(), "Item_A"][h as usize % 2];
                spot(h, &format!("Area{h}"), item)
            })
            .collect();
        let wanted = BTreeSet::from([item::HOOKSHOT.get()]);
        let none = BTreeSet::new();
        let asked = pick(&spots, &wanted, &none);
        let hints = items(&asked);
        assert_eq!(hints.len(), 30);
        assert!(hints.iter().all(|h| h.item == Some(*item::HOOKSHOT)));
        assert!(hints.iter().all(|h| h.hash.is_some_and(|h| h % 2 == 0)));
        assert_eq!(hints, items(&asked));
        assert_ne!(hints, items(&Pick { seed: 8, ..asked }));
        // A check a dedicated hint already named stays off the stones.
        let named = (0..60).collect();
        assert!(items(&pick(&spots, &wanted, &named)).is_empty());
    }

    #[test]
    fn a_needed_stone_never_names_a_check_link_has_or_cannot_reach() {
        needs_names!();
        let hook = item::HOOKSHOT.get();
        let spots = [
            Spot {
                given: true,
                ..spot(1, "Area1", hook)
            },
            Spot {
                impossible: true,
                ..spot(2, "Area2", hook)
            },
            spot(3, "Area3", hook),
        ];
        let (wanted, none) = (BTreeSet::from([hook]), BTreeSet::new());
        let hints = items(&pick(&spots, &wanted, &none));
        assert_eq!(hints.iter().map(|h| h.hash).collect::<Vec<_>>(), [Some(3)]);
    }

    #[test]
    fn no_two_stones_say_the_same_thing() {
        let mut spots: Vec<Spot> = (0..60).map(|h| spot(h, "FakeHill", "Item_A")).collect();
        spots.push(spot(60, "FakeLake", "Item_A"));
        spots.push(spot(61, "FakeHill", "Item_B"));
        for (s, i) in spots.iter_mut().zip(0..) {
            s.place = format!("Fake Ledge {}", i / 2);
        }
        let (wanted, none) = (BTreeSet::from(["Item_A", "Item_B"]), BTreeSet::new());
        let asked = pick(&spots, &wanted, &none);
        let said = |hints: &[Hint]| -> BTreeSet<String> {
            (hints.iter())
                .map(|h| format!("{:?} {:?}", h.place, h.item))
                .collect()
        };
        let hints = items(&asked);
        assert_eq!((hints.len(), said(&hints).len()), (3, 3));
        // A place tells the same item's checks apart, so far as it differs.
        let hints = items(&Pick {
            clarity: HintClarity::Place,
            ..asked
        });
        assert_eq!((hints.len(), said(&hints).len()), (32, 32));
    }

    #[test]
    fn an_item_hint_never_names_a_barren_area() {
        let spots: Vec<Spot> = (0..60)
            .map(|h| {
                spot(
                    h,
                    ["FakeField", "FakeHill"][h as usize % 2],
                    &format!("{h}"),
                )
            })
            .collect();
        let names: Vec<String> = (0..60).map(|h| format!("{h}")).collect();
        let wanted = names.iter().map(String::as_str).collect();
        let none = BTreeSet::new();
        let barren = BTreeSet::from(["FakeField".to_owned()]);
        let hints =
            pick(&spots, &wanted, &none).items(&HashMap::new(), str::to_owned, &barren, STONES);
        assert_eq!(hints.len(), 30);
        assert!(hints.iter().all(|h| h.place.area() == Some("FakeHill")));
    }

    #[test]
    fn each_distribution_draws_from_its_own_pool() {
        let mut spots: Vec<Spot> = (0..8)
            .map(|h| {
                spot(
                    h,
                    &format!("Area{h}"),
                    ["Item_A", "Item_FakeJunk"][h as usize % 2],
                )
            })
            .collect();
        spots[2].hero = true;
        spots[4].kept = true;
        spots[5].passes_for = "Fake Bow".into();
        spots[6].given = true;
        spots[7].impossible = true;
        let (wanted, none) = (BTreeSet::from(["Item_A"]), BTreeSet::new());
        let drawn = |from| -> BTreeSet<u64> {
            (items(&Pick {
                from,
                ..pick(&spots, &wanted, &none)
            })
            .iter())
            .filter_map(|h| h.hash)
            .collect()
        };
        assert_eq!(drawn(HintDistribution::Needed), [0, 2, 4].into());
        assert_eq!(drawn(HintDistribution::Everything), [0, 1, 2, 3].into());
        assert_eq!(drawn(HintDistribution::TheWay), [2].into());
    }

    #[test]
    fn the_way_reads_in_round_order() {
        let spots: Vec<Spot> = (0..60)
            .map(|h| Spot {
                hero: true,
                round: Some((h % 7) as u16 + 1),
                ..spot(h, &format!("Area{h}"), "Item_A")
            })
            .collect();
        let (wanted, none) = (BTreeSet::new(), BTreeSet::new());
        let hints = items(&Pick {
            from: HintDistribution::TheWay,
            ..pick(&spots, &wanted, &none)
        });
        let rounds: Vec<u64> = hints.iter().filter_map(|h| h.hash).map(|h| h % 7).collect();
        assert_eq!(rounds.len(), STONES);
        assert!(rounds.is_sorted(), "{rounds:?}");
    }

    #[test]
    fn each_clarity_names_what_it_says() {
        let mut spot = spot(1, "FakeHill", "Item_A");
        assert_eq!(place_of(&spot), "");
        spot.place = "Fake House Back Left".into();
        assert_eq!(place_of(&spot), "Fake House Back Left");
        spot.custom = "KF Fake Chest".into();
        assert_eq!(place_of(&spot), "Fake Chest");
        // With neither, the hint names the area alone.
        let (wanted, none) = (BTreeSet::from(["Item_A"]), BTreeSet::new());
        let at = |spot: Spot| {
            items(&Pick {
                clarity: HintClarity::Place,
                ..pick(&[spot], &wanted, &none)
            })
            .remove(0)
            .place
        };
        let area = "FakeHill".to_owned();
        let name = "Fake Chest".to_owned();
        assert_eq!(
            at(spot.clone()),
            Place::Check {
                area: area.clone(),
                name
            }
        );
        (spot.custom, spot.place) = Default::default();
        assert_eq!(at(spot), Place::Area(area));
    }

    #[test]
    fn a_stone_never_names_its_own_area() {
        let hint = |area: &str| Hint {
            kind: Kind::Item,
            place: Place::Area(area.into()),
            item: Some(ItemName::of("Item_A")),
            hash: None,
        };
        let at = |areas: &[&str]| -> Vec<BTreeSet<String>> {
            areas.iter().map(|a| [(*a).to_owned()].into()).collect()
        };
        let moved = |hints: &[&str], stones: &[BTreeSet<String>]| -> Vec<String> {
            let mut hints: Vec<Hint> = hints.iter().map(|a| hint(a)).collect();
            apart(&mut hints, stones);
            (hints.iter())
                .map(|h| h.place.area().unwrap().to_owned())
                .collect()
        };
        // The nearest stone that mends it, and the rest stay.
        assert_eq!(
            moved(&["A", "B", "C", "D"], &at(&["A", "C", "X", "X"])),
            ["B", "A", "C", "D"]
        );
        // Two of the same area, side by side.
        assert_eq!(
            moved(&["A", "A", "B", "C"], &at(&["A", "A", "X", "X"])),
            ["B", "C", "A", "A"]
        );
        // A stone no map places clashes with nothing.
        assert_eq!(
            moved(&["A", "B"], &[BTreeSet::new(), BTreeSet::new()]),
            ["A", "B"]
        );
        // Nothing else to say: it stays.
        assert_eq!(moved(&["A", "A"], &at(&["A", "X"])), ["A", "A"]);
        // A way stands in the area it leads out of.
        let way = Hint {
            kind: Kind::Door,
            place: Place::Way(super::super::door::tests::way("fake-way", "A")),
            ..hint("A")
        };
        let mut hints = vec![way.clone(), hint("B")];
        apart(&mut hints, &at(&["A", "X"]));
        assert_eq!(hints[1], way);
        // Another world's check stands in no area of this one.
        let words = Hint {
            place: Place::Words("A".into()),
            ..hint("A")
        };
        let mut hints = vec![words.clone(), hint("B")];
        apart(&mut hints, &at(&["A", "X"]));
        assert_eq!(hints[0], words);
    }
}
