//! Each soft soil's bean ride, traced from the maps. A soil stands in both
//! age maps as one placement. The child plants in it; the plant beside it
//! (the bean hole) appears for the adult once its soil's member of the
//! planted Struct is set, and the leaf it holds carries Link along its
//! rail, slowing at each destination anchor it links: the stops.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::{Byml, Romfs};

use crate::checks::{self, GYAML, actors, bancs, hash_of, is_child, str_field, vec3};
use crate::known::{actor, field};
use crate::per_dump::PerDump;
use crate::rails::{Rail, rails_from};
use crate::settings::NewGame;
use crate::warp::map_of;
use crate::world::{Presence, presence_of};

/// A placement: the map it's in, its hash, its actor and where it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub map: String,
    pub hash: u64,
    pub actor: String,
    pub at: [f32; 3],
}

/// A soil and the ride its bean grows.
#[derive(Clone, Debug)]
pub struct Soil {
    /// The Banc folder both maps sit in.
    pub area: String,
    /// The soil the child plants in, in each age's map: one placement,
    /// the same hash in both.
    pub child: Placed,
    pub adult: Placed,
    /// The plant that grows there, in the adult map.
    pub plant: Placed,
    /// The soil whose planted member the plant reads, by its `Plant`
    /// link. `None`: the plant links no soil and stands on this one's
    /// spot, and nothing the bean sets raises it: a copy of another map's
    /// soil, for show.
    pub planted: Option<u64>,
    /// The flag the plant exists by: the adult's.
    pub presence: Option<Presence>,
    pub ride: Option<Ride>,
}

/// The path the leaf carries Link along, in the adult map.
#[derive(Clone, Debug)]
pub struct Ride {
    pub rail: u64,
    pub path: Rail,
    /// Its length in m, back to the start if it loops.
    pub length: f32,
    /// The anchors it slows at, in order along the path.
    pub stops: Vec<Stop>,
    /// What else the plant links: areas, by now.
    pub others: Vec<Placed>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub anchor: Placed,
    /// How far along the path it lies, in m.
    pub along: f32,
}

/// Every soil, by area and hash. Kept per dump: each area's derive asks.
pub fn soils(romfs: &Romfs) -> Result<Vec<Soil>> {
    static KEPT: PerDump<Vec<Soil>> = PerDump::new();
    KEPT.get(romfs, || read_soils(romfs))
}

fn read_soils(romfs: &Romfs) -> Result<Vec<Soil>> {
    let mut soils: BTreeMap<u64, (String, Option<Placed>, Option<Placed>)> = BTreeMap::new();
    let mut plants = vec![];
    for (rel, doc) in bancs(romfs)? {
        let doc = doc?;
        let all = actors(&doc.root)?;
        let by_hash: HashMap<u64, &Byml> =
            all.iter().filter_map(|a| Some((hash_of(a)?, a))).collect();
        let map = map_of(&rel);
        for a in all {
            let name = str_field(a, GYAML).unwrap_or_default();
            if [actor::OBJ_SMALL_FARM_A_01, actor::OBJ_SMALL_FARM_A_02]
                .iter()
                .any(|s| s.get() == name)
            {
                let soil = placed(map, a)?;
                let ages = soils.entry(soil.hash).or_default();
                ages.0 = checks::area_of(&rel).to_owned();
                match is_child(&rel) {
                    true => ages.1 = Some(soil),
                    false => ages.2 = Some(soil),
                }
            } else if actor::OBJ_SMALL_FARM_A_03.get() == name && !is_child(&rel) {
                plants.push(plant(&rel, &doc.root, a, &by_hash)?);
            }
        }
    }
    let mut out = vec![];
    for (hash, (area, child, adult)) in soils {
        let (Some(child), Some(adult)) = (child, adult) else {
            anyhow::bail!("soil {hash} isn't in both age maps");
        };
        let at = adult.at;
        let found = (plants.iter())
            .position(|p| p.1 == Some(hash))
            .or_else(|| plants.iter().position(|p| p.1.is_none() && p.0.at == at));
        let (plant, planted, presence, ride) =
            plants.swap_remove(found.with_context(|| format!("soil {hash} grows no plant"))?);
        out.push(Soil {
            area,
            child,
            adult,
            plant,
            planted,
            presence,
            ride,
        });
    }
    anyhow::ensure!(
        plants.is_empty(),
        "{} plants grow from no soil",
        plants.len()
    );
    out.sort_by(|a, b| (&a.area, a.adult.hash).cmp(&(&b.area, b.adult.hash)));
    Ok(out)
}

fn placed(map: &str, a: &Byml) -> Result<Placed> {
    Ok(Placed {
        map: map.to_owned(),
        hash: hash_of(a).context("placement without Hash")?,
        actor: str_field(a, GYAML).unwrap_or_default().to_owned(),
        at: vec3(a, checks::TRANSLATE).unwrap_or_default(),
    })
}

type Plant = (Placed, Option<u64>, Option<Presence>, Option<Ride>);

/// The plant `a` in Banc file `rel`: itself, the soil it links, its
/// presence and its ride.
fn plant(rel: &str, root: &Byml, a: &Byml, by_hash: &HashMap<u64, &Byml>) -> Result<Plant> {
    let map = map_of(rel);
    let me = placed(map, a)?;
    let named = links(a, "Links");
    let soil = (named.iter())
        .find(|(n, _)| field::PLANT.get() == n)
        .map(|l| l.1);
    let ride = match &links(a, "Rails")[..] {
        [] => None,
        [(_, rail)] => {
            let rails: HashMap<u64, Rail> = (rails_from(root)?.into_iter())
                .filter_map(|(h, r)| Some((h?, r)))
                .collect();
            let path = rails
                .get(rail)
                .with_context(|| format!("no rail {rail} in {rel}"))?;
            let (mut stops, mut others) = (vec![], vec![]);
            for (_, dst) in named.iter().filter(|(n, _)| field::REFERENCE.get() == n) {
                let to = by_hash
                    .get(dst)
                    .with_context(|| format!("no {dst} in {rel}"))?;
                let to = placed(map, to)?;
                match field::DESTINATION_ANCHOR.get() == to.actor {
                    true => stops.push(Stop {
                        along: along(path, to.at),
                        anchor: to,
                    }),
                    false => others.push(to),
                }
            }
            stops.sort_by(|a, b| a.along.total_cmp(&b.along));
            Some(Ride {
                rail: *rail,
                length: length(path),
                path: path.clone(),
                stops,
                others,
            })
        }
        more => anyhow::bail!("plant {} rides {} rails", me.hash, more.len()),
    };
    Ok((me, soil, presence_of(a), ride))
}

/// `a`'s links in list `key` (`Links`, `Rails`): each one's name and the
/// placement or rail it names.
fn links(a: &Byml, key: &str) -> Vec<(String, u64)> {
    let list = a.as_map().ok().and_then(|m| m.get(key));
    let list = list.and_then(|l| l.as_array().ok()).map_or(&[][..], |l| l);
    (list.iter())
        .filter_map(|l| {
            let dst = l.as_map().ok()?.get("Dst")?.as_int::<u64>().ok()?;
            Some((str_field(l, "Name").unwrap_or_default().to_owned(), dst))
        })
        .collect()
}

/// `path`'s legs in order, the closing one too if it loops.
fn legs(path: &Rail) -> impl Iterator<Item = ([f32; 3], [f32; 3])> + '_ {
    let close = (path.closed && path.points.len() > 1)
        .then(|| (*path.points.last().unwrap(), path.points[0]));
    path.points.windows(2).map(|w| (w[0], w[1])).chain(close)
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn length(path: &Rail) -> f32 {
    legs(path).map(|(a, b)| dist(a, b)).sum()
}

/// How far along `path` the point nearest `at` lies, in m.
fn along(path: &Rail, at: [f32; 3]) -> f32 {
    nearest(path, at).1
}

/// How far `at` lies from `path`, and how far along it the nearest point
/// lies, in m.
fn nearest(path: &Rail, at: [f32; 3]) -> (f32, f32) {
    let (mut walked, mut best) = (0.0, (f32::MAX, 0.0));
    for (a, b) in legs(path) {
        let leg = dist(a, b);
        let t = match leg > 0.0 {
            true => ((0..3).map(|i| (at[i] - a[i]) * (b[i] - a[i])).sum::<f32>() / (leg * leg))
                .clamp(0.0, 1.0),
            false => 0.0,
        };
        let near: [f32; 3] = std::array::from_fn(|i| a[i] + t * (b[i] - a[i]));
        let d = dist(near, at);
        if d < best.0 {
            best = (d, walked + t * leg);
        }
        walked += leg;
    }
    best
}

/// How far from a stop a check counts as within reach of it, in m.
pub const NEAR: f32 = 6.0;
/// How far out from a stop Link steps off onto a floor, flat, in m.
const STEP_OFF: f32 = 3.0;
/// How far below and above a stop that floor may lie, in m.
const DROP: f32 = 3.0;
const RISE: f32 = 1.0;

/// Where Link can get off at a stop: the floor nearest it, and the checks
/// within [`NEAR`].
#[derive(Clone, Debug)]
pub struct Landing {
    pub stop: Stop,
    /// The floor point nearest the stop within [`STEP_OFF`], between
    /// [`DROP`] below and [`RISE`] above it.
    pub floor: Option<[f32; 3]>,
    pub checks: Vec<Near>,
}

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
    let new_game = NewGame::from_settings(&crate::ledger::every_shuffle(), &[])?;
    checks::dealt(romfs, &new_game)
}

/// Each check of `every` placed in `map`: its hash, its name, where it
/// stands.
pub fn checks_in(
    romfs: &Romfs,
    every: &[checks::ItemCheck],
    map: &str,
) -> Result<Vec<(u64, String, [f32; 3])>> {
    let placed: HashMap<u64, [f32; 3]> = (crate::warp::placements_in(romfs, map)?.into_iter())
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect();
    let mut out: Vec<_> = (every.iter())
        .filter(|c| map_of(&c.file) == map)
        .filter_map(|c| {
            let name = crate::check_names::of(c.hash).unwrap_or(&c.holder);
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
pub fn passed(all: &[(u64, String, [f32; 3])], ride: &Ride) -> Vec<Near> {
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

/// Each stop of `ride`, in `map`, with its floor and the checks near it.
/// `all` holds the map's checks ([`checks_in`]).
pub fn landings(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    ride: &Ride,
    all: &[(u64, String, [f32; 3])],
) -> Result<Vec<Landing>> {
    let placed = crate::warp::placements_in(romfs, map)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    fn rail(closed: bool, points: &[[f32; 3]]) -> Rail {
        Rail {
            closed,
            points: points.to_vec(),
        }
    }

    #[test]
    fn a_loop_measures_its_way_back_and_places_a_point_along_it() {
        let square = rail(
            true,
            &[
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 0.0, 4.0],
                [0.0, 0.0, 4.0],
            ],
        );
        assert_eq!(length(&square), 16.0);
        assert_eq!(along(&square, [4.5, 1.0, 2.0]), 6.0);
        assert_eq!(along(&square, [-0.5, 0.0, 2.0]), 14.0);
        assert_eq!(nearest(&square, [2.0, 3.0, -4.0]), (5.0, 2.0));
        let line = rail(false, &square.points);
        assert_eq!(length(&line), 12.0);
    }

    fn by_area<'a>(soils: &'a [Soil], area: &str) -> Vec<&'a Soil> {
        soils.iter().filter(|s| s.area == area).collect()
    }

    /// The colossus's ride passes the ledge with its heart piece, and the
    /// lost woods' ride by the theater ends by its Gold Skulltula: both
    /// references hold each bean-only.
    #[test]
    fn eleven_soils_each_in_both_age_maps_and_their_rides() {
        let Some(romfs) = dev_dump() else { return };
        let soils = soils(&romfs).unwrap();
        assert_eq!(soils.len(), crate::beans::SOILS);
        for s in &soils {
            assert_eq!((s.child.hash, s.child.at), (s.adult.hash, s.adult.at));
            assert!(s.child.map.ends_with("_Child"), "{}", s.child.map);
            assert!(s.adult.map.ends_with("_Adult"), "{}", s.adult.map);
            assert_eq!(s.plant.map, s.adult.map);
        }
        // The one rideless soil: Kokiri Forest's map's copy of the Lost
        // Woods bridge soil, seen across the border with a sprout on it. Its
        // plant links no soil and rides no rail; the ride is the Lost Woods
        // map's.
        let rideless: Vec<_> = soils.iter().filter(|s| s.ride.is_none()).collect();
        let [sprout] = &rideless[..] else {
            panic!("{} rideless soils", rideless.len());
        };
        assert_eq!(
            (sprout.area.as_str(), sprout.planted),
            ("KokiriForest", None)
        );
        for s in soils.iter().filter(|s| s.ride.is_some()) {
            let ride = s.ride.as_ref().unwrap();
            assert!(
                !ride.stops.is_empty(),
                "{} {} has no stop",
                s.area,
                s.adult.hash
            );
            assert_eq!(s.planted, Some(s.adult.hash));
            let adult = Presence {
                flag: crate::known::flag::SEQUENCE_IS_CHILDHOOD.get().to_owned(),
                negated: true,
            };
            assert_eq!(s.presence.as_ref(), Some(&adult));
        }

        let every = every_check(&romfs).unwrap();
        let reaches = |area: &str, check: &str| {
            let rides: Vec<_> = by_area(&soils, area)
                .into_iter()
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

    #[test]
    fn the_colossus_ride_lands_on_the_heart_piece_ledge() {
        let Some(romfs) = dev_dump() else { return };
        let game = Path::new(crate::game::DEV_DUMP);
        let soils = soils(&romfs).unwrap();
        let [colossus] = &by_area(&soils, "DesertColossus")[..] else {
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
}
