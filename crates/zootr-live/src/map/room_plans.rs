//! Room plans (room plans spec): the rooms inside an area's map that its
//! picture doesn't show, each drawn as a plan of its own ([`super::sketch`])
//! with its badge on the area's picture. Every grotto is one, every room
//! past the picture's edge that derive walked a check out of, and every
//! Great Fairy's fountain inside it derive found a check in
//! ([`super::past`], [`super::fountains`]). Their names are
//! [`super::room_names`]'.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;

use super::art::Area;
use super::plan::Plan;
use super::regions::Regions;
use crate::rules::rooms::UNDER;

/// How far a spot on a room's floor may stand off the navmesh, in m: the
/// Master Sword's pedestal stands it 8 m over the floor.
const ONTO_MESH: f32 = 10.0;
/// How far over a face a spot may stand and still be on it, in m.
const OVER: f32 = 1.5;
/// How near two grottos' mouths stand to be one place, either age's, in m.
const SAME_MOUTH: f32 = 1.0;

/// How far apart `a` and `b` stand, seen from above.
pub(super) fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A room plan's room, before it's drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// Its area's name, which its pins name (`Pin::room`).
    pub id: String,
    /// The map holding it, drawn.
    pub map: String,
    /// Where its badge stands on its map.
    pub door: [f32; 3],
    /// Spots on its floor: what picks its faces.
    pub on: Vec<[f32; 3]>,
    /// Which of its map's faces it may take.
    pub keep: Keep,
    /// The checks in it, for its name.
    pub checks: Vec<u64>,
}

/// Which faces a room may take: those wholly under a height (a grotto's,
/// [`UNDER`] below its mouth), those whose middle lies outside a frame
/// (a room past its host's picture), or those whose middle lies among the
/// pieces of the Great Fairy's fountain a check stands in, no farther
/// from it than its door (a fountain inside its host's picture).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keep {
    Under(f32),
    Outside([f32; 4]),
    Fountain { at: [f32; 3], door: [f32; 3] },
}

impl Keep {
    /// Whether it takes `face`: `pieces` are its fountain's.
    fn keeps(self, plan: &Plan, pieces: &[[f32; 3]], face: usize) -> bool {
        let c = plan.centers[face];
        match self {
            Keep::Under(y) => (plan.faces[face].ring.iter())
                .map(|&v| plan.vertices[v][1])
                .all(|h| h < y),
            Keep::Outside(frame) => !inside(frame, c),
            Keep::Fountain { at, door } => super::fountains::holds(pieces, at, door, c),
        }
    }
}

/// What stands in a grotto, by the grotto's id: a check, by its hash, or
/// a gossip stone.
pub struct Held<'a> {
    pub room: &'a str,
    pub at: [f32; 3],
    pub check: Option<u64>,
}

/// Every room plan's room: each grotto's, and each room past its picture's
/// edge. A grotto's floor is where Link lands in it and where each check
/// and stone `held` in it stands. Its checks, for its name, are those of
/// every grotto at its mouth, either age's. A room whose map no area
/// frames at its door is left out.
pub fn rooms(
    areas: &[Area],
    regions: &HashMap<String, Regions>,
    held: &[Held],
) -> Result<Vec<Room>> {
    let grottos = super::grottos::grottos()?;
    let mut out: Vec<Room> = (grottos.pins.iter())
        .filter(|g| host(areas, regions, &g.map, g.at).is_some())
        .map(|g| Room {
            id: g.id.clone(),
            map: g.map.clone(),
            door: g.at,
            on: (g.on.iter().copied())
                .chain(held.iter().filter(|h| h.room == g.id).map(|h| h.at))
                .collect(),
            keep: Keep::Under(g.at[1] - UNDER),
            checks: (grottos.pins.iter())
                .filter(|o| flat(o.at, g.at) <= SAME_MOUTH)
                .flat_map(|o| {
                    let stray = held.iter().filter(move |h| h.room == o.id);
                    grottos
                        .checks_in(&o.id)
                        .into_iter()
                        .chain(stray.filter_map(|h| h.check))
                })
                .collect::<std::collections::BTreeSet<u64>>()
                .into_iter()
                .collect(),
        })
        .collect();
    let mut past: BTreeMap<String, Room> = BTreeMap::new();
    for p in super::past::past()? {
        let id = super::past::room_id(&p.map, p.room);
        if let Some(room) = past.get_mut(&id) {
            room.on.push(p.from);
            room.checks.push(p.hash);
            continue;
        }
        let Some(frame) = host(areas, regions, &p.map, p.at).and_then(|h| h.frame) else {
            continue;
        };
        let keep = match inside(frame, p.from) {
            true => Keep::Fountain {
                at: p.from,
                door: p.at,
            },
            false => Keep::Outside(frame),
        };
        past.insert(
            id.clone(),
            Room {
                id,
                map: p.map.clone(),
                door: p.at,
                on: vec![p.from],
                keep,
                checks: vec![p.hash],
            },
        );
    }
    out.extend(past.into_values());
    Ok(out)
}

/// The area whose picture shows a room's badge at `at` on `map`: the one
/// framing it, or where two frames hold it, the one the map's regions put
/// it in.
pub fn host<'a>(
    areas: &'a [Area],
    regions: &HashMap<String, Regions>,
    map: &str,
    at: [f32; 3],
) -> Option<&'a Area> {
    let framing: Vec<&Area> = (areas.iter())
        .filter(|a| a.host.is_none() && a.maps.iter().any(|m| m.as_deref() == Some(map)))
        .filter(|a| a.frame.is_some_and(|f| inside(f, at)))
        .collect();
    let named = regions.get(map).and_then(|r| r.at(at));
    (framing.iter())
        .find(|a| Some(a.name.as_str()) == named)
        .or(framing.first())
        .copied()
}

/// `room`'s faces in `plan`: those it may take that the navmesh joins to
/// the faces under its spots, so a grotto's floor and not the next
/// grotto's, and the Temple of Time and not the Market's floor it joins.
pub fn faces(plan: &Plan, room: &Room) -> Vec<usize> {
    let pieces = match room.keep {
        Keep::Fountain { at, .. } => {
            super::fountains::pieces((plan.placed.iter()).map(|s| (s.name.as_str(), s.at)), at)
        }
        _ => Vec::new(),
    };
    let keep = |f: usize| room.keep.keeps(plan, &pieces, f);
    let under = room.on.iter().filter_map(|&p| face_near(plan, p, keep));
    spread(&plan.joins, under, keep)
}

/// The faces `joins` lead to from `from`, through those `keep` allows.
pub fn spread(
    joins: &[Vec<usize>],
    from: impl IntoIterator<Item = usize>,
    keep: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let mut seen = vec![false; joins.len()];
    let mut todo: Vec<usize> = from.into_iter().collect();
    todo.iter().for_each(|&f| seen[f] = true);
    while let Some(f) = todo.pop() {
        for &to in &joins[f] {
            if !seen[to] && keep(to) {
                seen[to] = true;
                todo.push(to);
            }
        }
    }
    (0..seen.len()).filter(|&f| seen[f]).collect()
}

/// The face `keep` allows that spot `p` stands on, or stands over by
/// [`ONTO_MESH`] at most: the highest under it, else the one whose middle
/// is nearest.
fn face_near(plan: &Plan, p: [f32; 3], keep: impl Fn(usize) -> bool) -> Option<usize> {
    let height = |f: usize| {
        let ring = &plan.faces[f].ring;
        ring.iter().map(|&v| plan.vertices[v][1]).sum::<f32>() / ring.len() as f32
    };
    let under = (0..plan.faces.len())
        .filter(|&f| keep(f) && face_holds(plan, f, p))
        .filter(|&f| (p[1] - ONTO_MESH..=p[1] + OVER).contains(&height(f)))
        .max_by(|&a, &b| height(a).total_cmp(&height(b)));
    let far = |f: usize| {
        let c = plan.centers[f];
        (0..3).map(|i| (c[i] - p[i]).powi(2)).sum::<f32>().sqrt()
    };
    under.or_else(|| {
        (0..plan.faces.len())
            .filter(|&f| keep(f) && far(f) <= ONTO_MESH)
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
    })
}

/// Whether face `f`'s ring holds `p`, seen from above.
fn face_holds(plan: &Plan, f: usize, p: [f32; 3]) -> bool {
    let ring: Vec<[f32; 3]> = (plan.faces[f].ring.iter())
        .map(|&v| plan.vertices[v])
        .collect();
    holds(&ring, p)
}

/// Whether `ring` holds `p`, seen from above.
pub fn holds(ring: &[[f32; 3]], p: [f32; 3]) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[2] > p[2]) != (b[2] > p[2])
            && p[0] < a[0] + (p[2] - a[2]) / (b[2] - a[2]) * (b[0] - a[0])
        {
            odd = !odd;
        }
    }
    odd
}

/// Whether `at` lies in `frame` (left, top, width, depth), seen from above.
pub fn inside([left, top, w, d]: [f32; 4], at: [f32; 3]) -> bool {
    (left..=left + w).contains(&at[0]) && (top..=top + d).contains(&at[2])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::map::plan::Face;

    /// A plan of square faces, each `[x, y, z]` its corner, joined as
    /// `joins` says.
    pub(crate) fn plan(squares: &[[f32; 3]], joins: Vec<Vec<usize>>) -> Plan {
        let mut vertices = Vec::new();
        let mut faces = Vec::new();
        for (i, &[x, y, z]) in squares.iter().enumerate() {
            vertices.extend([
                [x, y, z],
                [x + 10.0, y, z],
                [x + 10.0, y, z + 10.0],
                [x, y, z + 10.0],
            ]);
            faces.push(Face {
                ring: (i * 4..i * 4 + 4).collect(),
                room: 0,
                dungeon_room: None,
                floor: 0,
            });
        }
        Plan {
            map: "FakeHill_Child".into(),
            vertices,
            floors: Vec::new(),
            faces,
            placed: Vec::new(),
            locks: Vec::new(),
            keys: None,
            centers: (squares.iter())
                .map(|&[x, y, z]| [x + 5.0, y, z + 5.0])
                .collect(),
            joins,
        }
    }

    pub(crate) fn room(on: [f32; 3], keep: Keep) -> Room {
        Room {
            id: "FakeHill_Child#a".into(),
            map: "FakeHill_Child".into(),
            door: [0.0; 3],
            on: vec![on],
            keep,
            checks: Vec::new(),
        }
    }

    /// A grotto takes the floor its part stands on and what joins it down
    /// there: not the hill over it, nor the next grotto's floor.
    #[test]
    fn a_grotto_takes_its_own_floor_under_its_mouth() {
        let plan = plan(
            &[
                [0.0, 100.0, 0.0], // the hill, round the mouth
                [0.0, 80.0, 0.0],  // the grotto's floor, under it
                [10.0, 80.0, 0.0], // the grotto's far side
                [50.0, 80.0, 0.0], // another grotto
            ],
            vec![vec![1], vec![0, 2], vec![1], vec![0]],
        );
        let grotto = room([5.0, 80.0, 5.0], Keep::Under(100.0 - UNDER));
        assert_eq!(faces(&plan, &grotto), [1, 2]);
    }

    /// A room past the picture's edge takes the floor outside the frame
    /// joined to its check, cut off the floor inside the picture.
    #[test]
    fn a_room_past_the_edge_takes_its_floor_outside_the_frame() {
        let plan = plan(
            &[
                [0.0, 0.0, 0.0],   // the picture's floor
                [100.0, 0.0, 0.0], // the temple, past its east edge
                [110.0, 0.0, 0.0], // the temple's far end
                [-50.0, 0.0, 0.0], // another room, past its west edge
            ],
            vec![vec![1, 3], vec![0, 2], vec![1], vec![0]],
        );
        let frame = [-20.0, -20.0, 110.0, 50.0];
        // The pedestal stands its sword over the floor.
        let temple = room([115.0, 8.0, 5.0], Keep::Outside(frame));
        assert_eq!(faces(&plan, &temple), [1, 2]);
        let other = room([-45.0, 0.0, 5.0], Keep::Outside(frame));
        assert_eq!(faces(&plan, &other), [3]);
    }

    pub(crate) fn hill(label: &str) -> Area {
        Area {
            name: "FakeHill".into(),
            label: label.into(),
            maps: [Some("FakeHill_Child".into()), None],
            pictures: ["FakeHill_Child_00".into(), "FakeHill_Child_00".into()],
            frame: Some([0.0, 0.0, 100.0, 100.0]),
            world: None,
            plan: false,
            dungeon: false,
            host: None,
            door: None,
        }
    }

    /// The badge's host is the area framing it, and where two frames hold
    /// it, the one its map's regions name; a room plan hosts none.
    #[test]
    fn a_room_s_host_frames_its_door() {
        let field = hill("Fake Field");
        let lake = Area {
            name: "FakeLake".into(),
            frame: Some([50.0, 50.0, 100.0, 100.0]),
            ..hill("Fake Lake")
        };
        let plan = Area {
            name: "FakeHill_Child#a".into(),
            host: Some("FakeHill".into()),
            ..hill("Fake Hill grotto")
        };
        let areas = [plan, field, lake];
        let none = HashMap::new();
        let at = |x: f32| host_of(&areas, &none, x);
        assert_eq!(at(10.0), Some("FakeHill"));
        assert_eq!(at(60.0), Some("FakeHill"), "the first framing it");
        assert_eq!(at(120.0), Some("FakeLake"));
        assert_eq!(at(200.0), None);
    }

    fn host_of<'a>(
        areas: &'a [Area],
        regions: &HashMap<String, Regions>,
        x: f32,
    ) -> Option<&'a str> {
        host(areas, regions, "FakeHill_Child", [x, 0.0, x]).map(|a| a.name.as_str())
    }
}
