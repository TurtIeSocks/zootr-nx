//! The game's own dungeon rooms, from each floor's room mask: the R8G8
//! picture beside the floor's art that the pause map reveals room by room.
//! Its red is 255 minus the room's number, 0 outside every room. The game
//! fills a mask's unused canvas with 255 too, room 0's value, and reads it
//! only under painted floor: so a texel counts only where the floor's
//! `_Back` silhouette is painted.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;

use anyhow::Result;
use ounce_formats::{Texture, paths};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::art::{Area, DungeonFloors, Floor};
use crate::known::MapName;

/// What a mask texel holds where no room is.
const NONE: u8 = u8::MAX;
/// Patches of one room smaller than this, in texels, are scaling noise
/// where two rooms meet (about 40 texels on a floor, of stray values).
const SPECK: usize = 16;
/// How far a simplified outline may stray from the texels' edges, in
/// texels: it smooths their staircase.
const STRAY: f32 = 0.75;

/// One floor's mask: each texel's room, [`NONE`] where there's none.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub width: usize,
    pub height: usize,
    cells: Vec<u8>,
}

/// A room as the map draws it, in m over its dungeon's frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GameRoom {
    /// The game's number for it, as `DungeonRoom` counts.
    pub room: u32,
    /// Its name in logic's rooms, when logic has it.
    pub name: Option<String>,
    /// Its outline: one ring of x, z points or more, holes included.
    /// Drawn even-odd.
    pub outline: Vec<Vec<[f32; 2]>>,
    /// Where its label goes: its texel farthest from its edge.
    pub label: [f32; 2],
}

/// One step along a room's edge, texel corner to corner.
type Edge = ([u32; 2], [u32; 2]);

/// Each dungeon's floors' masks, by its picture name, then floor label.
pub type Masks = BTreeMap<String, BTreeMap<String, Mask>>;

/// Each dungeon's floors' rooms, by its picture name, then floor label.
pub type Rooms = BTreeMap<String, BTreeMap<String, Vec<GameRoom>>>;

impl Mask {
    /// `mask` read where `back` is painted, speckles dropped.
    pub fn new(mask: &Texture, back: &Texture) -> Self {
        let (width, height) = (mask.width, mask.height);
        let (bw, bh) = (back.width, back.height);
        let painted = |x: usize, y: usize| {
            let (bx, by) = (
                (2 * x + 1) * bw / (2 * width),
                (2 * y + 1) * bh / (2 * height),
            );
            back.rgba[(by * bw + bx) * 4 + 3] > 0
        };
        let cells = (0..width * height)
            .map(|i| {
                let red = mask.rgba[i * 4];
                match red > 0 && painted(i % width, i / width) {
                    true => u8::MAX - red,
                    false => NONE,
                }
            })
            .collect();
        let mut out = Mask {
            width,
            height,
            cells,
        };
        out.drop_specks();
        out
    }

    /// A mask `width` wide of one room, number 0, on the texels `inside`.
    pub fn of_one(width: usize, inside: &[bool]) -> Self {
        Mask {
            width,
            height: inside.len() / width,
            cells: inside.iter().map(|&i| if i { 0 } else { NONE }).collect(),
        }
    }

    /// The room at texel `x`, `y`.
    pub fn room(&self, x: usize, y: usize) -> Option<u32> {
        let cell = *self
            .cells
            .get(y * self.width + x)
            .filter(|_| x < self.width)?;
        (cell != NONE).then_some(u32::from(cell))
    }

    /// The room at `x`, `z` in m, over `frame` (`[left, top, width,
    /// depth]`, the pictures' own).
    pub fn room_at(&self, frame: [f32; 4], x: f32, z: f32) -> Option<u32> {
        let px = (x - frame[0]) / frame[2] * self.width as f32;
        let py = (z - frame[1]) / frame[3] * self.height as f32;
        if px < 0.0 || py < 0.0 {
            return None;
        }
        self.room(px as usize, py as usize)
    }

    /// The texels each room holds, by room.
    pub fn sizes(&self) -> BTreeMap<u32, usize> {
        let mut out = BTreeMap::new();
        for &c in self.cells.iter().filter(|&&c| c != NONE) {
            *out.entry(u32::from(c)).or_default() += 1;
        }
        out
    }

    /// Clears each patch of one room smaller than [`SPECK`].
    fn drop_specks(&mut self) {
        let mut seen = vec![false; self.cells.len()];
        for start in 0..self.cells.len() {
            if seen[start] || self.cells[start] == NONE {
                continue;
            }
            let patch = self.patch(start, &mut seen);
            if patch.len() < SPECK {
                patch.into_iter().for_each(|i| self.cells[i] = NONE);
            }
        }
    }

    /// The texels joined edge to edge with `start` holding its room.
    fn patch(&self, start: usize, seen: &mut [bool]) -> Vec<usize> {
        let room = self.cells[start];
        let (mut out, mut queue) = (vec![], VecDeque::from([start]));
        seen[start] = true;
        while let Some(i) = queue.pop_front() {
            out.push(i);
            for n in self.beside(i) {
                if !seen[n] && self.cells[n] == room {
                    seen[n] = true;
                    queue.push_back(n);
                }
            }
        }
        out
    }

    /// The texels edge to edge with texel `i`.
    fn beside(&self, i: usize) -> impl Iterator<Item = usize> {
        let (x, y, w, h) = (i % self.width, i / self.width, self.width, self.height);
        [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ]
        .into_iter()
        .flatten()
    }

    /// Each room's outline and label point, in m over `frame`.
    pub fn rooms(&self, frame: [f32; 4]) -> Vec<GameRoom> {
        self.traced(frame, STRAY)
    }

    /// [`Mask::rooms`], each outline within `stray` texels of the edges.
    pub fn traced(&self, frame: [f32; 4], stray: f32) -> Vec<GameRoom> {
        let metres = |[x, y]: [f32; 2]| {
            [
                frame[0] + x / self.width as f32 * frame[2],
                frame[1] + y / self.height as f32 * frame[3],
            ]
        };
        let labels = self.label_points();
        (self.edges().into_iter())
            .map(|(room, edges)| GameRoom {
                room: u32::from(room),
                name: None,
                outline: (rings(edges).into_iter())
                    .map(|r| simplify(&r, stray).into_iter().map(metres).collect())
                    .collect(),
                label: metres(labels[&room]),
            })
            .collect()
    }

    /// Each room's edges between its texels and the rest, texel corners
    /// from one to the next, its texels on their left.
    fn edges(&self) -> BTreeMap<u8, Vec<Edge>> {
        let mut out: BTreeMap<u8, Vec<_>> = BTreeMap::new();
        let other = |x: i64, y: i64, room: u8| {
            x < 0
                || y < 0
                || x >= self.width as i64
                || y >= self.height as i64
                || self.cells[y as usize * self.width + x as usize] != room
        };
        for (i, &room) in self.cells.iter().enumerate() {
            if room == NONE {
                continue;
            }
            let (x, y) = ((i % self.width) as u32, (i / self.width) as u32);
            let (xi, yi) = (i64::from(x), i64::from(y));
            let edges = out.entry(room).or_default();
            if other(xi, yi - 1, room) {
                edges.push(([x + 1, y], [x, y]));
            }
            if other(xi - 1, yi, room) {
                edges.push(([x, y], [x, y + 1]));
            }
            if other(xi, yi + 1, room) {
                edges.push(([x, y + 1], [x + 1, y + 1]));
            }
            if other(xi + 1, yi, room) {
                edges.push(([x + 1, y + 1], [x + 1, y]));
            }
        }
        out
    }

    /// Each room's texel farthest from any other room's or none's, at its
    /// centre: a two-pass chamfer distance over the mask.
    fn label_points(&self) -> HashMap<u8, [f32; 2]> {
        let (w, h) = (self.width, self.height);
        let mut far = vec![u32::MAX / 2; w * h];
        let edge = |i: usize| {
            let (x, y) = (i % w, i / w);
            x == 0 || y == 0 || x + 1 == w || y + 1 == h
        };
        for (i, far) in far.iter_mut().enumerate() {
            if self.cells[i] == NONE || edge(i) {
                *far = 0;
            } else if self.beside(i).any(|n| self.cells[n] != self.cells[i]) {
                *far = 1;
            }
        }
        for i in 0..w * h {
            if i % w > 0 {
                far[i] = far[i].min(far[i - 1] + 1);
            }
            if i >= w {
                far[i] = far[i].min(far[i - w] + 1);
            }
        }
        for i in (0..w * h).rev() {
            if i % w + 1 < w {
                far[i] = far[i].min(far[i + 1] + 1);
            }
            if i + w < w * h {
                far[i] = far[i].min(far[i + w] + 1);
            }
        }
        let mut best: HashMap<u8, (u32, usize)> = HashMap::new();
        for (i, &room) in self.cells.iter().enumerate().filter(|(_, c)| **c != NONE) {
            let had = best.entry(room).or_insert((0, i));
            if far[i] > had.0 {
                *had = (far[i], i);
            }
        }
        (best.into_iter())
            .map(|(room, (_, i))| (room, [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5]))
            .collect()
    }
}

/// `edges` joined end to start into closed rings.
fn rings(edges: Vec<Edge>) -> Vec<Vec<[f32; 2]>> {
    let mut from: HashMap<[u32; 2], Vec<[u32; 2]>> = HashMap::new();
    for (a, b) in edges {
        from.entry(a).or_default().push(b);
    }
    let mut out = vec![];
    while let Some(&start) = from.keys().next() {
        let mut ring = vec![start];
        let mut at = start;
        loop {
            let next = match from.get_mut(&at) {
                Some(ends) => ends.pop(),
                None => None,
            };
            if from.get(&at).is_some_and(Vec::is_empty) {
                from.remove(&at);
            }
            let Some(next) = next else { break };
            if next == start {
                break;
            }
            ring.push(next);
            at = next;
        }
        out.push(ring.iter().map(|p| [p[0] as f32, p[1] as f32]).collect());
    }
    out
}

/// `ring` with every point closer than `stray` to the line its
/// neighbours kept make dropped (Douglas-Peucker, the ring split at its
/// first point and its farthest).
fn simplify(ring: &[[f32; 2]], stray: f32) -> Vec<[f32; 2]> {
    if ring.len() < 4 {
        return ring.to_vec();
    }
    // Its lowest point is a true corner: it starts there and is kept.
    let low = (0..ring.len())
        .min_by(|&a, &b| ring[a].partial_cmp(&ring[b]).expect("no NaN"))
        .unwrap_or(0);
    let ring: Vec<[f32; 2]> = ring[low..].iter().chain(&ring[..low]).copied().collect();
    let far = (1..ring.len())
        .max_by(|&a, &b| dist(ring[0], ring[a]).total_cmp(&dist(ring[0], ring[b])))
        .unwrap_or(1);
    let mut keep = vec![false; ring.len()];
    keep[0] = true;
    keep[far] = true;
    let mut closed = ring.clone();
    closed.push(ring[0]);
    let mut keep_closed = keep.clone();
    keep_closed.push(true);
    mark(&closed, 0, far, stray, &mut keep_closed);
    mark(&closed, far, ring.len(), stray, &mut keep_closed);
    (0..ring.len())
        .filter(|&i| keep_closed[i])
        .map(|i| ring[i])
        .collect()
}

/// Keeps the farthest point between `a` and `b` from their line when it
/// strays past `stray`, and does the same on either side of it.
fn mark(points: &[[f32; 2]], a: usize, b: usize, stray: f32, keep: &mut [bool]) {
    if b <= a + 1 {
        return;
    }
    let (p, q) = (points[a], points[b]);
    let off = |r: [f32; 2]| {
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let len = dx.hypot(dy);
        match len > 0.0 {
            true => ((r[0] - p[0]) * dy - (r[1] - p[1]) * dx).abs() / len,
            false => dist(p, r),
        }
    };
    let (i, d) = ((a + 1)..b)
        .map(|i| (i, off(points[i])))
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .expect("a point between");
    if d > stray {
        keep[i] = true;
        mark(points, a, i, stray, keep);
        mark(points, i, b, stray, keep);
    }
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Where the dungeon floors' pictures lie in the dump.
const DUNGEON: &str = "UI/CustomTex/Map/Dungeon/";

/// A dump path's picture name: its file's, up to its extensions.
fn picture_name(path: &str) -> &str {
    paths::stem(path)
}

/// Every dungeon floor picture's name in the dump.
pub fn dungeon_pictures(romfs: &Romfs, game: &Path) -> Result<Vec<String>> {
    let mut out = vec![];
    crate::game::each_where(
        romfs,
        game,
        |p| p.contains(DUNGEON),
        |path, _| {
            out.push(picture_name(&path).to_owned());
            Ok(())
        },
    )?;
    out.sort();
    Ok(out)
}

/// A floor's mask, its own or its first state's (every state's mask is
/// the same but for edge texels), and the silhouette it's read under,
/// its first variant's.
fn pair(dungeon: &str, floor: &Floor) -> ([String; 2], Option<String>) {
    let label = &floor.label;
    let masks = [
        format!("{dungeon}_{label}_Alpha"),
        format!("{dungeon}_{label}_State00_Alpha"),
    ];
    let back = (floor.layers.iter())
        .find(|l| l.ends_with("_Back"))
        .cloned();
    (masks, back)
}

/// Each dungeon's floors' masks, by its picture name, then floor label,
/// read in one walk of the dump. A floor without a mask or a silhouette
/// has none.
pub fn masks(romfs: &Romfs, game: &Path, floors: &DungeonFloors) -> Result<Masks> {
    // Each wanted picture's floor: a mask or a silhouette.
    let mut wanted: HashMap<String, (&str, &str, bool)> = HashMap::new();
    for (dungeon, floors) in floors {
        for floor in floors {
            let (masks, back) = pair(dungeon, floor);
            let Some(back) = back else { continue };
            wanted.insert(back, (dungeon, &floor.label, false));
            for m in masks {
                wanted.insert(m, (dungeon, &floor.label, true));
            }
        }
    }
    type Halves = (Option<Texture>, Option<Texture>);
    let mut halves: HashMap<(&str, &str), Halves> = HashMap::new();
    let mut out = Masks::new();
    let keep = |p: &str| p.contains(DUNGEON) && wanted.contains_key(picture_name(p));
    crate::game::each_where(romfs, game, keep, |path, data| {
        let name = picture_name(&path);
        let &(dungeon, label, is_mask) = &wanted[name];
        let data = romfs.dicts().decompress(&path, &data)?;
        let Some(texture) = ounce_formats::textures_named(&data, |n| n == name)?.pop() else {
            return Ok(());
        };
        let half = halves.entry((dungeon, label)).or_default();
        match is_mask {
            true => half.0 = Some(texture),
            false => half.1 = Some(texture),
        }
        if let (Some(mask), Some(back)) = half {
            let mask = Mask::new(mask, back);
            halves.remove(&(dungeon, label));
            let floors = out.entry(dungeon.to_owned()).or_default();
            floors.insert(label.to_owned(), mask);
        }
        Ok(())
    })?;
    Ok(out)
}

/// Every dungeon area with its drawn floors (every variant), from the dump's
/// own picture names: what the map draws, with no bake.
pub fn drawn(romfs: &Romfs, game: &Path) -> Result<(Vec<Area>, DungeonFloors)> {
    let names = dungeon_pictures(romfs, game)?;
    let mut areas = super::art::areas(romfs, game)?;
    let floors = super::art::drawn_floors(&mut areas, &names);
    areas.retain(|a| a.dungeon);
    Ok((areas, floors))
}

/// A placement its data puts in a room, and the room the mask holds
/// under it.
#[derive(Clone, Debug)]
pub struct Landing {
    pub name: String,
    pub hash: u64,
    /// Its room, from its `DefaultDungeonRoomIndex`.
    pub room: u32,
    /// The floor the pause map shows it on.
    pub floor: String,
    pub found: Option<u32>,
}

impl Landing {
    pub fn lands(&self) -> bool {
        self.found == Some(self.room)
    }
}

/// What its room says little of the mask about: a door or shutter between
/// two rooms, a wall closing one, a counter (of enemies, of silver rupees)
/// that stands anywhere, being no thing at all.
const EDGES: [&str; 4] = ["Door", "Wall", "Shutter", "Counter"];

/// Each placement of the dungeon on `map` that its data puts in a room,
/// doors and walls aside, with the room `masks` (its floors') hold under
/// it, over `frame`. Its floor is the one the pause map shows there.
pub fn landings(
    romfs: &Romfs,
    map: &MapName,
    frame: [f32; 4],
    masks: &BTreeMap<String, Mask>,
    floors: &super::pins::Floors,
) -> Result<Vec<Landing>> {
    let rooms = crate::placed::rooms_in(romfs, map)?;
    let placed = crate::placed::placements_in(romfs, map)?;
    Ok((placed.into_iter())
        .filter(|p| !EDGES.iter().any(|e| p.name.contains(e)))
        .filter_map(|p| {
            let hash = p.hash?;
            let room = *rooms.get(&hash)?;
            let [x, y, z] = p.pose.at;
            let floor = floors.shown(room as i32, y);
            let found = masks.get(&floor).and_then(|m| m.room_at(frame, x, z));
            Some(Landing {
                name: p.name,
                hash,
                room,
                floor,
                found,
            })
        })
        .collect())
}

/// One dungeon map's rooms by where a point stands: its floors' masks over
/// its frame, a point's floor by its height.
pub struct Lookup {
    pub area: Area,
    /// Its drawn floors, every variant.
    pub floors: Vec<Floor>,
    pub masks: BTreeMap<String, Mask>,
    pub heights: super::pins::Floors,
}

impl Lookup {
    /// `map`'s, or none for a map with no drawn floors, frame or heights.
    pub fn of(romfs: &Romfs, game: &Path, map: &MapName) -> Result<Option<Self>> {
        let (areas, mut floors) = drawn(romfs, game)?;
        let area = areas
            .into_iter()
            .find(|a| a.maps[0].as_deref() == Some(map.get()));
        let heights = super::pins::dungeon_floors(romfs, game)?.remove(map.get());
        let (Some(area), Some(heights)) = (area.filter(|a| a.frame.is_some()), heights) else {
            return Ok(None);
        };
        let dungeon = area.pictures[0].clone();
        let floors = floors.remove(&dungeon).unwrap_or_default();
        let only = BTreeMap::from([(dungeon.clone(), floors.clone())]);
        let masks = masks(romfs, game, &only)?.remove(&dungeon);
        Ok(Some(Self {
            area,
            floors,
            masks: masks.unwrap_or_default(),
            heights,
        }))
    }

    /// The room under `p`, on the floor its height stands on.
    pub fn room(&self, p: [f32; 3]) -> Option<u32> {
        let frame = self.area.frame?;
        self.masks
            .get(&self.heights.at(p[1]))?
            .room_at(frame, p[0], p[2])
    }

    /// The room under `p`, else the one most of the nearest ring round it
    /// finds, within `reach` in m: a doorway or a wall's top stands on the
    /// unpainted edge between two rooms.
    pub fn near(&self, p: [f32; 3], reach: f32) -> Option<u32> {
        const STEP: f32 = 0.25;
        let most = |r: f32| {
            let mut seen: BTreeMap<u32, usize> = BTreeMap::new();
            for room in ring(p, r, 16).filter_map(|q| self.room(q)) {
                *seen.entry(room).or_default() += 1;
            }
            seen.into_iter()
                .max_by_key(|&(_, n)| n)
                .map(|(room, _)| room)
        };
        let rings = (1..=(reach / STEP) as usize).map(|i| i as f32 * STEP);
        self.room(p).or_else(|| rings.into_iter().find_map(most))
    }

    /// How far `p` stands from `room`'s painted floor on its floor, in m,
    /// to a quarter metre, within `reach`.
    pub fn off(&self, p: [f32; 3], room: u32, reach: f32) -> Option<f32> {
        const STEP: f32 = 0.25;
        let hit = |r: f32| ring(p, r, 32).any(|q| self.room(q) == Some(room));
        (0..=(reach / STEP) as usize)
            .map(|i| i as f32 * STEP)
            .find(|&r| hit(r))
    }
}

/// Every dungeon's rooms as the map draws them: each floor's [`masks`]
/// traced over its dungeon's frame, each room named from logic's.
pub fn rooms(romfs: &Romfs, game: &Path, areas: &[Area], floors: &DungeonFloors) -> Result<Rooms> {
    let names = names()?;
    let mut out = Rooms::new();
    for (dungeon, masks) in masks(romfs, game, floors)? {
        let frame = (areas.iter()).find(|a| a.pictures[0] == dungeon && a.dungeon);
        let Some(frame) = frame.and_then(|a| a.frame) else {
            continue;
        };
        for (label, mask) in masks {
            let mut rooms = mask.rooms(frame);
            for r in &mut rooms {
                r.name = names.get(&(dungeon.clone(), r.room)).cloned();
            }
            out.entry(dungeon.clone()).or_default().insert(label, rooms);
        }
    }
    Ok(out)
}

/// `n` points evenly round `p` at its height, `r` m from it.
fn ring(p: [f32; 3], r: f32, n: usize) -> impl Iterator<Item = [f32; 3]> {
    (0..n).map(move |k| {
        let a = k as f32 * std::f32::consts::TAU / n as f32;
        [p[0] + r * a.cos(), p[1], p[2] + r * a.sin()]
    })
}

/// Logic's room names, by dungeon picture and room number.
pub fn names() -> Result<HashMap<(String, u32), String>> {
    let book = crate::rules::Book::built_in()?;
    Ok((book.rooms.iter())
        .map(|r| ((r.node.clone(), r.file.room), r.file.name.clone()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mask texture and a silhouette, `rows` of room numbers, `.` for
    /// none: none is red 0, and a painted silhouette everywhere but `#`.
    fn mask_of(rows: &[&str]) -> Mask {
        let (w, h) = (rows[0].len(), rows.len());
        let texture = |px: &dyn Fn(char) -> [u8; 4]| Texture {
            name: "Fake".into(),
            width: w,
            height: h,
            rgba: rows.iter().flat_map(|r| r.chars().flat_map(px)).collect(),
        };
        let mask = texture(&|c| match c.to_digit(10) {
            Some(n) => [255 - n as u8, 0, 0, 255],
            None => [0, 0, 0, 255],
        });
        let back = texture(&|c| [0, 0, 0, if c == '#' { 0 } else { 255 }]);
        Mask::new(&mask, &back)
    }

    #[test]
    fn a_texel_is_its_room_only_on_painted_floor() {
        let mask = mask_of(&["0000#", "0000.", "0000.", "0000."]);
        assert_eq!(mask.room(0, 0), Some(0));
        assert_eq!(mask.room(4, 0), None, "unpainted");
        assert_eq!(mask.room(4, 1), None, "outside every room");
        assert_eq!(mask.room(9, 0), None, "past the edge");
    }

    #[test]
    fn specks_drop_out() {
        let big = "1".repeat(20);
        let mask = mask_of(&[&big, &format!("{}2", &big[1..])]);
        assert_eq!(mask.sizes(), BTreeMap::from([(1, 39)]));
    }

    #[test]
    fn a_room_traces_to_its_outline_and_finds_its_point() {
        let mask = mask_of(&["......", ".1111.", ".1111.", ".1111.", ".1111.", "......"]);
        let rooms = mask.rooms([0.0, 0.0, 6.0, 6.0]);
        // A 4x4 room is 16 texels: just big enough to keep.
        assert_eq!(rooms.len(), 1);
        let room = &rooms[0];
        assert_eq!(room.room, 1);
        assert_eq!(room.outline.len(), 1);
        let mut corners = room.outline[0].clone();
        corners.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(corners, [[1.0, 1.0], [1.0, 5.0], [5.0, 1.0], [5.0, 5.0]]);
        assert!((2.0..4.0).contains(&room.label[0]) && (2.0..4.0).contains(&room.label[1]));
        assert_eq!(mask.room_at([0.0, 0.0, 6.0, 6.0], 2.5, 3.5), Some(1));
        assert_eq!(mask.room_at([0.0, 0.0, 6.0, 6.0], 0.5, 3.5), None);
    }

    use crate::known::map;

    /// Each dungeon's masks, by its map.
    fn every_mask() -> Option<(Vec<Area>, Masks)> {
        let romfs = crate::game::dev_dump()?;
        let game = Path::new(crate::game::DEV_DUMP);
        let (areas, floors) = drawn(&romfs, game).unwrap();
        let masks = masks(&romfs, game, &floors).unwrap();
        let unmasked: Vec<_> = (floors.iter())
            .flat_map(|(d, fs)| fs.iter().map(move |f| (d, &f.label)))
            .filter(|(d, f)| !masks.get(*d).is_some_and(|m| m.contains_key(*f)))
            .collect();
        assert!(unmasked.is_empty(), "no mask: {unmasked:?}");
        Some((areas, masks))
    }

    /// The well's lowest floor holds its three rooms and nothing of the
    /// lobby's room 0, which only the filler around it carries.
    #[test]
    fn each_floor_holds_its_own_rooms() {
        let Some((_, masks)) = every_mask() else {
            return;
        };
        let rooms = |dungeon: &crate::known::MapName, floor: &str| -> Vec<u32> {
            masks[dungeon.get()][floor].sizes().into_keys().collect()
        };
        assert_eq!(rooms(map::BOTTOM_OF_THE_WELL, "B2"), [8, 9, 10]);
        for floor in ["2F", "3F", "4F", "5F"] {
            assert!(!rooms(map::FIRE_TEMPLE, floor).contains(&0), "Fire {floor}");
        }
        for floor in ["B1", "B2"] {
            assert!(
                !rooms(map::INSIDE_THE_DEKU_TREE, floor).contains(&0),
                "Deku {floor}"
            );
        }
        assert!(rooms(map::FIRE_TEMPLE, "1F").contains(&0));
    }

    /// Each dungeon's placements in their room, of those its data puts in
    /// one. Most misses hang on a wall, off the painted floor (a lamp, a
    /// torch): `zootr probe rooms MAP` lists them.
    const PINNED: [(&MapName, usize, usize); 10] = [
        (map::BOTTOM_OF_THE_WELL, 164, 172),
        (map::DODONGO_CAVERN, 187, 213),
        (map::FIRE_TEMPLE, 318, 339),
        (map::FOREST_TEMPLE, 137, 165),
        (map::ICE_CAVERN, 268, 274),
        (map::INSIDE_JABU_JABU_BELLY, 107, 126),
        (map::INSIDE_THE_DEKU_TREE, 126, 149),
        (map::SHADOW_TEMPLE, 264, 281),
        (map::SPIRIT_TEMPLE, 309, 400),
        (map::WATER_TEMPLE, 204, 245),
    ];

    /// What a dungeon's data puts in a room stands in that room on its
    /// floor's mask, for each dungeon as many as [`PINNED`] says.
    #[test]
    fn placements_land_in_their_rooms() {
        let Some((areas, masks)) = every_mask() else {
            return;
        };
        let romfs = crate::game::dev_dump().unwrap();
        let game = Path::new(crate::game::DEV_DUMP);
        let heights = crate::map::pins::dungeon_floors(&romfs, game).unwrap();
        let mut rates = BTreeMap::new();
        for area in &areas {
            let (Some(map), Some(frame)) = (&area.maps[0], area.frame) else {
                continue;
            };
            let (Some(masks), Some(heights)) = (masks.get(&area.pictures[0]), heights.get(map))
            else {
                continue;
            };
            let landed = landings(&romfs, &MapName::of(map), frame, masks, heights).unwrap();
            let hits = landed.iter().filter(|l| l.lands()).count();
            rates.insert(map.clone(), (hits, landed.len()));
        }
        let pinned: BTreeMap<String, (usize, usize)> = (PINNED.iter())
            .map(|(m, hits, of)| (m.get().to_owned(), (*hits, *of)))
            .collect();
        assert_eq!(rates, pinned);
    }

    #[test]
    fn a_ring_drops_the_points_on_its_straight_runs() {
        let ring = [
            [0.0, 0.0],
            [0.0, 1.0],
            [0.0, 2.0],
            [2.0, 2.0],
            [2.0, 0.0],
            [1.0, 0.0],
        ];
        assert_eq!(
            simplify(&ring, 0.1),
            [[0.0, 0.0], [0.0, 2.0], [2.0, 2.0], [2.0, 0.0]]
        );
    }
}
