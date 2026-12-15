//! Room plans (room plans spec): the rooms inside an area's map that its
//! picture doesn't show, each drawn as a plan of its own ([`super::sketch`])
//! with its badge on the area's picture. Every grotto is one, every room
//! past the picture's edge that derive walked a check out of, and every
//! Great Fairy's fountain inside it derive found a check in
//! ([`super::past`]).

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

/// What a Great Fairy's fountain's pieces' names hold.
const FOUNTAIN: &str = "GreatFairyFountain";
/// How near a fountain's piece a check stands to be in the fountain, and
/// a face's middle to be its floor, seen from above, in m.
const PIECE_REACH: f32 = 8.0;
/// How far over or under a check a fountain's piece stands to be its
/// fountain's, and a face's middle to be its floor, in m: the fountain's
/// music plays 10 m over it.
const PIECE_HEIGHT: f32 = 3.0;
/// How far from a check a fountain's piece stands, at most, to be its
/// fountain's, seen from above, in m.
const FOUNTAIN_SIZE: f32 = 60.0;

/// How far apart `a` and `b` stand, seen from above.
fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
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
            Keep::Fountain { at, door } => in_fountain(pieces, at, door, c),
        }
    }
}

/// Whether `p` lies in the fountain whose `pieces` stand round `at`, its
/// check, and whose door is `door`: among its pieces, no farther from
/// `at` than its door, and level with it.
pub fn in_fountain(pieces: &[[f32; 3]], at: [f32; 3], door: [f32; 3], p: [f32; 3]) -> bool {
    (p[1] - at[1]).abs() <= PIECE_HEIGHT
        && flat(p, at) <= flat(door, at)
        && pieces.iter().any(|&piece| flat(piece, p) <= PIECE_REACH)
}

/// The pieces of the Great Fairy's fountain `at` stands in, of `placed`
/// (each name and where it stands): none where it stands in none.
pub fn fountain<'a>(
    placed: impl IntoIterator<Item = (&'a str, [f32; 3])>,
    at: [f32; 3],
) -> Vec<[f32; 3]> {
    let pieces: Vec<[f32; 3]> = (placed.into_iter())
        .filter(|(name, p)| {
            name.contains(FOUNTAIN)
                && (p[1] - at[1]).abs() <= PIECE_HEIGHT
                && flat(*p, at) <= FOUNTAIN_SIZE
        })
        .map(|(_, p)| p)
        .collect();
    match pieces.iter().any(|&p| flat(p, at) <= PIECE_REACH) {
        true => pieces,
        false => Vec::new(),
    }
}

/// A fountain's door, of its `pieces`: the one farthest from `at`, at the
/// end of its way in.
pub fn fountain_door(pieces: &[[f32; 3]], at: [f32; 3]) -> Option<[f32; 3]> {
    (pieces.iter().copied()).max_by(|&a, &b| flat(a, at).total_cmp(&flat(b, at)))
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
            fountain((plan.placed.iter()).map(|s| (s.name.as_str(), s.at)), at)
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

/// Places past a picture's edge, by words their checks' names hold: the
/// name, and whether it says which area's it is ("Great Fairy Fountain at
/// Zora's Fountain").
const PLACES: [(&str, &str, bool); 8] = [
    ("Great Fairy", "Great Fairy Fountain", true),
    ("Treasure Chest Game", "Treasure Chest Game", false),
    ("Rauru", "Temple of Time", false),
    ("Master Sword", "Temple of Time", false),
    ("Sheik at Temple", "Temple of Time", false),
    ("Courtyard", "Hyrule Castle Courtyard", false),
    ("Zeldas Letter", "Hyrule Castle Courtyard", false),
    ("Impa", "Hyrule Castle Courtyard", false),
];

/// The word a grotto's checks' names hold, after the grotto's own name.
const GROTTO: &str = "Grotto";
/// The words that end a grotto's own name in its checks' names: a grave
/// and Dampe's race are the graveyard's grottos, the Deku Theater the
/// Lost Woods'.
const OWN_ENDS: [&str; 4] = [GROTTO, "Grave", "Race", "Theater"];

/// A room's name, from its checks' names (`name`) and logic regions.
///
/// A grotto takes its own: the words its checks' names give it, most of
/// them alike, its host's name for their short one ("DMT Storms Grotto
/// Chest" is in "Death Mountain Trail Storms Grotto"), else "<host>
/// Grotto". A room past the picture's edge takes its place's
/// ([`PLACES`]), else the logic region holding its checks, else its
/// host's.
pub fn label<'a>(
    room: &Room,
    host: &Area,
    name: impl Fn(u64) -> Option<&'a str>,
    region: impl Fn(u64) -> Option<String>,
) -> String {
    let mut names: Vec<&str> = room.checks.iter().filter_map(|&h| name(h)).collect();
    names.sort_unstable();
    if let Keep::Under(_) = room.keep {
        return match grotto_name(&names) {
            Some(own) => format!("{} {own}", host.label),
            None => format!("{} {GROTTO}", host.label),
        };
    }
    let place = (names.iter()).find_map(|n| PLACES.iter().find(|p| n.contains(p.0)));
    if let Some(&(_, place, at)) = place {
        return match at {
            true => format!("{place} at {}", host.label),
            false => place.to_owned(),
        };
    }
    match room.checks.iter().find_map(|&h| region(h)) {
        Some(r) => words(&r),
        None => host.label.clone(),
    }
}

/// A grotto's own name from its checks' `names`, past their short area
/// name: the words up to one of [`OWN_ENDS`] most of them share ("Storms
/// Grotto"), a Gold Skulltula's "GS" aside. None where no name says it.
fn grotto_name(names: &[&str]) -> Option<String> {
    let mut seen: Vec<(String, usize)> = Vec::new();
    for name in names {
        let words: Vec<&str> = name.split_whitespace().skip(1).collect();
        let Some(end) = words.iter().position(|w| OWN_ENDS.contains(w)) else {
            continue;
        };
        let own: Vec<&str> = (words[..=end].iter())
            .filter(|w| **w != "GS")
            .copied()
            .collect();
        let own = own.join(" ");
        match seen.iter_mut().find(|(s, _)| *s == own) {
            Some((_, n)) => *n += 1,
            None => seen.push((own, 1)),
        }
    }
    // Most alike, then first by name.
    let most = seen.iter().map(|s| s.1).max()?;
    seen.into_iter().find(|s| s.1 == most).map(|s| s.0)
}

/// A room with its host and the name it takes.
pub struct Named<'a> {
    pub room: &'a Room,
    pub host: &'a Area,
    pub label: String,
}

/// Tells apart the rooms of one host on one map whose names are the same
/// (a field's grottos with no checks): each says which way its door lies
/// from its host's picture's middle, then numbers those still alike.
pub fn distinct(named: &mut [Named]) {
    let key = |n: &Named| (n.host.name.clone(), n.room.map.clone(), n.label.clone());
    let alike = |named: &[Named]| -> Vec<usize> {
        (0..named.len())
            .filter(|&i| (0..named.len()).any(|j| j != i && key(&named[j]) == key(&named[i])))
            .collect()
    };
    for i in alike(named) {
        let way = way(named[i].host, named[i].room.door);
        named[i].label = format!("{} ({way})", named[i].label);
    }
    let mut counted: HashMap<(String, String, String), usize> = HashMap::new();
    for i in alike(named) {
        let n = counted.entry(key(&named[i])).or_default();
        *n += 1;
        named[i].label = format!("{} {n}", named[i].label);
    }
}

/// Which way `at` lies from `host`'s picture's middle, on the picture
/// (north up, toward -z).
fn way(host: &Area, at: [f32; 3]) -> &'static str {
    const WAYS: [&str; 8] = [
        "east",
        "south-east",
        "south",
        "south-west",
        "west",
        "north-west",
        "north",
        "north-east",
    ];
    let [left, top, w, d] = host.frame.unwrap_or_default();
    let (dx, dz) = (at[0] - (left + w / 2.0), at[2] - (top + d / 2.0));
    let turn = dz.atan2(dx).rem_euclid(std::f32::consts::TAU);
    WAYS[((turn / std::f32::consts::FRAC_PI_4).round() as usize) % 8]
}

/// A logic region in words: `death-mountain-trail-great-fairy` is "Death
/// Mountain Trail Great Fairy".
fn words(region: &str) -> String {
    (region.split('-'))
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::plan::{Face, Spot};

    /// A plan of square faces, each `[x, y, z]` its corner, joined as
    /// `joins` says.
    fn plan(squares: &[[f32; 3]], joins: Vec<Vec<usize>>) -> Plan {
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

    fn room(on: [f32; 3], keep: Keep) -> Room {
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

    /// A Great Fairy's fountain inside the picture takes the floor among
    /// its pieces, up to its door: not the ground past its way in, nor
    /// the ground under it.
    #[test]
    fn a_fountain_takes_the_floor_among_its_pieces_up_to_its_door() {
        let mut plan = plan(
            &[
                [0.0, 100.0, 0.0],  // the basin
                [10.0, 100.0, 0.0], // the way in
                [20.0, 100.0, 0.0], // its door
                [30.0, 100.0, 0.0], // the ground past it
                [0.0, 94.0, 10.0],  // the ground under it
            ],
            vec![vec![1, 4], vec![0, 2], vec![1, 3], vec![2], vec![0]],
        );
        let piece = |name: &str, at: [f32; 3]| Spot {
            hash: None,
            name: name.into(),
            label: None,
            at,
            room: None,
            dungeon_room: None,
            floor: 0,
        };
        plan.placed = vec![
            piece("FakeGreatFairyFountainBasin", [5.0, 100.0, 5.0]),
            piece("FakeGreatFairyFountainBase", [15.0, 100.0, 5.0]),
            piece("FakeGreatFairyFountainBase", [25.0, 100.0, 5.0]),
            // Its music, over it.
            piece("FakeGreatFairyFountainMusic", [60.0, 110.0, 5.0]),
            piece("FakeRock", [45.0, 100.0, 5.0]),
        ];
        let placed = || plan.placed.iter().map(|s| (s.name.as_str(), s.at));
        let at = [5.0, 101.0, 5.0];
        let pieces = fountain(placed(), at);
        assert_eq!(pieces.len(), 3);
        let door = fountain_door(&pieces, at).unwrap();
        assert_eq!(door, [25.0, 100.0, 5.0]);
        assert!(fountain(placed(), [45.0, 100.0, 5.0]).is_empty());
        let fountain = room(at, Keep::Fountain { at, door });
        assert_eq!(faces(&plan, &fountain), [0, 1, 2]);
    }

    fn hill(label: &str) -> Area {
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

    /// A grotto takes the name most of its checks' names give it, its
    /// host's name for their short one; a room past the edge its place's,
    /// else its region's, else its host's.
    #[test]
    fn a_room_is_named_by_its_checks_names_else_its_region_else_its_host() {
        let hill = hill("Fake Hill");
        let names = |h: u64| match h {
            1 => Some("FH Storms Grotto Chest"),
            2 => Some("FH Storms Grotto Pot 1"),
            3 => Some("FH GS Fake Grotto"),
            4 => Some("FH Great Fairy Reward"),
            5 => Some("FH Fake Chest"),
            6 => Some("FH Fake Theater Fake Mask"),
            7 => Some("FH Fake Theater Other Mask"),
            8 => Some("FH Fake Grave Chest"),
            _ => None,
        };
        let none = |_| None;
        let grotto = |checks: Vec<u64>| Room {
            checks,
            ..room([0.0; 3], Keep::Under(0.0))
        };
        let named = |r: &Room| label(r, &hill, names, none);
        assert_eq!(named(&grotto(vec![1, 2, 3])), "Fake Hill Storms Grotto");
        assert_eq!(named(&grotto(vec![3])), "Fake Hill Fake Grotto");
        assert_eq!(named(&grotto(vec![])), "Fake Hill Grotto");
        assert_eq!(named(&grotto(vec![6, 7])), "Fake Hill Fake Theater");
        assert_eq!(named(&grotto(vec![5])), "Fake Hill Grotto");
        assert_eq!(named(&grotto(vec![8])), "Fake Hill Fake Grave");
        let past = |checks: Vec<u64>| Room {
            checks,
            ..room([0.0; 3], Keep::Outside([0.0; 4]))
        };
        assert_eq!(named(&past(vec![4])), "Great Fairy Fountain at Fake Hill");
        assert_eq!(named(&past(vec![5])), "Fake Hill");
        let region = |_| Some("fake-hill-summit".to_owned());
        assert_eq!(
            label(&past(vec![5]), &hill, names, region),
            "Fake Hill Summit"
        );
    }

    /// Two rooms of one host on one map named alike say which way their
    /// doors lie, then are numbered.
    #[test]
    fn no_two_rooms_of_a_host_share_a_name() {
        let hill = hill("Fake Hill");
        let at = |x: f32, z: f32| Room {
            door: [x, 0.0, z],
            ..room([0.0; 3], Keep::Under(0.0))
        };
        let rooms = [at(90.0, 50.0), at(10.0, 50.0), at(5.0, 50.0), at(50.0, 5.0)];
        let mut named: Vec<Named> = (rooms.iter())
            .map(|room| Named {
                room,
                host: &hill,
                label: "Fake Hill Grotto".into(),
            })
            .collect();
        named[3].label = "Fake Hill Storms Grotto".into();
        distinct(&mut named);
        let labels: Vec<&str> = named.iter().map(|n| n.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Fake Hill Grotto (east)",
                "Fake Hill Grotto (west) 1",
                "Fake Hill Grotto (west) 2",
                "Fake Hill Storms Grotto"
            ]
        );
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

    #[test]
    fn a_region_reads_as_words() {
        assert_eq!(words("fake-hill-great-fairy"), "Fake Hill Great Fairy");
    }
}
