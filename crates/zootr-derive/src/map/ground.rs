//! A map's ground as Link meets it (map in 3D spec): every floor at a spot,
//! the highest first, with the water over each. It holds every state of the
//! map at once: a floor or a water a flag shows says which.

use anyhow::Result;
use ounce_formats::vec3::{cross, sub};
use ounce_romfs::Romfs;
use zootr_game::known::MapName;
use zootr_game::placed::Map;
use zootr_game::world::Presence;

use crate::nav::floors::{self, Tri};
use crate::nav::mesh::{self, Wall, WallSet, facing_up, floor_normal};
use crate::nav::sheets::{self, Sheet};

/// What an invisible wall's mesh has in its name, one among the solid ones
/// too.
const UNSEEN: &str = "Airwall";
/// How far under a water's bottom a floor may lie and still be its bed, in
/// m, as derive has it.
const UNDER: f32 = 1.0;

/// A map's solid ground and its waters.
pub struct Ground {
    /// What Link sees and stands on or bumps into: pieces and terrain.
    pub solid: WallSet,
    /// What he bumps into and doesn't see.
    pub unseen: Vec<Wall>,
    pub waters: Vec<Sheet>,
    /// How much room a floor needs over it, in m: the child's height, so
    /// each floor either age stands on counts.
    room: f32,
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

impl Ground {
    pub fn of(romfs: &Romfs, map: &MapName) -> Result<Self> {
        let placed = Map::open(romfs, map)?.placements();
        let walls = mesh::walls(romfs, map, &placed)?;
        let (unseen, solid): (Vec<Wall>, Vec<Wall>) =
            (walls.solid.iter().cloned()).partition(|w| w.name.contains(UNSEEN));
        Ok(Self {
            solid: solid.into(),
            unseen: [&walls.air[..], &unseen].concat(),
            waters: sheets::sheets(romfs, &placed)?,
            room: floors::height(romfs, true)?,
        })
    }

    /// The floors at (x, z), the highest first. One with something solid
    /// too low over it for Link to stand up is no floor, unless a flag can
    /// take that away and leave the floor.
    pub fn floors(&self, x: f32, z: f32) -> Vec<Floor> {
        let mut found = self.solid.column(x, z);
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        (found.iter().enumerate())
            .filter(|(_, (_, t, wall))| wall.ridable && floor_normal(t) && facing_up(t))
            .filter(|&(i, (y, _, wall))| {
                !(found[..i].iter()).any(|(over, _, by)| {
                    over - y < self.room && (by.presence.is_none() || by.presence == wall.presence)
                })
            })
            .map(|(_, (y, t, wall))| Floor {
                y: *y,
                slope: slope(t),
                mesh: wall.name.clone(),
                presence: wall.presence.clone(),
                waters: self.over([x, *y, z]),
            })
            .collect()
    }

    /// The waters floor at `p` lies in, the highest first.
    fn over(&self, p: [f32; 3]) -> Vec<Over> {
        let mut over: Vec<Over> = (self.waters.iter())
            .filter_map(|w| {
                let deep = w.surface(p[0], p[2])? - p[1];
                (0.0 < deep && deep <= w.deep + UNDER).then(|| Over {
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
mod tests {
    use super::*;
    use crate::nav::water::tests::placed;

    fn flag(name: &str) -> Option<Presence> {
        Some(Presence {
            flag: name.into(),
            negated: false,
        })
    }

    /// A 10 m square facing up at height `y`, shown by `presence`.
    fn slab(name: &str, y: f32, presence: Option<Presence>) -> Wall {
        let [a, b, c, d] = [[0.0, 0.0], [0.0, 10.0], [10.0, 10.0], [10.0, 0.0]];
        let tri = |t: [[f32; 2]; 3]| t.map(|[x, z]| [x, y, z]);
        Wall {
            presence,
            ..Wall::new(name, vec![tri([a, b, c]), tri([a, c, d])])
        }
    }

    fn ground(solid: Vec<Wall>, waters: Vec<Sheet>) -> Ground {
        Ground {
            solid: solid.into(),
            unseen: vec![],
            waters,
            room: 1.5,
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
        let water = |top: f32, presence| Sheet {
            presence,
            ..Sheet::of(
                &placed([5.0, top, 5.0], 0.0, [1.0; 3]),
                ([-5.0, -8.0, -5.0], [5.0, 0.0, 5.0]),
                &vec![],
            )
        };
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

    /// Zora's River where Link stood (Mac, 2026-11-18): on a bank by the
    /// Gossip Stone, across from it, and in the stream, whose water is a
    /// sloping river piece.
    #[test]
    fn zoras_rivers_floors_are_where_link_stood() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let river = Ground::of(&romfs, zootr_game::known::map::ZORA_RIVER_CHILD).unwrap();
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
}
