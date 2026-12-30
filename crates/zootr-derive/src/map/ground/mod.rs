//! A map's ground as Link meets it (map in 3D spec): every floor at a spot,
//! the highest first, with the water over each. It holds every state of the
//! map at once: a floor or a water a flag shows says which, and so does one
//! the game's code moves.

use anyhow::Result;
use ounce_formats::par_map;
use ounce_formats::vec3::{bounds, cross, sub};
use ounce_romfs::Romfs;
use zootr_game::known::MapName;
use zootr_game::placed::Map;
use zootr_game::world::Presence;
use zootr_seed::map::art::Area;
use zootr_seed::map::rooms::Lookup;
use zootr_seed::map::shown::State;

use self::moved::Moves;
use super::sketch::RoomFloor;
use crate::nav::floors::{self, Tri};
use crate::nav::mesh::{Wall, facing_up, floor_normal, walls_with};
use crate::nav::sheets::{self, Sheet};

pub use self::auto::{Drafts, Patch};
pub use self::cut::Uncut;
pub use self::drape::{Drape, Level};
pub use self::gaps::Grower;
pub use self::holes::Holes;
pub use self::indoors::Indoors;
pub use self::mesh::{Kind, Mesh, Piece};
pub use self::outline::{Outline, Zone};
pub use self::paint::{Dab, Edge, Paint, Wet};
pub use self::skins::{SIDE, Skins};
pub use self::walked::Plans;
use self::walked::Walked;
pub use self::ways::{Fetch, Past, Place, Search, Way, aimed, comes_back};

mod auto;
mod cover;
mod cut;
mod drape;
mod file;
mod gaps;
mod holes;
mod indoors;
mod join;
mod mesh;
mod moved;
mod outline;
#[cfg(test)]
mod over_water;
mod owned;
mod paint;
mod skins;
mod walked;
mod ways;

/// What an invisible wall's mesh has in its name, one among the solid ones
/// too.
const UNSEEN: &str = "Airwall";
/// How far under a water's bottom a floor may lie and still be its bed, in
/// m, as derive has it.
const UNDER: f32 = 1.0;

/// A map's solid ground and its waters.
pub struct Ground {
    pub mesh: Mesh,
    pub waters: Vec<Sheet>,
    /// Where each of a dungeon's floors is.
    pub plans: Option<Plans>,
    /// How much room a floor needs over it, in m: the child's height, so
    /// each floor either age stands on counts.
    room: f32,
}

/// The part of a map an area's picture shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    /// `[left, top, width, depth]`, in m.
    pub frame: [f32; 4],
    /// From how low to how high, in m.
    pub heights: [f32; 2],
}

/// How far under a room plan's lowest floor and over its highest its walls
/// are still its own, in m. Past that lies the map it's under.
const ROOM: [f32; 2] = [2.0, 8.0];

impl Clip {
    /// What `area`'s picture shows of its map: the whole height of it, or
    /// for a room plan its own room, whose floor is among `rooms`. `None`
    /// for one with no picture.
    pub fn of(area: &Area, rooms: &[RoomFloor]) -> Option<Self> {
        let ys = || {
            (rooms.iter().filter(|r| r.id == area.name))
                .flat_map(|r| r.faces.iter().flatten().map(|v| v[1]))
        };
        let heights = match ys().next() {
            None => [f32::NEG_INFINITY, f32::INFINITY],
            Some(first) => [
                ys().fold(first, f32::min) - ROOM[0],
                ys().fold(first, f32::max) + ROOM[1],
            ],
        };
        Some(Self {
            frame: area.frame?,
            heights,
        })
    }

    /// Whether any of `t`'s bounds lie in it.
    fn keeps(&self, t: &Tri) -> bool {
        let [left, top, width, depth] = self.frame;
        let (lo, hi) = bounds(*t);
        let [low, high] = self.heights;
        let within = |k: usize, from: f32, to: f32| hi[k] >= from && lo[k] <= to;
        within(0, left, left + width) && within(2, top, top + depth) && within(1, low, high)
    }
}

/// A floor at a spot.
#[derive(Clone, Debug, PartialEq)]
pub struct Floor {
    pub y: f32,
    /// How steep it is, in degrees from level.
    pub slope: f32,
    /// Its collision mesh.
    pub mesh: String,
    /// `None` when it's always there.
    pub presence: Option<Presence>,
    /// The waters it lies in, the highest first.
    pub waters: Vec<Over>,
}

/// Water over a floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Over {
    /// From the floor up to its surface, in m.
    pub deep: f32,
    /// `None` when it's always there.
    pub presence: Option<Presence>,
}

/// Which triangles on `map` stay: those `clip` leaves, or in a dungeon what's
/// in its rooms. A boss's room can lie past the edge of the picture.
fn keeping<'a>(
    romfs: &Romfs,
    map: &Map,
    clip: Option<&'a Clip>,
) -> Result<impl Fn(&Tri) -> bool + Sync + use<'a>> {
    let indoors = match clip {
        Some(_) => Indoors::of(romfs, map)?,
        None => None,
    };
    Ok(move |t: &Tri| match &indoors {
        Some(rooms) => rooms.keeps(t),
        None => clip.is_none_or(|c| c.keeps(t)),
    })
}

/// `w` without what of it `keeps` leaves that only hangs over a room. What a
/// flag shows or takes away stays.
fn still(w: &Wall, keeps: impl Fn(&Tri) -> bool, walked: &Walked) -> Wall {
    if w.presence.is_some() || w.placed.is_none() {
        return w.clone();
    }
    let kept: Vec<Tri> = w.triangles.iter().copied().filter(keeps).collect();
    let hanging = walked.hanging(&kept);
    let triangles = (kept.into_iter().zip(hanging)).filter(|(_, hangs)| !hangs);
    Wall {
        triangles: triangles.map(|(t, _)| t).collect(),
        ..w.clone()
    }
}

impl Ground {
    /// Map `map`'s ground: all of it, or what `clip` leaves, in a dungeon only
    /// what's in its rooms.
    pub fn of(romfs: &Romfs, map: &MapName, clip: Option<&Clip>) -> Result<Self> {
        let opened = Map::open(romfs, map)?;
        let placed = opened.placements();
        let moves = Moves::of(map, &placed);
        let walls = walls_with(romfs, map, &placed, true)?;
        let mut solid = moves.drums(romfs, &placed)?;
        solid.extend_from_slice(&walls.solid);
        let mut solid = moves.walls(solid);
        let keeps = keeping(romfs, &opened, clip)?;
        let indoors = match clip {
            Some(_) => Lookup::of(romfs, map)?,
            None => None,
        };
        let walked = (indoors.as_ref())
            .map(|drawn| Walked::of(romfs, &opened, drawn))
            .transpose()?;
        if let Some(walked) = &walked {
            solid = par_map(&solid, |w| still(w, &keeps, walked));
        }
        let (air, seen): (Vec<&Wall>, Vec<&Wall>) =
            (solid.iter()).partition(|w| w.name.contains(UNSEEN));
        let unseen: Vec<&Wall> = walls.air.iter().chain(air).collect();
        let mut waters = moves.waters(sheets::sheets(romfs, &placed)?);
        waters.retain(|w| w.triangles.iter().any(&keeps));
        Ok(Self {
            mesh: Mesh::of(&seen, &unseen, &keeps),
            waters,
            plans: (walked.zip(indoors)).and_then(|(walked, drawn)| walked.plans(&drawn)),
            room: floors::height(romfs, true)?,
        })
    }

    /// The floors at (x, z) in any state of the map, the highest first. One
    /// with something solid too low over it for Link to stand up is no
    /// floor, unless a flag can take that away and leave the floor.
    pub fn floors(&self, x: f32, z: f32) -> Vec<Floor> {
        let opens =
            |over: &Option<Presence>, floor: &Option<Presence>| over.is_some() && over != floor;
        self.standing([x, z], &|_: Option<&Presence>| true, opens)
    }

    /// [`Self::floors`] in `state` alone.
    pub fn floors_when(&self, x: f32, z: f32, state: &impl State) -> Vec<Floor> {
        self.standing([x, z], state, |_, _| false)
    }

    /// The floors at `at` in `state`, the highest first. What
    /// `opens` over a floor (its presence, then the floor's) never blocks it.
    fn standing(
        &self,
        [x, z]: [f32; 2],
        state: &impl State,
        opens: impl Fn(&Option<Presence>, &Option<Presence>) -> bool,
    ) -> Vec<Floor> {
        (self.stood([x, z], state, opens).into_iter())
            .map(|(y, i, piece)| Floor {
                y,
                slope: slope(&self.mesh.triangle(i)),
                mesh: piece.name.clone(),
                presence: piece.presence.clone(),
                waters: self.over([x, y, z], state),
            })
            .collect()
    }

    /// [`Self::standing`]'s floors as the mesh has them: each one's height,
    /// its triangle and its piece.
    fn stood(
        &self,
        [x, z]: [f32; 2],
        state: &impl State,
        opens: impl Fn(&Option<Presence>, &Option<Presence>) -> bool,
    ) -> Vec<(f32, usize, &Piece)> {
        let mut found = self.mesh.column(x, z);
        found.retain(|(_, _, p)| {
            p.kind != Kind::Unseen && state.there(p.placed, p.presence.as_ref())
        });
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let floor = |i: usize| {
            let t = self.mesh.triangle(i);
            floor_normal(&t) && facing_up(&t)
        };
        (found.iter().enumerate())
            .filter(|(_, (_, t, piece))| piece.ridable && floor(*t))
            .filter(|&(i, (y, _, piece))| {
                !(found[..i].iter()).any(|(over, _, by)| {
                    over - y < self.room && !opens(&by.presence, &piece.presence)
                })
            })
            .map(|(_, found)| *found)
            .collect()
    }

    /// From how low to how high its floors lie, in m, but for the lowest
    /// and the highest hundredth of them: a hole under a map or a peak past
    /// it would leave the rest one color.
    pub fn spread(&self) -> [f32; 2] {
        let seen = self.mesh.pieces.iter();
        let mut floors: Vec<(f32, f32)> = seen
            .filter(|p| p.ridable && p.kind != Kind::Unseen)
            .flat_map(|p| p.triangles.clone())
            .map(|i| self.mesh.triangle(i))
            .filter(|t| floor_normal(t) && facing_up(t))
            .map(|t| {
                let area = cross(sub(t[1], t[0]), sub(t[2], t[0]))[1];
                (t.iter().map(|p| p[1]).sum::<f32>() / 3.0, area)
            })
            .collect();
        floors.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let all: f64 = floors.iter().map(|f| f64::from(f.1)).sum();
        let at = |part: f64| {
            let mut under = 0.0;
            let found = floors.iter().find(|f| {
                under += f64::from(f.1);
                under >= all * part
            });
            found.or(floors.last()).map_or(0.0, |f| f.0)
        };
        [at(0.01), at(0.99)]
    }

    /// The waters floor at `p` lies in, in `state`, the highest first.
    fn over(&self, p: [f32; 3], state: &impl State) -> Vec<Over> {
        let mut over: Vec<Over> = (self.waters.iter())
            .filter_map(|w| {
                // One raised keeps its bottom.
                let up = w.shown(state)?;
                let deep = w.surface(p[0], p[2])? + up - p[1];
                (0.0 < deep && deep <= w.deep + up + UNDER).then(|| Over {
                    deep,
                    presence: w.presence.clone(),
                })
            })
            .collect();
        over.sort_by(|a, b| b.deep.total_cmp(&a.deep));
        over
    }
}

/// How steep `t` is, in degrees from level.
fn slope([p, q, r]: &Tri) -> f32 {
    let n = cross(sub(*q, *p), sub(*r, *p));
    n[0].hypot(n[2]).atan2(n[1].abs()).to_degrees()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn flag(name: &str) -> Option<Presence> {
        Some(Presence {
            flag: name.into(),
            negated: false,
        })
    }

    /// A 10 m square facing up at height `y`, shown by `presence`.
    pub fn slab(name: &str, y: f32, presence: Option<Presence>) -> Wall {
        let [a, b, c, d] = [[0.0, 0.0], [0.0, 10.0], [10.0, 10.0], [10.0, 0.0]];
        let tri = |t: [[f32; 2]; 3]| t.map(|[x, z]| [x, y, z]);
        Wall {
            presence,
            ..Wall::new(name, vec![tri([a, b, c]), tri([a, c, d])])
        }
    }

    pub fn ground(solid: Vec<Wall>, waters: Vec<Sheet>) -> Ground {
        let solid: Vec<&Wall> = solid.iter().collect();
        Ground {
            mesh: Mesh::of(&solid, &[], |_| true),
            waters,
            plans: None,
            room: 1.5,
        }
    }

    /// A pool over the slabs, 8 m deep, its surface at `top`.
    pub fn water(top: f32, presence: Option<Presence>) -> Sheet {
        Sheet {
            name: "FakeWater".into(),
            triangles: sheets::top(([0.0; 3], [10.0, top, 10.0])),
            deep: 8.0,
            presence,
            placed: None,
        }
    }

    fn heights(ground: &Ground) -> Vec<f32> {
        ground.floors(4.0, 3.0).iter().map(|f| f.y).collect()
    }

    #[test]
    fn a_bridge_over_a_bed_is_two_floors_the_bridge_first() {
        let g = ground(
            vec![slab("bed", 100.0, None), slab("bridge", 104.0, None)],
            vec![],
        );
        assert_eq!(heights(&g), [104.0, 100.0]);
        assert_eq!(g.floors(4.0, 3.0)[0].mesh, "bridge");
        assert!(g.floors(11.0, 3.0).is_empty(), "past its edge");
    }

    #[test]
    fn a_floor_under_a_slab_too_low_to_stand_under_is_none() {
        let g = ground(
            vec![slab("bed", 100.0, None), slab("slab", 100.5, None)],
            vec![],
        );
        assert_eq!(heights(&g), [100.5]);
    }

    /// A flag can take the ice away, and the bed is a floor then.
    #[test]
    fn a_floor_under_what_a_flag_takes_away_stays() {
        let ice = |presence| slab("ice", 100.5, presence);
        let g = ground(
            vec![slab("bed", 100.0, None), ice(flag("FakeFrozen"))],
            vec![],
        );
        assert_eq!(heights(&g), [100.5, 100.0]);
        assert_eq!(g.floors(4.0, 3.0)[0].presence, flag("FakeFrozen"));
        let when = |frozen: bool| {
            let floors = g.floors_when(4.0, 3.0, &|p: Option<&Presence>| p.is_none() || frozen);
            floors.iter().map(|f| f.y).collect::<Vec<_>>()
        };
        assert_eq!((when(true), when(false)), (vec![100.5], vec![100.0]));
        // One flag shows both, so the lower is never open.
        let bed = slab("bed", 100.0, flag("FakeFrozen"));
        assert_eq!(
            heights(&ground(vec![bed, ice(flag("FakeFrozen"))], vec![])),
            [100.5]
        );
    }

    #[test]
    fn steep_ground_unridable_ground_and_ceilings_are_no_floor() {
        let steep = Wall::new(
            "cliff",
            vec![[[0.0, 90.0, 0.0], [0.0, 90.0, 10.0], [10.0, 110.0, 10.0]]],
        );
        let slick = Wall {
            ridable: false,
            ..slab("slick", 100.0, None)
        };
        let ceiling = Wall::new(
            "ceiling",
            vec![[[0.0, 90.0, 0.0], [10.0, 90.0, 0.0], [10.0, 90.0, 10.0]]],
        );
        assert!(heights(&ground(vec![steep, slick, ceiling], vec![])).is_empty());
    }

    #[test]
    fn a_floor_says_its_slope() {
        let t = [[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [10.0, 5.0, 0.0]];
        let g = ground(vec![Wall::new("ramp", vec![t])], vec![]);
        assert!((g.floors(2.0, 2.0)[0].slope - 26.565).abs() < 0.01);
    }

    /// Each water over a floor counts, and none over the bridge does.
    #[test]
    fn a_floor_says_the_waters_over_it_the_deepest_first() {
        let g = ground(
            vec![slab("bed", 100.0, None), slab("bridge", 104.0, None)],
            vec![water(101.0, None), water(102.5, flag("FakeHigh"))],
        );
        let floors = g.floors(4.0, 3.0);
        assert!(floors[0].waters.is_empty());
        let over = |deep, presence| Over { deep, presence };
        assert_eq!(
            floors[1].waters,
            [over(2.5, flag("FakeHigh")), over(1.0, None)]
        );
    }

    /// A state raises a pool, and it lies as deep as before: its bottom stays.
    #[test]
    fn a_pool_stands_as_high_as_the_state_says() {
        struct Raised(f32);
        impl State for Raised {
            fn there(&self, _: Option<u64>, _: Option<&Presence>) -> bool {
                true
            }
            fn height(&self, placed: Option<u64>) -> Option<f32> {
                (placed == Some(7)).then_some(self.0)
            }
        }
        let pool = Sheet {
            placed: Some(7),
            ..water(101.0, None)
        };
        let g = ground(
            vec![slab("bed", 90.0, None), slab("shelf", 100.0, None)],
            vec![pool],
        );
        let deep = |top| {
            let floors = g.floors_when(4.0, 3.0, &Raised(top));
            let deep = |f: &Floor| f.waters.first().map(|w| w.deep);
            [deep(&floors[0]), deep(&floors[1])]
        };
        // Its bottom is at 93, which the bed lies too far under.
        assert_eq!(deep(103.0), [Some(3.0), None]);
        assert_eq!(deep(99.0), [None, None]);
        assert_eq!(g.floors(4.0, 3.0)[0].waters[0].deep, 1.0);
    }

    /// Zora's River where Link stood (Mac, 2026-11-18): on a bank by the
    /// Gossip Stone, across from it, and in the stream, whose water is a
    /// sloping river piece.
    #[test]
    fn zoras_rivers_floors_are_where_link_stood() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let river = Ground::of(&romfs, zootr_game::known::map::ZORA_RIVER_CHILD, None).unwrap();
        for [x, y, z] in [
            [117.9, 112.1, -33.7],
            [124.6, 112.7, -44.7],
            [-10.3, 100.5, 4.0],
        ] {
            let floors = river.floors(x, z);
            let near = floors.iter().find(|f| (f.y - y).abs() < 0.2);
            assert!(near.is_some(), "{x}, {z}: {floors:?}");
        }
        let wet = |x, z| !river.floors(x, z).last().unwrap().waters.is_empty();
        assert!(wet(-10.3, 4.0) && !wet(117.9, -33.7));
    }

    /// A picture shows what reaches into it, whole, between its heights.
    #[test]
    fn a_clip_keeps_what_reaches_into_it() {
        let clip = Clip {
            frame: [9.0, -5.0, 20.0, 20.0],
            heights: [90.0, 103.0],
        };
        let far = Wall::new(
            "far",
            vec![[[0.0, 100.0, 0.0], [0.0, 100.0, 5.0], [5.0, 100.0, 0.0]]],
        );
        let walls = [
            slab("bed", 100.0, None),
            slab("roof", 104.0, None),
            far.clone(),
        ];
        let mesh = Mesh::of(&walls.iter().collect::<Vec<_>>(), &[&far], |t| {
            clip.keeps(t)
        });
        let names: Vec<&str> = mesh.pieces.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["bed"]);
        assert_eq!((mesh.points.len(), mesh.corners.len()), (4, 2));
    }

    /// A sliver of floor far under the rest doesn't count.
    #[test]
    fn a_grounds_spread_leaves_out_its_odd_floors() {
        let hole = [[0.0, 10.0, 0.0], [0.0, 10.0, 0.5], [0.5, 10.0, 0.0]];
        let g = ground(
            vec![
                Wall::new("hole", vec![hole]),
                slab("bed", 100.0, None),
                slab("bridge", 104.0, None),
            ],
            vec![],
        );
        assert_eq!(g.spread(), [100.0, 104.0]);
        assert_eq!(ground(vec![], vec![]).spread(), [0.0, 0.0]);
    }

    /// The look-up finds what's there wherever the grid's lines fall, one
    /// that nobody sees too.
    #[test]
    fn a_column_holds_every_piece_there() {
        let mesh = Mesh::of(
            &[&slab("bed", 100.0, None)],
            &[&slab("air", 103.0, None)],
            |_| true,
        );
        for at in [0.0, 2.0, 3.9, 10.0] {
            let mut names: Vec<&str> = (mesh.column(at, 1.0).iter())
                .map(|(_, _, p)| p.name.as_str())
                .collect();
            names.dedup();
            assert_eq!(names, ["bed", "air"], "{at}");
        }
        assert!(mesh.column(50.0, 1.0).is_empty());
        assert!(Mesh::default().column(0.0, 0.0).is_empty());
    }
}
