//! Where Link stands to use each hookshot target (derive from rooms, step
//! 6, its first part): the floor from which his hand is within a weapon's
//! reach of the target and sees it, as derive's pulls test it. The floor
//! is cut along each weapon's sphere, so the floor in reach follows it
//! rather than whole faces. Nothing here says what a pull is worth: that
//! is step 7. A target is any placement with a face the tip sticks in (a
//! target, a chest, a scarecrow), enemies aside, or Pierre.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use oot_api::Ability;
use ounce_formats::vec3::dist;
use ounce_formats::{NavMesh, par_map};
use ounce_romfs::Romfs;
use serde::Serialize;

use super::ground::{aimed, comes_back};
use super::outlines::rings;
use super::zones::{Floor, Zone, which};
use crate::derive::rooms::beans::checks_in;
use crate::nav::graph::{Graph, HAND};
use crate::nav::limits::limits;
use crate::nav::{hook, lens, refine};
use zootr_game::checks::ItemCheck;
use zootr_game::known::MapName;
use zootr_game::placed::Map;
use zootr_logic::rules::Book;
use zootr_logic::shape::spread;

/// A hookshot target and the floor Link can use it from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hook {
    pub name: String,
    /// Its placement's hash, as text: past what JSON keeps exact.
    pub hash: Option<String>,
    pub label: Option<String>,
    /// Where a pull is aimed: Pierre's body over his marker.
    pub at: [f32; 3],
    /// The dungeon floor it draws on, none on an area's map.
    pub floor: Option<String>,
    /// The zone its pull lands Link in, none where no floor is under it.
    pub lands: Option<usize>,
    /// The Hookshot's, then the Longshot's.
    pub reach: Vec<Reach>,
}

/// The floor one weapon reaches a target from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reach {
    pub weapon: &'static str,
    /// How far from the hand its tip sticks, in m.
    pub range: f32,
    /// The zones that floor lies in.
    pub zones: BTreeSet<usize>,
    /// Its outline on each dungeon floor its zones draw on.
    pub parts: Vec<Part>,
}

/// The floor in a weapon's reach on one dungeon floor.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    /// The dungeon floor, none on an area's map.
    pub floor: Option<String>,
    /// Rings of `[x, z]` points, drawn even-odd.
    pub rings: Vec<Vec<[f32; 2]>>,
}

/// A weapon and how far from the hand it gets, the shorter first.
type Ranges = [(Ability, f32); 2];

/// `map`'s hookshot targets, each with the floor in each weapon's reach,
/// and its floor zones, which `lands` and `zones` index.
pub fn hooks(romfs: &Romfs, map: &MapName) -> Result<(Vec<Hook>, Vec<Zone>)> {
    let floor = Floor::of(romfs, map)?;
    let graph = floor.level.graph();
    let book = Book::load()?;
    let ranges = [
        (Ability::Hookshot, limits().hook(false)),
        (Ability::Longshot, limits().hook(true)),
    ];
    // An area's targets may leave Link hanging over a drop, as derive's.
    let drop = floor.rooms.is_none();
    let placed = Map::open(romfs, map)?.placements();
    let mut out = vec![];
    for t in hook::targets(romfs, &placed, hook::pierre(&book))? {
        let (p, at, faces) = (t.placement, t.at, &t.faces[..]);
        let far = |hand: [f32; 3]| hook::far(faces, &p.pose, at, hand);
        out.push(Hook {
            name: p.name.clone(),
            hash: p.hash.map(|h| h.to_string()),
            label: p.label.clone(),
            at,
            floor: (floor.rooms.as_ref()).map(|l| l.heights.at(at[1])),
            lands: graph.pull_land(at, drop).and_then(|s| floor.zone[s.face]),
            reach: reach(&floor, &graph, &ranges, at, spread(faces, &p.pose, at), far),
        });
    }
    Ok((out, floor.zones))
}

/// Those of the checks `every` that come back on a hook or the Boomerang on
/// `map` (fetched checks spec), each as a target that lands Link nowhere, with
/// the floor either weapon fetches it from, then the Longshot's, as far as
/// logic counts on.
pub fn pickups(romfs: &Romfs, map: &MapName, every: &[ItemCheck]) -> Result<Vec<Hook>> {
    let floor = Floor::of(romfs, map)?;
    let graph = floor.level.graph();
    let limits = limits();
    let ranges = [
        (Ability::Fetch, limits.range.hookshot.value * limits.margin),
        (
            Ability::Longshot,
            limits.range.longshot.value * limits.margin,
        ),
    ];
    let every: Vec<ItemCheck> = every.iter().filter(|c| comes_back(c)).cloned().collect();
    let checks = checks_in(&Map::open(romfs, map)?, &every);
    Ok(par_map(&checks, |(hash, name, root)| {
        let at = aimed(*root);
        Hook {
            name: name.clone(),
            hash: Some(hash.to_string()),
            label: None,
            at,
            floor: (floor.rooms.as_ref()).map(|l| l.heights.at(at[1])),
            lands: None,
            reach: reach(&floor, &graph, &ranges, at, 0.0, |hand| dist(hand, at)),
        }
    }))
}

/// The floor each weapon of `ranges` gets to what's at `at` from, which `far`
/// says how far from a hand is: `spread` m nearer than `at` at most.
fn reach(
    floor: &Floor,
    graph: &Graph,
    ranges: &Ranges,
    at: [f32; 3],
    spread: f32,
    far: impl Fn([f32; 3]) -> f32,
) -> Vec<Reach> {
    let longest = ranges[1].1;
    let hand = |q: [f32; 3]| [q[0], q[1] + HAND, q[2]];
    let far = |q: [f32; 3]| far(hand(q));
    // Out of every reach for sure, by the plain distance alone.
    let beyond = |q: [f32; 3]| dist(hand(q), at) - spread > longest;
    let cut = |corners: &[[f32; 3]]| {
        if corners.iter().all(|&q| beyond(q)) {
            return false;
        }
        let d: Vec<f32> = corners.iter().map(|&q| far(q)).collect();
        (ranges.iter()).any(|(_, r)| d.iter().any(|x| x <= r) && d.iter().any(|x| x > r))
    };
    let (mesh, from) = refine::refined(&floor.level.mesh, cut, lens::FINE);
    let mut within: Vec<Vec<usize>> = vec![vec![]; ranges.len()];
    for (f, &was) in from.iter().enumerate() {
        if floor.zone[was].is_none() {
            continue;
        }
        let c = middle(&mesh, f);
        if beyond(c) {
            continue;
        }
        let d = far(c);
        if d > longest || !graph.sees(c, at) {
            continue;
        }
        for (i, (_, r)) in ranges.iter().enumerate() {
            if d <= *r {
                within[i].push(f);
            }
        }
    }
    let zone_of = |f: usize| floor.zone[from[f]].expect("only zone faces are kept");
    (ranges.iter().zip(within))
        .map(|(&(weapon, range), faces)| {
            let mut by_floor: BTreeMap<Option<String>, Vec<usize>> = BTreeMap::new();
            for &f in &faces {
                let shown = floor.zones[zone_of(f)].floor.clone();
                by_floor.entry(shown).or_default().push(f);
            }
            let part = which(mesh.faces.len(), by_floor.values());
            Reach {
                weapon: weapon.word(),
                range,
                zones: faces.iter().map(|&f| zone_of(f)).collect::<BTreeSet<_>>(),
                parts: (by_floor.into_iter())
                    .map(|(shown, faces)| Part {
                        floor: shown,
                        rings: rings(&mesh, &part, &faces),
                    })
                    .collect(),
            }
        })
        .collect()
}

/// Face `f`'s middle: the mean of its corners.
fn middle(mesh: &NavMesh, f: usize) -> [f32; 3] {
    let ring = mesh.ring(f);
    let n = ring.len() as f32;
    let sum = (ring.iter()).fold([0.0; 3], |s, e| {
        let v = mesh.vertices[e.a];
        [s[0] + v[0], s[1] + v[1], s[2] + v[2]]
    });
    sum.map(|x| x / n)
}

#[cfg(test)]
mod tests {
    use oot_api::{Check, Placement};

    use super::*;
    use zootr_game::known::map;

    /// The Longshot's floor for the Piece of Heart near Zora's Domain takes in
    /// the ledge it was played from (2026-12-28), and no weapon else gets that
    /// far.
    #[test]
    fn the_near_domain_heart_is_the_longshots() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut every = crate::derive::rooms::beans::every_check(&romfs).unwrap();
        every.retain(|c| c.hash == Check::ZRNearDomainFreestandingPoH.hash());
        let found = pickups(&romfs, map::ZORA_RIVER_CHILD, &every).unwrap();
        let [heart] = &found[..] else {
            panic!("{} pickups", found.len());
        };
        let words: Vec<&str> = heart.reach.iter().map(|r| r.weapon).collect();
        assert_eq!(words, ["fetch", "longshot"]);
        assert!(heart.reach[1].zones.len() > heart.reach[0].zones.len());
    }

    /// Whether `p` lies in the floor `rings` outline, even-odd: a hole's
    /// ring takes it back out.
    fn within(rings: &[Vec<[f32; 2]>], p: [f32; 2]) -> bool {
        let mut odd = false;
        for r in rings {
            for (i, &a) in r.iter().enumerate() {
                let b = r[(i + 1) % r.len()];
                let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < x {
                    odd = !odd;
                }
            }
        }
        odd
    }

    /// The meadow's plain target and Pierre: the Hookshot's floor ends
    /// within a metre of where derive's tuning test measured its reach
    /// (`derive::rooms::tuning`), and the Longshot's runs on past it. Each
    /// target lands on a zone.
    #[test]
    fn the_meadow_s_reach_ends_where_derive_measured() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let (hooks, zones) = hooks(&romfs, map::SACRED_FOREST_MEADOW_ADULT).unwrap();
        let hook = |at: Placement| {
            let id = at.hash().to_string();
            (hooks.iter()).find(|h| h.hash.as_deref() == Some(&*id))
        };
        let plain = hook(oot_api::Placement::SFMHookshotTarget).expect("the meadow's plain target");
        let pierre = hook(oot_api::Placement::SFMPierreMarker).expect("Pierre's marker");
        // A spot within a metre of the measured one, then one 3 m farther.
        for (h, near, far) in [
            (plain, [-6.7, -106.4], [-6.7, -102.4]),
            (pierre, [-8.9, 58.7], [-8.9, 61.7]),
        ] {
            let rings = |r: &Reach| -> Vec<Vec<[f32; 2]>> {
                (r.parts.iter()).flat_map(|p| p.rings.clone()).collect()
            };
            let [hookshot, longshot] = [&rings(&h.reach[0]), &rings(&h.reach[1])];
            assert!(
                within(hookshot, near),
                "{}: no Hookshot from {near:?}",
                h.name
            );
            assert!(
                !within(hookshot, far),
                "{}: the Hookshot from {far:?}",
                h.name
            );
            assert!(
                within(longshot, far),
                "{}: no Longshot from {far:?}",
                h.name
            );
            assert!(
                h.lands.is_some_and(|z| z < zones.len()),
                "{} lands nowhere",
                h.name
            );
        }
    }

    /// The Hookshot reaches the meadow's chest, a target by its collision.
    #[test]
    fn the_hookshot_reaches_a_chest() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let (hooks, _) = hooks(&romfs, map::SACRED_FOREST_MEADOW_ADULT).unwrap();
        let id = Check::SFMNearFTGrottoChest.hash().to_string();
        let chest = (hooks.iter())
            .find(|h| h.hash.as_deref() == Some(&*id))
            .expect("the meadow's chest");
        assert!(!chest.reach[0].zones.is_empty(), "no Hookshot to the chest");
    }
}
