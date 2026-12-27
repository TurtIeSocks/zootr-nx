//! The pieces the game's own code moves ([`Moved`]), each where it's placed
//! and where it ends up: what shows either says which.

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_game::known::MapName;
use zootr_game::placed::Placement;
use zootr_game::world::Presence;
use zootr_seed::map::moved::{Moved, Then};

use crate::nav::floors::Tri;
use crate::nav::mesh::Wall;
use crate::nav::shape::{Solid, parts_of};
use crate::nav::sheets::Sheet;

/// What the mesh of a corridor ends with that Link walks whichever way it's
/// drawn, and the one that's only there once it's twisted. Neither turns with
/// the room.
const STRAIGHT: &str = "__Straight";
const TWIST: &str = "__Twist";

/// The spots of the pieces of a map that move, by their hashes.
pub struct Moves(HashMap<u64, ([f32; 3], &'static Moved)>);

/// One of a piece's two places.
type Place = (Vec<Tri>, Presence);

impl Moves {
    pub fn of(map: &MapName, placed: &[Placement]) -> Self {
        let on = |p: &Placement| {
            let hash = p.hash?;
            let piece = Moved::on(map.get()).find(|m| m.piece.hash() == hash)?;
            Some((hash, (p.pose.at, piece)))
        };
        Self(placed.iter().filter_map(on).collect())
    }

    /// Whether the piece `placed` does.
    pub fn moves(&self, placed: u64) -> bool {
        self.0.contains_key(&placed)
    }

    /// `triangles` of the piece `placed`, where it's placed and where it
    /// ends up: none where it doesn't move.
    fn places(&self, placed: Option<u64>, triangles: &[Tri]) -> Option<Vec<Place>> {
        let (at, piece) = self.0.get(&placed?)?;
        let still = (piece.then != Then::Comes).then(|| (triangles.to_vec(), piece.shown(false)));
        let moved: Option<Vec<Tri>> = (triangles.iter())
            .map(|t| {
                let [a, b, c] = t.map(|p| piece.at(p, *at));
                Some([a?, b?, c?])
            })
            .collect();
        let moved = moved.map(|t| (t, piece.shown(true)));
        Some(still.into_iter().chain(moved).collect())
    }

    /// `walls`, with each piece that moves in both of its places.
    pub fn walls(&self, walls: Vec<Wall>) -> Vec<Wall> {
        (walls.into_iter())
            .flat_map(|w| {
                if w.name.ends_with(STRAIGHT) {
                    return vec![w];
                }
                if w.name.ends_with(TWIST) {
                    let piece = w.placed.and_then(|p| self.0.get(&p));
                    let presence = piece.map(|(_, piece)| piece.shown(true));
                    return vec![Wall { presence, ..w }];
                }
                match self.places(w.placed, &w.triangles) {
                    None => vec![w],
                    Some(places) => (places.into_iter())
                        .map(|(triangles, presence)| Wall {
                            ridable: w.ridable,
                            presence: Some(presence),
                            placed: w.placed,
                            ..Wall::new(&w.name, triangles)
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// [`Self::walls`] for `waters`.
    pub fn waters(&self, waters: Vec<Sheet>) -> Vec<Sheet> {
        (waters.into_iter())
            .flat_map(|w| match self.places(w.placed, &w.triangles) {
                None => vec![w],
                Some(places) => (places.into_iter())
                    .map(|(triangles, presence)| Sheet {
                        triangles,
                        presence: Some(presence),
                        ..w.clone()
                    })
                    .collect(),
            })
            .collect()
    }

    /// Those of `placed` whose body is a drum, as Link stands on them.
    pub fn drums(&self, romfs: &Romfs, placed: &[Placement]) -> Result<Vec<Wall>> {
        let mut out = vec![];
        for p in placed {
            let moved = p.hash.and_then(|h| self.0.get(&h));
            let Some(top) = moved.and_then(|(_, piece)| piece.drum) else {
                continue;
            };
            let wide = |s: &Solid| s.ring.iter().map(|[x, _]| *x).fold(f32::MIN, f32::max);
            let body = (parts_of(romfs, p)?.into_iter()).max_by(|a, b| wide(a).total_cmp(&wide(b)));
            out.extend(body.map(|body| Wall {
                placed: p.hash,
                ..Wall::new(&p.name, drum(&body, p.pose.at[1] + top))
            }));
        }
        Ok(out)
    }
}

/// `body`'s top and sides, its top at `high`.
fn drum(body: &Solid, high: f32) -> Vec<Tri> {
    let at = |[x, z]: [f32; 2], y: f32| [x, y, z];
    let ring = &body.ring;
    let edges = ring.iter().zip(ring.iter().cycle().skip(1));
    let sides = edges.flat_map(|(a, b)| {
        let [a, b, under_a, under_b] = [
            at(*a, high),
            at(*b, high),
            at(*a, body.low),
            at(*b, body.low),
        ];
        [[a, under_a, b], [b, under_a, under_b]]
    });
    let top = (1..ring.len().saturating_sub(1))
        .map(|i| [ring[0], ring[i + 1], ring[i]].map(|p| at(p, high)));
    top.chain(sides).collect()
}

#[cfg(test)]
mod tests {
    use zootr_game::known::map;
    use zootr_seed::map::shown::Shown;

    use super::super::Ground;

    /// How near a reading the ground has to be, in m.
    const NEAR: f32 = 0.25;

    fn shown(states: &[(&str, u32)], water: Option<u32>) -> Shown {
        Shown {
            states: states.iter().map(|(f, s)| (f.to_string(), *s)).collect(),
            water,
            ..Shown::default()
        }
    }

    /// The floor Link comes down on at (x, z) from `from` up, in `state`.
    fn lands(ground: &Ground, state: &Shown, [x, from, z]: [f32; 3]) -> Option<f32> {
        let floors = ground.floors_when(x, z, state);
        floors.iter().map(|f| f.y).find(|y| *y < from)
    }

    fn agree(ground: &Ground, state: &Shown, read: &[([f32; 3], f32)]) {
        let off: Vec<_> = (read.iter())
            .map(|(at, y)| (at, y, lands(ground, state, *at)))
            .filter(|(_, y, got)| got.is_none_or(|got| (*y - got).abs() >= NEAR))
            .collect();
        assert!(off.is_empty(), "at, read, ours: {off:?}");
    }

    /// Where Link landed (2026-12-27): on each web, and on the pillar in both
    /// its places. Gone, each leaves a hole.
    #[test]
    fn the_webs_and_the_pillar_hold_link_until_theyre_gone() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let deku = Ground::of(&romfs, map::INSIDE_THE_DEKU_TREE, None).unwrap();
        let (lobby, basement) = ([-0.1, 101.0, 0.0], [-28.8, 81.0, 0.0]);
        agree(
            &deku,
            &shown(&[("1F", 1), ("B1", 1)], None),
            &[(lobby, 99.17), (basement, 79.14)],
        );
        let gone = shown(&[("1F", 0), ("B1", 0)], None);
        assert!(lands(&deku, &gone, lobby).is_none_or(|y| y < 80.0));
        assert!(lands(&deku, &gone, basement).is_none_or(|y| y < 56.0));
        let fire = Ground::of(&romfs, map::FIRE_TEMPLE, None).unwrap();
        let over = [-25.5, 148.0, 0.0];
        agree(&fire, &shown(&[("1F", 1)], None), &[(over, 105.18)]);
        agree(&fire, &shown(&[("1F", 0)], None), &[(over, 145.9)]);
    }

    /// Where Link landed in the rooms the Forest Temple's corridors end in,
    /// under each value of their flags (2026-12-27). As placed, the west one
    /// has a hole in its floor: turned, the east one does.
    #[test]
    fn a_twisted_corridor_turns_the_room_it_ends_in() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let forest = Ground::of(&romfs, map::FOREST_TEMPLE, None).unwrap();
        let west = [
            ([-60.0, 130.0, -58.0], 128.5),
            ([-60.0, 123.0, -58.0], 121.7),
            ([-52.0, 130.0, -57.0], 118.7),
        ];
        let west_turned = [
            ([-60.0, 130.0, -58.0], 118.7),
            ([-61.0, 130.0, -62.0], 118.7),
            ([-52.0, 130.0, -60.0], 124.6),
            ([-56.5, 130.0, -60.0], 124.6),
        ];
        let east = [([56.5, 125.0, -54.0], 124.5), ([60.0, 124.0, -58.0], 122.5)];
        let east_turned = [([60.0, 130.0, -58.0], 118.7), ([53.2, 122.0, -56.2], 118.7)];
        let (west_hole, east_hole) = ([-56.5, 120.0, -60.0], [60.5, 120.0, -63.0]);
        for (state, west, east, holes) in [
            (0, &west[..], &east[..], [true, false]),
            (1, &west, &east_turned, [true, true]),
            (2, &west_turned, &east, [false, false]),
            (3, &west_turned, &east_turned, [false, true]),
        ] {
            let state = shown(&[("2F", state)], None);
            agree(&forest, &state, west);
            agree(&forest, &state, east);
            let open = [west_hole, east_hole]
                .map(|at| lands(&forest, &state, at).is_none_or(|y| y < 118.0));
            assert_eq!(open, holes, "{state:?}");
        }
    }

    #[test]
    fn the_lift_comes_down() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let spirit = Ground::of(&romfs, map::SPIRIT_TEMPLE, None).unwrap();
        let over = [0.0, 154.0, -54.7];
        agree(&spirit, &shown(&[("3F", 1)], None), &[(over, 153.1)]);
        agree(&spirit, &shown(&[("3F", 2)], None), &[(over, 133.9)]);
    }

    /// Where the water stood at each level (2026-12-12 and 27): in the pit
    /// east of the tower, on the sand west of it, dry at the lowest, and in
    /// the Stinger's room before and after its switch.
    #[test]
    fn the_water_temples_waters_stand_as_seen() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let water = Ground::of(&romfs, map::WATER_TEMPLE, None).unwrap();
        let top = |[x, z]: [f32; 2], level: u32, stinger: u32| {
            let floors = water.floors_when(x, z, &shown(&[("1F", stinger)], Some(level)));
            floors
                .iter()
                .find_map(|f| Some(f.y + f.waters.first()?.deep))
        };
        let (pit, sand, room) = ([8.0, -8.0], [-10.0, 8.0], [-6.0, -114.2]);
        for (at, level, stinger, seen) in [
            (pit, 1, 0, Some(96.6)),
            (pit, 2, 0, Some(111.0)),
            (pit, 3, 0, Some(118.9)),
            (sand, 1, 0, None),
            (sand, 2, 0, Some(111.0)),
            (sand, 3, 0, Some(118.9)),
            (room, 1, 0, Some(96.0)),
            (room, 1, 1, Some(99.9)),
        ] {
            let top = top(at, level, stinger);
            let near = match (top, seen) {
                (Some(top), Some(seen)) => (top - seen).abs() < 0.05,
                (top, seen) => top == seen,
            };
            assert!(near, "{at:?}, L{level}, S{stinger}: {top:?}, not {seen:?}");
        }
    }
}
