//! Bean rides as derive reads them (overworld reach spec, decision 5): the
//! child plants in a soil in his map, and in the adult's the plant there
//! carries Link from the soil to each stop's landing.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::Result;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use super::Segment;
use super::hand::Taken;
use super::reach::{LOOSE_GRAB, REACH_MAX, Shows, skulltula_from};
use super::render::CheckOut;
use super::ride;
use crate::nav::Level;
use crate::nav::graph::Graph;
use crate::nav::limits::{Holder, limits};
use zootr_game::checks;
use zootr_game::known::MapName;
use zootr_game::placed::map_of;
use zootr_game::rails::Rider;
use zootr_game::soils::{self, Soil, nearest};
use zootr_ids::settings::NewGame;
use zootr_logic::damage::breaks::Words;

/// How far out from a stop Link steps off onto a floor, flat, in m.
const STEP_OFF: f32 = 3.0;
/// How far below and above a stop that floor may lie, in m.
const DROP: f32 = 3.0;
const RISE: f32 = 1.0;

/// How far from a stop a check counts as within reach of it, in m.
pub const NEAR: f32 = 6.0;
/// A check placed near a stop.
#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    pub hash: u64,
    pub name: String,
    pub at: [f32; 3],
    pub distance: f32,
}

/// Every check with every shuffle on, as the ledger deals them.
pub fn every_check(romfs: &Romfs) -> Result<Vec<checks::ItemCheck>> {
    let new_game = NewGame::from_settings(&zootr_ids::settings::every_shuffle())?;
    zootr_logic::holders::roster::dealt(romfs, &new_game)
}

/// Each check of `every` placed in `map`: its hash, its name, where it
/// stands.
pub fn checks_in(
    romfs: &Romfs,
    every: &[checks::ItemCheck],
    map: &MapName,
) -> Result<Vec<(u64, String, [f32; 3])>> {
    let placed: HashMap<u64, [f32; 3]> = (zootr_game::placed::placements_in(romfs, map)?
        .into_iter())
    .filter_map(|p| Some((p.hash?, p.pose.at)))
    .collect();
    let mut out: Vec<_> = (every.iter())
        .filter(|c| map_of(&c.file) == map)
        .filter_map(|c| {
            let name = zootr_logic::check_names::of(c.hash).unwrap_or(&c.holder);
            Some((c.hash, name.to_owned(), *placed.get(&c.hash)?))
        })
        .collect();
    out.sort_by_key(|c| c.0);
    out.dedup_by_key(|c| c.0);
    Ok(out)
}

/// The checks of `all` within [`NEAR`] of `at`, nearest first.
pub fn near(all: &[(u64, String, [f32; 3])], at: [f32; 3]) -> Vec<Near> {
    near_by(all, |p| dist(p, at))
}

/// The checks of `all` within [`NEAR`] of the ride's path anywhere along
/// it, nearest first: the leaf carries Link past them between stops.
pub fn passed(all: &[(u64, String, [f32; 3])], ride: &soils::Ride) -> Vec<Near> {
    near_by(all, |p| nearest(&ride.path, p).0)
}

fn near_by(all: &[(u64, String, [f32; 3])], far: impl Fn([f32; 3]) -> f32) -> Vec<Near> {
    let mut out: Vec<Near> = (all.iter())
        .map(|(hash, name, p)| Near {
            hash: *hash,
            name: name.clone(),
            at: *p,
            distance: far(*p),
        })
        .filter(|n| n.distance <= NEAR)
        .collect();
    out.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    out
}

/// Where Link can get off at a stop: the floor nearest it, and the checks
/// within [`NEAR`].
#[derive(Clone, Debug)]
pub struct Landing {
    pub stop: soils::Stop,
    /// The floor point nearest the stop within [`STEP_OFF`], between
    /// [`DROP`] below and [`RISE`] above it.
    pub floor: Option<[f32; 3]>,
    pub checks: Vec<Near>,
}

/// Each stop of `ride`, in `map`, with its floor and the checks near it.
/// `all` holds the map's checks ([`checks_in`]).
pub fn landings(
    romfs: &Romfs,
    game: &Path,
    map: &MapName,
    ride: &soils::Ride,
    all: &[(u64, String, [f32; 3])],
) -> Result<Vec<Landing>> {
    let placed = zootr_game::placed::placements_in(romfs, map)?;
    let walls = crate::nav::mesh::walls(romfs, game, map, &placed)?;
    let solid: Vec<_> = walls.solid.iter().filter(|w| w.ridable).collect();
    let floor = |at: [f32; 3]| {
        let mut best: Option<(f32, [f32; 3])> = None;
        let steps = (STEP_OFF / 0.5) as i32;
        for (dx, dz) in (-steps..=steps).flat_map(|i| (-steps..=steps).map(move |j| (i, j))) {
            let (x, z) = (at[0] + dx as f32 * 0.5, at[2] + dz as f32 * 0.5);
            let flat = (x - at[0]).hypot(z - at[2]);
            if flat > STEP_OFF {
                continue;
            }
            for y in solid.iter().flat_map(|w| w.floors_at(x, z)) {
                let fits = y >= at[1] - DROP && y <= at[1] + RISE;
                if fits && best.is_none_or(|(d, _)| flat < d) {
                    best = Some((flat, [x, y, z]));
                }
            }
        }
        best.map(|b| b.1)
    };
    Ok((ride.stops.iter())
        .map(|s| Landing {
            stop: s.clone(),
            floor: floor(s.anchor.at),
            checks: near(all, s.anchor.at),
        })
        .collect())
}

/// A plant's ride in the adult's map.
pub(super) struct Ride<'s> {
    pub plant: u64,
    pub soil: u64,
    /// Where it leaves from: the soil.
    pub from: [f32; 3],
    pub ride: &'s soils::Ride,
}

/// Where Link gets off a plant's leaf onto floor: the face, the way from
/// the deck to it, and the stop he gets off at. `None` for a leaf that
/// links no stop, read as a lift: a guess.
pub(super) type Off = (usize, Segment, Option<ride::Landing>);

/// Each floor Link gets off `ride`'s leaf onto, and the deck where it
/// slows at each stop: at its stops ([`ride::landings`]), or, for a leaf
/// with none, beside each of its rail's points as a lift.
pub(super) fn offs(
    romfs: &Romfs,
    level: &Level,
    graph: &Graph,
    ride: &Ride,
) -> Result<(Vec<Off>, Vec<[f32; 3]>)> {
    let leaf = level.placed.iter().find(|p| p.hash == Some(ride.plant));
    let Some(leaf) = leaf else {
        return Ok((vec![], vec![]));
    };
    let deck = ride::deck(romfs, leaf)?;
    if let Some(stops) = ride::Leaf::of(ride.ride, deck) {
        let offs = (ride::landings(graph, &stops).into_iter())
            .map(|l| (l.face, (l.leave, l.land), Some(l)))
            .collect();
        return Ok((offs, ride::decks(&stops)));
    }
    let rails = HashMap::from([(ride.ride.rail, ride.ride.path.clone())]);
    let rider = Rider {
        hash: ride.plant,
        name: leaf.name.clone(),
        rails: vec![ride.ride.rail],
    };
    let offs = (ride::rides(graph, &rails, &[(&rider, deck.height)]).into_iter())
        .map(|r| (r.to, (r.leave, r.land), None))
        .collect();
    Ok((offs, vec![]))
}

/// Where a plant's leaf slows, as checks read it: the part of its map
/// its soil stands in, the plant and soil, and a spot of its deck there.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stop {
    pub from: u32,
    pub plant: u64,
    pub soil: u64,
    /// The word for the soil's bean (`Book::bean_in`).
    pub bean: String,
    pub at: [f32; 3],
}

/// The spot of a leaf's deck nearest `at` within `reach`, and how far it
/// is.
pub(super) fn stop_near(stops: &[Stop], at: [f32; 3], reach: f32) -> Option<(Stop, f32)> {
    (stops.iter())
        .map(|s| (s.clone(), dist(s.at, at)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// A holder of `kind` at `at` with no floor of its room in reach (`why`),
/// taken from a bean leaf's deck where it slows within the holder's
/// reach, and the part its soil stands in. Past that, within a stop's
/// reach ([`NEAR`]) of the deck, it stays a guess: a ledge the navmesh
/// leaves out, which Link may step onto.
pub(super) fn taken<'k>(
    stops: &[Stop],
    at: [f32; 3],
    kind: Holder,
    why: &str,
) -> Option<(u32, Taken<'k>)> {
    let word = kind.word();
    let reach = limits().hand(true, kind);
    let within = reach.and_then(|r| stop_near(stops, at, r));
    let guess = within.is_none();
    let (s, d) = within.or_else(|| stop_near(stops, at, NEAR))?;
    let leaf = format!(
        "{d:.1} m from bean plant {}'s leaf where it slows, which grows from soil {}",
        s.plant, s.soil
    );
    let why = match guess {
        false => format!("{why}; {leaf}, within a {word}'s reach"),
        true => format!("{why}; {leaf}, past a {word}'s reach"),
    };
    let taken = Taken {
        on: vec![],
        needs: vec![s.bean],
        why,
        guess,
    };
    Some((s.from, taken))
}

/// What takes a gold skulltula or a loose pickup at `at` from a bean
/// leaf's deck where it slows: the part its soil stands in, what it
/// needs, and why. A skulltula by the weapons whose reach gets there, a
/// pickup within a walk's grab, each from a deck spot that `sees` it
/// ([`sees`]). Whatever its floor offers too: logic takes whichever way
/// is open.
pub(super) fn from_deck(
    stops: &[Stop],
    at: [f32; 3],
    skulltula: bool,
    words: &Words,
    sees: impl Fn([f32; 3]) -> bool,
) -> Option<(u32, String, String)> {
    let seen: Vec<Stop> = stops.iter().filter(|s| sees(s.at)).cloned().collect();
    let (s, d) = stop_near(&seen, at, REACH_MAX)?;
    let bean = &s.bean;
    let leaf = format!(
        "bean plant {}'s leaf where it slows, which grows from soil {}",
        s.plant, s.soil
    );
    if skulltula {
        let reach = skulltula_from(d, &leaf, Shows::Hangs, words);
        return (!reach.guess).then(|| (s.from, format!("{bean} and {}", reach.needs), reach.why));
    }
    (d <= LOOSE_GRAB).then(|| {
        let why = format!("{d:.1} m from {leaf}, within a walk's grab ({LOOSE_GRAB} m)");
        (s.from, bean.clone(), why)
    })
}

/// Whether Link on a deck spot `deck` sees `at`: past every solid wall,
/// and not under water, where a shot from above stops at the surface.
pub(super) fn sees(graph: &Graph, deck: [f32; 3], at: [f32; 3]) -> bool {
    !graph.sunk(at) && graph.sees(deck, at)
}

/// Check `hash` taken from the ride as `(needs, why)`, among the checks
/// `here` of the part its soil stands in: as either way beside one the
/// part already has (a guess if that one is), or alone. Once: derive
/// may meet a check twice.
pub(super) fn take(here: &mut Vec<CheckOut>, hash: u64, (needs, why): (String, String)) {
    let Some(c) = here.iter_mut().find(|c| c.hash == hash) else {
        let guess = false;
        here.push(CheckOut {
            hash,
            needs,
            why,
            guess,
        });
        return;
    };
    if c.needs == needs || c.why.ends_with(&why) {
        return;
    }
    if c.needs != crate::derive::ALWAYS {
        c.needs = format!("({}) or ({needs})", c.needs);
    }
    write!(c.why, "; or from the ride: {why}").unwrap();
}

/// The soils in `map` whose Gold Skulltula bugs pop: each one's bug flag
/// and where it stands, in the child's map, where its Skulltula is.
pub(super) fn bugged<'s>(
    soils: &'s [Soil],
    map: &'s MapName,
) -> impl Iterator<Item = (&'s str, [f32; 3])> + 's {
    (soils.iter())
        .filter(move |s| s.child.map == map)
        .filter_map(|s| Some((s.bugs.as_deref()?, s.child.at)))
}

/// The soils the child plants in `map`, with where each stands. A soil
/// whose plant rides nowhere (Kokiri Forest's copy of the Lost Woods
/// bridge soil) plants nothing logic reads.
pub(super) fn planted<'s>(
    soils: &'s [Soil],
    map: &'s MapName,
) -> impl Iterator<Item = (u64, [f32; 3])> + 's {
    (soils.iter())
        .filter(move |s| s.child.map == map && s.ride.is_some())
        .map(|s| (s.child.hash, s.child.at))
}

/// The rides that leave from `map`'s soils.
pub(super) fn rides<'s>(
    soils: &'s [Soil],
    map: &'s MapName,
) -> impl Iterator<Item = Ride<'s>> + 's {
    (soils.iter())
        .filter(move |s| s.adult.map == map)
        .filter_map(|s| {
            Some(Ride {
                plant: s.plant.hash,
                soil: s.adult.hash,
                from: s.adult.at,
                ride: s.ride.as_ref()?,
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(from: u32, at: [f32; 3]) -> Stop {
        Stop {
            from,
            plant: 7,
            soil: 8,
            bean: "bean:8".into(),
            at,
        }
    }

    /// A ledge chest 3 m from one leaf's deck, 9 m from another's: the
    /// nearer one carries Link to it.
    #[test]
    fn a_check_is_taken_from_the_nearest_deck_within_reach() {
        let stops = [stop(1, [9.0, 0.0, 0.0]), stop(2, [3.0, 0.0, 0.0])];
        let (s, d) = stop_near(&stops, [0.0, 0.0, 0.0], NEAR).unwrap();
        assert_eq!((s.from, d), (2, 3.0));
        assert_eq!(stop_near(&stops[..1], [0.0, 0.0, 0.0], NEAR), None);
    }

    /// A check the ride reaches is taken from the ride: beside a way its
    /// part already has, as either one (still a guess if that way is), and
    /// in a part with none, alone. One its part takes freely stays free.
    #[test]
    fn a_check_the_ride_reaches_is_taken_either_way() {
        let out = |needs: &str| CheckOut {
            hash: 5,
            needs: needs.into(),
            why: "from floor".into(),
            guess: true,
        };
        let deck = || ("bean:8 and bow".to_owned(), "from the leaf".to_owned());
        let mut here = vec![out("longshot")];
        take(&mut here, 5, deck());
        assert_eq!(here.len(), 1);
        assert_eq!(here[0].needs, "(longshot) or (bean:8 and bow)");
        assert_eq!(here[0].why, "from floor; or from the ride: from the leaf");
        assert!(here[0].guess, "its floor's way is still a guess");
        let mut free = vec![out(crate::derive::ALWAYS)];
        take(&mut free, 5, deck());
        assert_eq!(free[0].needs, crate::derive::ALWAYS);
        let mut empty = vec![];
        take(&mut empty, 5, deck());
        assert_eq!(empty[0].needs, "bean:8 and bow");
        assert!(!empty[0].guess);
        // A check derive meets twice is taken from the ride once.
        take(&mut empty, 5, deck());
        take(&mut here, 5, deck());
        assert_eq!(empty[0].needs, "bean:8 and bow");
        assert_eq!(here[0].needs, "(longshot) or (bean:8 and bow)");
    }

    /// A chest within a small chest's reach of the deck is taken from the
    /// ride. One further, still near the stop, stays a guess.
    #[test]
    fn a_chest_beside_the_deck_is_taken_from_the_ride() {
        let reach = limits().hand(true, Holder::SmallChest).unwrap();
        let stops = [stop(2, [0.0, 0.0, 0.0])];
        let at = |d: f32| [d, 0.0, 0.0];
        let (from, near) = taken(&stops, at(reach - 0.1), Holder::SmallChest, "x").unwrap();
        assert_eq!(
            (from, near.needs, near.guess),
            (2, vec!["bean:8".into()], false)
        );
        let (_, far) = taken(&stops, at(reach + 1.0), Holder::SmallChest, "x").unwrap();
        assert!(far.guess);
        assert!(taken(&stops, at(NEAR + 1.0), Holder::SmallChest, "x").is_none());
    }

    /// A gold skulltula is taken from a deck spot that sees it: one 3 m
    /// off behind a wall (or over water it lies under) gives way to one
    /// 6 m off in the open, and with none in sight the ride takes nothing
    /// (Lake Hylia's lab crate, under the lab's pool, 12 m from the leaf).
    #[test]
    fn a_deck_takes_only_the_skulltula_it_sees() {
        let words = super::super::reach::tests::gold_words();
        let stops = [stop(1, [3.0, 0.0, 0.0]), stop(2, [6.0, 0.0, 0.0])];
        let at = [0.0, 0.0, 0.0];
        let open = |s: [f32; 3]| s[0] > 4.0;
        let (from, needs, _) = from_deck(&stops, at, true, &words, open).unwrap();
        assert_eq!(
            (from, needs.as_str()),
            (2, "bean:8 and kill-gold-skulltula-far")
        );
        assert_eq!(from_deck(&stops, at, true, &words, |_| false), None);
    }

    #[test]
    fn the_colossus_ride_lands_on_the_heart_piece_ledge() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
        let soils = soils::soils(&romfs).unwrap();
        let colossus: Vec<&Soil> = (soils.iter())
            .filter(|s| s.area == "DesertColossus")
            .collect();
        let [colossus] = &colossus[..] else {
            panic!("one colossus soil");
        };
        let ride = colossus.ride.as_ref().unwrap();
        let every = every_check(&romfs).unwrap();
        let all = checks_in(&romfs, &every, &colossus.adult.map).unwrap();
        let landings = landings(&romfs, game, &colossus.adult.map, ride, &all).unwrap();
        let ledge = (landings.iter())
            .find(|l| {
                l.checks
                    .iter()
                    .any(|c| c.name == "Colossus Freestanding PoH")
            })
            .unwrap();
        let floor = ledge.floor.expect("a floor by the heart piece's stop");
        let heart = ledge
            .checks
            .iter()
            .find(|c| c.name == "Colossus Freestanding PoH")
            .unwrap();
        assert!(
            (floor[1] - heart.at[1]).abs() < 1.5,
            "{floor:?} {:?}",
            heart.at
        );
    }

    /// The colossus's ride passes the ledge with its heart piece, and the
    /// lost woods' ride by the theater ends by its Gold Skulltula: both
    /// references hold each bean-only.
    #[test]
    fn the_rides_reach_the_checks_both_references_hold_bean_only() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let soils = soils::soils(&romfs).unwrap();
        assert_eq!(soils.len(), zootr_content::beans::SOILS);
        let every = every_check(&romfs).unwrap();
        let reaches = |area: &str, check: &str| {
            let rides: Vec<_> = (soils.iter().filter(|s| s.area == area))
                .filter_map(|s| s.ride.as_ref().map(|r| (s, r)))
                .collect();
            rides.iter().any(|(s, ride)| {
                let all = checks_in(&romfs, &every, &s.adult.map).unwrap();
                (ride.stops.iter())
                    .any(|stop| near(&all, stop.anchor.at).iter().any(|n| n.name == check))
            })
        };
        assert!(reaches("DesertColossus", "Colossus Freestanding PoH"));
        assert!(reaches("LostWood", "LW GS Above Theater"));
    }
}
