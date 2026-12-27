//! What's inside a dungeon's rooms, as the game's map outlines them (map in
//! 3D spec): the land over them and the rock round them would cover them
//! all. It outlines no boss's room, nor some before one, so those are what's
//! round the things the game has in them.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_formats::vec3::{bounds, dist};
use ounce_romfs::Romfs;
use zootr_game::placed::Map;
use zootr_seed::map::rooms::{Lookup, Mask};

use crate::nav::floors::Tri;

/// How far past a room's outline its walls and doorways reach, in m.
const PAST: f32 = 2.0;
/// How far past the things in a room with no outline it reaches, in m.
const BY: f32 = 4.0;
/// How far under the lowest thing in a room and over the highest it still
/// goes, in m.
const ROUND: f32 = 8.0;
/// How far apart a triangle is tried, in m.
const STEP: f32 = 0.5;

/// A dungeon's rooms.
pub struct Indoors {
    frame: [f32; 4],
    rooms: Vec<Room>,
}

/// One room: from how low to how high it goes, in m, and where.
struct Room {
    heights: [f32; 2],
    parts: Vec<Part>,
}

/// Where a room is, seen from above.
enum Part {
    /// Its outline on a floor, grown.
    Drawn(Mask),
    /// From one corner to the other, x and z.
    Round([f32; 2], [f32; 2]),
}

impl Indoors {
    /// `map`'s, none for one the game draws no rooms of.
    pub fn of(romfs: &Romfs, map: &Map) -> Result<Option<Self>> {
        let Some(drawn) = Lookup::of(romfs, map.name())? else {
            return Ok(None);
        };
        let Some(frame) = drawn.area.frame else {
            return Ok(None);
        };
        let round = |y: f32| [y - ROUND, y + ROUND];
        let mut rooms: BTreeMap<u32, Room> = BTreeMap::new();
        for (label, mask) in &drawn.masks {
            let Some(ground) = drawn.heights.ground(label) else {
                continue;
            };
            for room in mask.sizes().into_keys() {
                let at = rooms.entry(room).or_insert_with(|| Room {
                    heights: round(ground),
                    parts: vec![],
                });
                at.reach(round(ground));
                at.parts
                    .push(Part::Drawn(mask.only(room).grown(frame, PAST)));
            }
        }
        let tags = map.rooms();
        let mut undrawn: BTreeMap<u32, Vec<[f32; 3]>> = BTreeMap::new();
        for p in map.placements() {
            let Some(&room) = p.hash.and_then(|h| tags.get(&h)) else {
                continue;
            };
            match rooms.get_mut(&room) {
                Some(room) => room.reach(round(p.pose.at[1])),
                None => undrawn.entry(room).or_default().push(p.pose.at),
            }
        }
        let undrawn = undrawn.into_values().map(|things| {
            let (lo, hi) = bounds(things);
            Room {
                heights: [lo[1] - ROUND, hi[1] + ROUND],
                parts: vec![Part::Round(
                    [lo[0] - BY, lo[2] - BY],
                    [hi[0] + BY, hi[2] + BY],
                )],
            }
        });
        Ok(Some(Self {
            frame,
            rooms: rooms.into_values().chain(undrawn).collect(),
        }))
    }

    /// The part of the map its rooms are in, `[left, top, width, depth]` in
    /// m: its picture's frame, and what of a room with no outline is past it.
    pub(super) fn frame(&self) -> [f32; 4] {
        let [x, z, w, d] = self.frame;
        let (mut lo, mut hi) = ([x, z], [x + w, z + d]);
        for part in self.rooms.iter().flat_map(|r| &r.parts) {
            if let Part::Round(from, to) = part {
                for k in 0..2 {
                    lo[k] = lo[k].min(from[k]);
                    hi[k] = hi[k].max(to[k]);
                }
            }
        }
        [lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1]]
    }

    /// Whether `p` is in a room with no outline.
    pub(super) fn undrawn(&self, [x, y, z]: [f32; 3]) -> bool {
        let mut round = (self.rooms.iter()).filter(|r| matches!(r.parts[..], [Part::Round(..)]));
        round.any(|r| {
            (r.heights[0]..=r.heights[1]).contains(&y) && r.parts[0].holds(self.frame, [x, z])
        })
    }

    /// Whether some of `t` is in a room.
    pub fn keeps(&self, t: &Tri) -> bool {
        let (lo, hi) = bounds(*t);
        let near: Vec<&Part> = (self.rooms.iter())
            .filter(|r| hi[1] >= r.heights[0] && lo[1] <= r.heights[1])
            .flat_map(|r| &r.parts)
            .collect();
        let inside = |p| near.iter().any(|part| part.holds(self.frame, p));
        !near.is_empty() && spots(t).any(inside)
    }
}

impl Room {
    /// Stretches it to go from `low` to `high`.
    fn reach(&mut self, [low, high]: [f32; 2]) {
        let [from, to] = self.heights;
        self.heights = [from.min(low), to.max(high)];
    }
}

impl Part {
    fn holds(&self, frame: [f32; 4], [x, z]: [f32; 2]) -> bool {
        match self {
            Self::Drawn(mask) => mask.room_at(frame, x, z).is_some(),
            Self::Round(lo, hi) => (lo[0]..=hi[0]).contains(&x) && (lo[1]..=hi[1]).contains(&z),
        }
    }
}

/// Spots of `t` seen from above, none of it further than [`STEP`] from one.
pub(super) fn spots([a, b, c]: &Tri) -> impl Iterator<Item = [f32; 2]> {
    let longest = dist(*a, *b).max(dist(*b, *c)).max(dist(*c, *a));
    let n = (longest / STEP).ceil().max(1.0) as usize;
    (0..=n).flat_map(move |i| {
        (0..=n - i).map(move |j| {
            let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
            [0, 2].map(|k| a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k]))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::checks::CHEST;
    use zootr_game::game::dev_dump;
    use zootr_game::known::{MapName, map};

    /// A flat triangle about 1 m wide, its corner at (x, y, z).
    fn at(x: f32, y: f32, z: f32) -> Tri {
        [[x, y, z], [x, y, z + 1.0], [x + 1.0, y, z]]
    }

    /// One room drawn 4 m wide in the middle of a 12 m frame, on two floors'
    /// worth of height, and one that's a box.
    fn indoors() -> Indoors {
        let inside: Vec<bool> = (0..144)
            .map(|i| (4..8).contains(&(i % 12)) && (4..8).contains(&(i / 12)))
            .collect();
        let frame = [0.0, 0.0, 12.0, 12.0];
        let drawn = Mask::of_one(12, &inside).grown(frame, 1.0);
        let room = |heights, part| Room {
            heights,
            parts: vec![part],
        };
        Indoors {
            frame,
            rooms: vec![
                room([90.0, 110.0], Part::Drawn(drawn)),
                room([200.0, 210.0], Part::Round([0.0, 0.0], [2.0, 2.0])),
            ],
        }
    }

    #[test]
    fn whats_in_a_room_stays_and_the_land_round_it_goes() {
        let rooms = indoors();
        assert!(rooms.keeps(&at(5.0, 100.0, 5.0)));
        assert!(rooms.keeps(&at(8.5, 100.0, 5.0)), "its wall");
        assert!(!rooms.keeps(&at(10.0, 100.0, 5.0)), "past its wall");
        assert!(!rooms.keeps(&at(5.0, 120.0, 5.0)), "the land over it");
        assert!(rooms.keeps(&at(1.0, 205.0, 1.0)), "a boss's room");
        assert!(!rooms.keeps(&at(1.0, 100.0, 1.0)), "under a boss's room");
        // Its corners are all outside, and its middle isn't.
        let wide = [[0.0, 100.0, 6.0], [12.0, 100.0, 5.0], [12.0, 100.0, 7.0]];
        assert!(rooms.keeps(&wide));
    }

    /// The game outlines no boss's room, which is a box instead. Outdoors has
    /// no rooms to go by.
    #[test]
    fn a_dungeons_chests_are_all_in_its_rooms() {
        let Some(romfs) = dev_dump() else { return };
        let open = |name: &MapName| Map::open(&romfs, name).unwrap();
        let temple = open(map::FOREST_TEMPLE);
        let rooms = Indoors::of(&romfs, &temple).unwrap().unwrap();
        assert!(
            rooms
                .rooms
                .iter()
                .any(|r| matches!(r.parts[0], Part::Round(..)))
        );
        let tags = temple.rooms();
        let chests: Vec<_> = (temple.placements().into_iter())
            .filter(|p| p.name.starts_with(CHEST))
            .filter(|p| p.hash.is_some_and(|h| tags.contains_key(&h)))
            .collect();
        assert!(chests.len() > 5);
        for p in chests {
            let [x, y, z] = p.pose.at;
            assert!(rooms.keeps(&at(x, y, z)), "{} at {x}, {y}, {z}", p.name);
        }
        assert!(
            Indoors::of(&romfs, &open(map::ZORA_RIVER_CHILD))
                .unwrap()
                .is_none()
        );
    }
}
