//! Where Link walks in a dungeon, by the game's own navmesh (map in 3D
//! spec): which of its floors each spot is on, and which pieces of rock only
//! hang over them.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use ounce_formats::vec3::{cross, sub};
use ounce_formats::{NavMesh, par_map};
use ounce_romfs::Romfs;
use zootr_game::placed::Map;
use zootr_seed::map::pins::every_check;
use zootr_seed::map::rooms::{Lookup, Mask};

use super::indoors::{Indoors, spots};
use crate::nav;
use crate::nav::floors::Tri;
use crate::nav::mesh::height_in;

/// How wide a cell is, in m.
const CELL: f32 = 0.5;
/// How far past where a floor's picture draws ground, or past a ledge on it,
/// its walls and doorways reach, in m.
const PAST: f32 = 2.5;
/// How near a floor, across and up, a piece stands on it, in m.
const ON: f32 = 1.5;
/// How much of what's level of a piece has to hang over a floor for it to be
/// over the room, and not beside it.
const OVER: f32 = 0.3;
/// How far over a floor what covers it starts, in m.
const HEAD: f32 = 2.0;
/// How many cells the smallest ledge has: 4 m² of them.
const LEDGE: usize = 16;

/// The heights Link walks at, by cell.
struct Heights(HashMap<[i32; 2], Vec<f32>>);

/// Where Link walks in a dungeon.
pub struct Walked {
    /// What a check stands on is among them: Link gets to it, and the navmesh
    /// has no wall's top or box.
    on: Heights,
    /// Where the checks are.
    checks: Heights,
    /// The part of the map its rooms are in.
    frame: [f32; 4],
    /// How high each floor but the highest goes, the lowest first.
    tops: Vec<f32>,
}

/// Where each floor of a dungeon is, seen from above: a byte a cell, not 0
/// where it is. The floors go one under the other, the lowest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plans {
    /// The part of the map each is over: `[left, top, width, depth]`, in m.
    pub frame: [f32; 4],
    /// Cells across, and down all of the floors.
    pub size: [usize; 2],
    pub cells: Vec<u8>,
}

fn cell(v: f32) -> i32 {
    (v / CELL).floor() as i32
}

/// Spots on `t`, as [`spots`] has them.
fn laid(t: &Tri) -> Vec<[f32; 3]> {
    (spots(t))
        .filter_map(|[x, z]| Some([x, height_in(t, x, z)?, z]))
        .collect()
}

/// `mesh`'s faces, as triangles.
fn faces(mesh: &NavMesh) -> impl Iterator<Item = Tri> {
    (0..mesh.faces.len()).flat_map(|f| {
        let ring: Vec<[f32; 3]> = (mesh.ring(f).iter()).map(|e| mesh.vertices[e.a]).collect();
        (1..ring.len().saturating_sub(1))
            .map(|i| [ring[0], ring[i], ring[i + 1]])
            .collect::<Vec<_>>()
    })
}

impl Heights {
    fn on(faces: impl Iterator<Item = Tri>) -> Self {
        Self::spots(faces.flat_map(|t| laid(&t)))
    }

    fn spots(at: impl Iterator<Item = [f32; 3]>) -> Self {
        let mut cells: HashMap<[i32; 2], Vec<f32>> = HashMap::new();
        for [x, y, z] in at {
            let at = cells.entry([cell(x), cell(z)]).or_default();
            if !at.iter().any(|h| (h - y).abs() < CELL) {
                at.push(y);
            }
        }
        Self(cells)
    }

    /// The heights by (x, z), none further than `far`, in m.
    fn by(&self, [x, z]: [f32; 2], far: f32) -> impl Iterator<Item = f32> {
        let n = (far / CELL) as i32;
        (-n..=n)
            .flat_map(move |i| (-n..=n).map(move |j| [cell(x) + i, cell(z) + j]))
            .filter_map(|at| self.0.get(&at))
            .flatten()
            .copied()
    }

    /// Whether one is as high as `p`, none further than `far`.
    fn near(&self, [x, y, z]: [f32; 3], far: f32) -> bool {
        self.by([x, z], far).any(|h| (h - y).abs() < ON)
    }
}

impl Walked {
    /// Map `map`'s, whose floors are `drawn`. The navmesh goes over the roofs,
    /// the walls' tops and the land round it too, where Link never gets. So
    /// it's what the map draws or leaves out as a room, and each patch that
    /// most of is over a floor's picture, or that a check stands on.
    pub fn of(romfs: &Romfs, map: &Map, drawn: &Lookup) -> Result<Self> {
        let mesh = nav::load(romfs, map.name())?;
        let rooms = Indoors::of(romfs, map)?;
        let checks: HashSet<u64> = every_check(romfs)?.iter().map(|c| c.hash).collect();
        let placed = map.placements();
        let checks: Vec<[f32; 3]> = (placed.iter())
            .filter(|p| p.hash.is_some_and(|h| checks.contains(&h)))
            .map(|p| p.pose.at)
            .collect();
        let stood = Heights::spots(checks.iter().copied());
        let faces: Vec<Tri> = faces(&mesh).collect();
        let all = Heights::on(faces.iter().copied());
        let most = |spots: &[[f32; 3]], is: &dyn Fn([f32; 3]) -> bool| {
            spots.iter().filter(|p| is(**p)).count() * 2 > spots.len()
        };
        let roomy = |p| rooms.as_ref().is_some_and(|r| r.undrawn(p));
        let own = |p| drawn.room(p).is_some() || roomy(p);
        let known = |p| roomy(p) || Self::mapped(&all, drawn, p);
        let patches = joined(&faces);
        let kept = par_map(&patches, |patch| -> Vec<Tri> {
            let spots: Vec<Vec<[f32; 3]>> = patch.iter().map(|&i| laid(&faces[i])).collect();
            let all = spots.concat();
            let cells: HashSet<[i32; 2]> = all.iter().map(|p| [cell(p[0]), cell(p[2])]).collect();
            let ledge = cells.len() >= LEDGE && most(&all, &known);
            let whole = ledge || all.iter().any(|p| stood.near(*p, 0.0));
            (patch.iter().zip(&spots))
                .filter(|(_, spots)| whole || most(spots, &own))
                .map(|(&i, _)| faces[i])
                .collect()
        });
        let kept = kept.iter().flatten().flat_map(laid);
        Ok(Self {
            on: Heights::spots(kept.chain(checks)),
            checks: stood,
            frame: (rooms.map(|r| r.frame()).or(drawn.area.frame)).unwrap_or_default(),
            tops: (drawn.heights.tops().into_iter().filter_map(|f| f.1)).collect(),
        })
    }

    /// Whether the map draws the ground at `p`: its floor's picture does, or
    /// one's over it and this is the first ground down from there, or one's
    /// under it with no ground of its own there.
    fn mapped(all: &Heights, drawn: &Lookup, [x, y, z]: [f32; 3]) -> bool {
        let Some(frame) = drawn.area.frame else {
            return false;
        };
        let own = drawn.heights.at(y);
        let free = |from: f32, to: f32| !all.by([x, z], 0.0).any(|h| from < h && h < to);
        let mut over = false;
        drawn.heights.tops().into_iter().any(|(label, top)| {
            let draws = (drawn.masks.get(&label)).is_some_and(|m| m.room_at(frame, x, z).is_some());
            let here = label == own;
            let sees = here
                || match over {
                    true => free(y + ON, top.unwrap_or(f32::MAX)),
                    false => free(f32::MIN, y - ON),
                };
            over |= here;
            draws && sees
        })
    }

    /// Whether the piece `triangles` only hangs over a room: it stands on no
    /// floor, and there's one under much of it.
    fn hangs(&self, triangles: &[Tri]) -> bool {
        let (mut over, mut level) = (0, 0);
        for t in triangles {
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let flat = n[1].abs() > n[0].hypot(n[2]);
            for at in spots(t) {
                let y = height_in(t, at[0], at[1]).unwrap_or(t[0][1]);
                if self.on.near([at[0], y, at[1]], ON) {
                    return false;
                }
                if flat {
                    level += 1;
                    over += usize::from(self.on.by(at, 0.0).any(|h| h < y));
                }
            }
        }
        over as f32 > level as f32 * OVER
    }

    /// Where each of the floors `drawn` has is: what its picture draws, and
    /// where Link walks as high up as it.
    pub fn plans(&self, drawn: &Lookup) -> Option<Plans> {
        let picture = drawn.area.frame?;
        let [left, top, width, depth] = self.frame;
        let [w, h] = [width, depth].map(|m| (m / CELL).ceil() as usize);
        let frame = [left, top, w as f32 * CELL, h as f32 * CELL];
        let floors: Vec<String> = drawn.heights.tops().into_iter().map(|f| f.0).collect();
        let mut on = vec![vec![false; w * h]; floors.len()];
        for (&[x, z], heights) in &self.on.0 {
            // By its middle.
            let at = [(x, left), (z, top)].map(|(v, from)| v as f32 + 0.5 - from / CELL);
            if at
                .iter()
                .zip([w, h])
                .any(|(v, n)| *v < 0.0 || *v >= n as f32)
            {
                continue;
            }
            let [x, z] = at.map(|v| v as usize);
            for y in heights {
                let label = drawn.heights.at(*y);
                if let Some(floor) = floors.iter().position(|f| *f == label) {
                    on[floor][z * w + x] = true;
                }
            }
        }
        let mut cells = Vec::with_capacity(w * h * floors.len());
        for (label, mut on) in floors.iter().zip(on) {
            if let Some(mask) = drawn.masks.get(label) {
                for (i, on) in on.iter_mut().enumerate() {
                    let [x, z] = [(i % w, left), (i / w, top)]
                        .map(|(n, from)| (n as f32 + 0.5) * CELL + from);
                    *on |= mask.room_at(picture, x, z).is_some();
                }
            }
            let grown = Mask::of_one(w, &on).grown(frame, PAST);
            cells.extend((0..w * h).map(|i| match grown.room(i % w, i / w) {
                Some(_) => u8::MAX,
                None => 0,
            }));
        }
        Some(Plans {
            frame,
            size: [w, h * floors.len()],
            cells,
        })
    }

    /// Whether `t` covers a floor: most of it is over one of its own storey,
    /// with room to stand between, and no check stands on it.
    fn covers(&self, t: &Tri) -> bool {
        let storey = |y: f32| self.tops.iter().filter(|top| **top <= y).count();
        let spots = laid(t);
        if spots.iter().any(|p| self.checks.near(*p, 0.0)) {
            return false;
        }
        let over = (spots.iter()).filter(|&&p| {
            let [x, y, z] = p;
            let mut under = self.on.by([x, z], 0.0);
            under.any(|h| h + HEAD < y && storey(h) == storey(y)) && !self.on.near(p, ON)
        });
        over.count() * 2 > spots.len()
    }

    /// Whether each of `triangles` is in the way of a room: over its floor,
    /// or of a piece that only hangs there.
    pub fn hanging(&self, triangles: &[Tri]) -> Vec<bool> {
        let mut out: Vec<bool> = triangles.iter().map(|t| self.covers(t)).collect();
        for piece in joined(triangles) {
            let own: Vec<Tri> = piece.iter().map(|&i| triangles[i]).collect();
            if self.hangs(&own) {
                piece.iter().for_each(|&i| out[i] = true);
            }
        }
        out
    }
}

/// `triangles` by the pieces they make, those that share a point as one:
/// each one's, by their places in `triangles`.
fn joined(triangles: &[Tri]) -> Vec<Vec<usize>> {
    let mut points: HashMap<[i32; 3], usize> = HashMap::new();
    let mut up: Vec<usize> = (0..triangles.len()).collect();
    fn root(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    for (i, t) in triangles.iter().enumerate() {
        for p in t {
            // To the cm: the same point comes out a hair off by its placing.
            let at = p.map(|v| (v * 100.0).round() as i32);
            let other = *points.entry(at).or_insert(i);
            let (a, b) = (root(&mut up, i), root(&mut up, other));
            up[a.max(b)] = a.min(b);
        }
    }
    let mut out: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..triangles.len() {
        out.entry(root(&mut up, i)).or_default().push(i);
    }
    out.into_values().collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::map::ground::tests::slab;
    use crate::map::ground::{Clip, Ground};
    use zootr_game::game::dev_dump;
    use zootr_game::known::{ActorName, MapName, actor};
    use zootr_seed::map::art::Area;
    use zootr_seed::map::pins::{Floors, dungeon_floors};

    /// A 10 m square at height `y`.
    fn level(y: f32) -> Vec<Tri> {
        slab("slab", y, None).triangles
    }

    /// Link walks the 10 m square at 0 and the one at 20, a storey each, and a
    /// check stands at each of `checks`.
    fn walked(checks: &[[f32; 3]]) -> Walked {
        let floors = [level(0.0), level(20.0)].concat();
        let on = floors.iter().flat_map(laid).chain(checks.iter().copied());
        Walked {
            on: Heights::spots(on),
            checks: Heights::spots(checks.iter().copied()),
            frame: [0.0, 0.0, 10.0, 10.0],
            tops: vec![15.0],
        }
    }

    /// A wall from the floor at 0 up to `top`, and a roof joined to it there.
    fn roofed(top: f32) -> Vec<Tri> {
        let wall = [[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [0.0, top, 0.0]];
        [vec![wall], level(top)].concat()
    }

    #[test]
    fn what_only_hangs_over_a_room_goes_and_what_stands_in_it_stays() {
        let small = |y: f32| [[4.0, y, 4.0], [4.0, y, 5.0], [5.0, y, 4.0]];
        let post = [[2.0, 0.0, 2.0], [2.0, 0.0, 3.0], [2.0, 6.0, 2.0]];
        let beside = small(6.0).map(|[x, y, z]| [x + 20.0, y, z]);
        assert_eq!(
            walked(&[]).hanging(&[small(6.0), post, beside, small(0.4)]),
            [true, false, false, false]
        );
    }

    /// One mesh is often a room's walls and what's over it.
    #[test]
    fn a_roof_goes_from_over_its_walls_unless_a_check_is_on_it() {
        assert_eq!(walked(&[]).hanging(&roofed(6.0)), [false, true, true]);
        let on_it = walked(&[[5.0, 6.0, 5.0]]);
        assert_eq!(on_it.hanging(&roofed(6.0)), [false; 3]);
        assert_eq!(
            walked(&[]).hanging(&roofed(1.4)),
            [false; 3],
            "a step, no roof"
        );
        // A storey up it covers nothing there.
        assert_eq!(walked(&[]).hanging(&roofed(16.0)), [false; 3]);
    }

    /// Two floors whose pictures draw nothing, but for a room 2 m wide on
    /// the upper.
    fn drawn() -> Lookup {
        let heights = Floors::planned(vec![(0, 0.0), (1, 20.0)], HashMap::new());
        let upper = heights.at(20.0);
        let inside: Vec<bool> = (0..400).map(|i| i % 20 < 4 && i / 20 < 4).collect();
        Lookup {
            area: Area {
                name: "FakeTemple".into(),
                label: "Fake Temple".into(),
                maps: [None, None],
                pictures: ["FakeTemple", "FakeTemple"].map(String::from),
                frame: Some([0.0, 0.0, 10.0, 10.0]),
                world: None,
                plan: false,
                dungeon: true,
                host: None,
                door: None,
            },
            floors: vec![],
            masks: BTreeMap::from([(upper, Mask::of_one(20, &inside))]),
            heights,
        }
    }

    /// Each floor is where its picture draws it and where Link walks as high
    /// up, some m grown, and a room past the picture is on it too.
    #[test]
    fn a_floors_plan_is_its_picture_and_where_link_walks() {
        let boss = [[17.0, 0.0, 5.0], [17.0, 0.0, 6.0], [18.0, 0.0, 5.0]];
        let walked = Walked {
            on: Heights::on([boss].into_iter()),
            frame: [0.0, 0.0, 20.0, 10.0],
            ..walked(&[])
        };
        let plans = walked.plans(&drawn()).unwrap();
        assert_eq!(
            (plans.frame, plans.size),
            ([0.0, 0.0, 20.0, 10.0], [40, 40])
        );
        let on = |floor: usize, x: f32, z: f32| {
            let [x, z] = [x, z].map(|v| (v / CELL) as usize);
            plans.cells[(floor * 20 + z) * 40 + x] > 0
        };
        assert!(
            on(0, 17.2, 5.2) && on(0, 15.5, 5.2),
            "the room and its wall"
        );
        assert!(!on(0, 10.0, 5.2) && !on(0, 1.0, 1.0));
        assert!(on(1, 1.0, 1.0) && on(1, 3.5, 1.0), "the drawn one");
        assert!(!on(1, 8.0, 1.0) && !on(1, 17.2, 5.2));
    }

    /// Enemies that swim over a bed a floor down from the water's edge. The
    /// map draws the bed, and their own floor's plan holds them.
    const SWIM: [&ActorName; 2] = [actor::ENEMY_OCTOROK, actor::ENEMY_STINGER_UNDER_WATER];

    /// Every check in a dungeon with ground under it in the game has it on
    /// the map, within that floor's plan.
    #[test]
    #[ignore = "builds every dungeon's ground from the dump: run with `--ignored` when changing it"]
    fn no_dungeons_check_loses_its_ground() {
        let Some(romfs) = dev_dump() else { return };
        let checks: HashSet<u64> = (every_check(&romfs).unwrap().iter())
            .map(|c| c.hash)
            .collect();
        let names: Vec<String> = dungeon_floors(&romfs).unwrap().into_keys().collect();
        let tried = par_map(&names, |name| {
            let name = MapName::of(name);
            let Some(drawn) = Lookup::of(&romfs, &name).unwrap() else {
                return (0, vec![]);
            };
            let clip = Clip::of(&drawn.area, &[]).unwrap();
            let whole = Ground::of(&romfs, &name, None).unwrap();
            let cut = Ground::of(&romfs, &name, Some(&clip)).unwrap();
            let plans = cut.plans.as_ref().unwrap();
            let floors: Vec<String> = drawn.heights.tops().into_iter().map(|f| f.0).collect();
            let down = plans.size[1] / floors.len();
            let mut tried = 0;
            let mut lost = vec![];
            for p in Map::open(&romfs, &name).unwrap().placements() {
                let [x, y, z] = p.pose.at;
                let under = |g: &Ground| {
                    let found = g.mesh.column(x, z).into_iter().map(|f| f.0);
                    found
                        .filter(|h| (y - 6.0..y + 0.6).contains(h))
                        .max_by(f32::total_cmp)
                };
                let check = p.hash.is_some_and(|h| checks.contains(&h));
                let Some(is) = under(&whole).filter(|_| check) else {
                    continue;
                };
                tried += 1;
                let planned = under(&cut).is_some_and(|has| {
                    let swims = SWIM.iter().any(|s| s.get() == p.name);
                    let label = drawn.heights.at(if swims { y } else { has });
                    let floor = floors.iter().position(|f| *f == label).unwrap();
                    let [i, j] =
                        [(x, 0), (z, 1)].map(|(v, k)| ((v - plans.frame[k]) / CELL) as usize);
                    (has - is).abs() < 0.5
                        && plans.cells[(floor * down + j) * plans.size[0] + i] > 0
                });
                if !planned {
                    let has = under(&cut).map(|h| (h, drawn.heights.at(h)));
                    let at = format!("{} {} at {x}, {y}, {z}", name.get(), p.name);
                    lost.push(format!("{at}: over {is}, the map's {has:?}"));
                }
            }
            (tried, lost)
        });
        assert!(tried.iter().map(|t| t.0).sum::<usize>() > 400);
        let lost: Vec<&String> = tried.iter().flat_map(|t| &t.1).collect();
        assert!(lost.is_empty(), "{lost:#?}");
    }
}
