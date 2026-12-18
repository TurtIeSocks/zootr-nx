//! Where Link stands to use each hookshot target (derive from rooms, step
//! 6, its first part): the floor from which his hand is within a weapon's
//! reach of the target and sees it, as derive's pulls test it. The floor
//! is cut along each weapon's sphere, so the floor in reach follows it
//! rather than whole faces. Nothing here says what a pull is worth: that
//! is step 7. A target is any placement with a face the tip sticks in (a
//! target, a chest, a scarecrow), enemies aside, or Pierre.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::Result;
use ounce_formats::{NavMesh, Romfs, murmur3};
use serde::Serialize;

use super::objects::{Kind, kind_of};
use super::outlines::rings;
use super::zones::{Floor, Zone, members};
use crate::known::actor;
use crate::nav::graph::{HAND, dist};
use crate::nav::limits::limits;
use crate::nav::{hook, lens, refine};
use crate::rules::Book;
use crate::rules::kinds::Kind as Derived;
use crate::shape::{cached, center, hook_faces, spread};
use crate::warp::placements_in;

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

/// `map`'s hookshot targets, each with the floor in each weapon's reach,
/// and its floor zones, which `lands` and `zones` index.
pub fn hooks(romfs: &Romfs, game: &Path, map: &str) -> Result<(Vec<Hook>, Vec<Zone>)> {
    let floor = Floor::of(romfs, game, map)?;
    let graph = floor.level.graph();
    let book = Book::load()?;
    let derived: HashMap<u32, &Derived> = book.kinds.iter().map(|k| (k.hash, k)).collect();
    let ranges = [
        ("hookshot", limits().hook(false)),
        ("longshot", limits().hook(true)),
    ];
    let longest = ranges[1].1;
    // An area's targets may leave Link hanging over a drop, as derive's.
    let drop = floor.rooms.is_none();
    let placed = placements_in(romfs, map)?;
    let mut bodies = HashMap::new();
    let mut out = vec![];
    for p in &placed {
        let kind = derived.get(&murmur3(p.name.as_bytes())).copied();
        // An enemy's collision may stick the tip, but the hook hurts it
        // rather than pulling Link. Pierre waits on each marker until the
        // song calls him: the marker stands for him.
        let called = p.name == **actor::NPC_PIERRE_CALL_OCARINA;
        if called || matches!(kind_of(&p.name, kind), None | Some(Kind::Enemy)) {
            continue;
        }
        let pierre = kind.is_some_and(|k| k.needs == hook::PIERRE);
        let (at, body) = hook::aim(p, pierre);
        let faces = cached(&mut bodies, body, || hook_faces(romfs, body))?;
        // A target is whatever the tip sticks in, whatever its name: a
        // chest, a scarecrow, a floating platform. The pillar, post, mount
        // or wall niche a target is fixed to goes by a target's name but
        // sticks nothing: the target on it is a placement of its own.
        if faces.is_empty() && !pierre {
            continue;
        }
        // Aimed at its sticky shapes' center: a chest stands on its origin.
        let at = match pierre {
            true => at,
            false => center(faces, &p.pose).unwrap_or(at),
        };
        let spread = spread(faces, &p.pose, at);
        let hand = |q: [f32; 3]| [q[0], q[1] + HAND, q[2]];
        let far = |q: [f32; 3]| hook::far(faces, &p.pose, at, hand(q));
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
        let reach = (ranges.iter().zip(within))
            .map(|(&(weapon, range), faces)| {
                let mut by_floor: BTreeMap<Option<String>, Vec<usize>> = BTreeMap::new();
                for &f in &faces {
                    let shown = floor.zones[zone_of(f)].floor.clone();
                    by_floor.entry(shown).or_default().push(f);
                }
                Reach {
                    weapon,
                    range,
                    zones: faces.iter().map(|&f| zone_of(f)).collect::<BTreeSet<_>>(),
                    parts: (by_floor.into_iter())
                        .map(|(shown, faces)| Part {
                            floor: shown,
                            rings: rings(&mesh, &members(mesh.faces.len(), &faces), &faces),
                        })
                        .collect(),
                }
            })
            .collect();
        out.push(Hook {
            name: p.name.clone(),
            hash: p.hash.map(|h| h.to_string()),
            label: p.label.clone(),
            at,
            floor: (floor.rooms.as_ref()).map(|l| l.heights.at(at[1])),
            lands: graph.pull_land(at, drop).and_then(|s| floor.zone[s.face]),
            reach,
        });
    }
    Ok((out, floor.zones))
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
    use super::*;
    use crate::known::{actor, map};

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
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let (hooks, zones) = hooks(&romfs, game, map::SACRED_FOREST_MEADOW_ADULT.get()).unwrap();
        let hook = |hash: &str| (hooks.iter()).find(|h| h.hash.as_deref() == Some(hash));
        let plain = hook("13524664132418240791").expect("the meadow's plain target");
        let pierre = hook("10439607860043865459").expect("Pierre's marker");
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

    /// A chest sticks the tip, by its collision's hulls, whatever its name
    /// says. Pierre, placed on his marker until the song calls him, is the
    /// marker's target, not a second one.
    #[test]
    fn a_chest_is_a_target_and_pierre_is_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let (hooks, _) = hooks(&romfs, game, map::SACRED_FOREST_MEADOW_ADULT.get()).unwrap();
        let chest = (hooks.iter())
            .find(|h| h.hash.as_deref() == Some("1764383515296652106"))
            .expect("the meadow's chest");
        assert_eq!(chest.name, actor::OBJ_T_BOX_A_01.get());
        assert!(!chest.reach[0].zones.is_empty(), "no Hookshot to the chest");
        let at = |name: &crate::known::Name| hooks.iter().filter(|h| h.name == name.get()).count();
        assert_eq!(at(actor::NPC_PIERRE_CALL_OCARINA), 0);
        assert_eq!(at(actor::OBJ_SCARECROW_MARKER_B_00), 1);
    }

    /// The Water Temple's target pillars go by a target's name but stick
    /// nothing: the targets on them do, one on each.
    #[test]
    fn a_pillar_is_no_target_but_the_target_on_it_is() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let (hooks, _) = super::hooks(&romfs, game, map::WATER_TEMPLE.get()).unwrap();
        let count =
            |name: &crate::known::Name| hooks.iter().filter(|h| h.name == name.get()).count();
        assert_eq!(count(actor::OBJ_WATER_TEMPLE_HOOK_SHOT_TARGET_A_02), 0);
        assert_eq!(count(actor::OBJ_WATER_TEMPLE_HOOK_SHOT_TARGET_C_01), 12);
    }
}
