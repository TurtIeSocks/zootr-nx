//! Floor plans for the maps holding checks that the game draws no pause
//! map for: each storey of the map's navmesh drawn as a picture, so the
//! tracker shows it as it shows a dungeon's floors. And room plans (room
//! plans spec): each room of an area's map that its picture doesn't show
//! ([`super::room_plans`]), drawn the same way from its own faces.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use ounce_formats::Texture;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::plan::{Plan, plan, storeys};
use super::room_names;
use super::room_plans::{self, Room};
use zootr_logic::area_volumes::Regions;
use zootr_seed::map::art::{self, Area, PLAN, label};
use zootr_seed::map::pins::{self, Floors};

/// The maps with checks and a navmesh but no map art. A dump test holds
/// that every map with a check is drawn by a picture or listed here.
pub const MAPS: [&str; 5] = [
    "GerudoTrainingGround",
    "InsideGanonCastle",
    "GanondorfStage",
    "GerudoThiefStage",
    "WolfosStage",
];

/// A plan picture's long side, in px: the game's own map pictures' width.
const LONG: usize = 2000;
/// Space round the plan, as a share of its long side.
const MARGIN: f32 = 0.04;
/// A storey's own ground, and the other storeys under it.
const FLOOR: [u8; 4] = [214, 196, 150, 255];
const BELOW: [u8; 4] = [128, 128, 128, 56];

/// How far below every placement a navmesh room with none lies to be
/// ground under the map (the desert under the training ground), in m.
const UNDER: f32 = 5.0;

/// What a room plan's pictures' names start with, before its room's name.
const ROOM: &str = "Room_";

/// How far from a room's floor Link may stand and be on it, in m: rooms
/// lie 10 m or more from any other floor over them.
const ON_FLOOR: f32 = 2.0;

/// One picture's plan: a map's, or one room of it, framed to the picture
/// it draws, with the area that shows it.
struct Sketch {
    plan: Arc<Plan>,
    area: Area,
    /// The faces it draws: all but the ground under the map, or the room's.
    faces: Vec<usize>,
    /// Each of `faces`' storey, and each storey's mean height, lowest first.
    storey: Vec<usize>,
    heights: Vec<f32>,
    frame: [f32; 4],
    size: (usize, usize),
}

impl Sketch {
    /// A map's plan, drawn whole.
    fn of(romfs: &Romfs, game: &Path, map: &str) -> Result<Self> {
        let plan = Arc::new(plan(romfs, game, map)?);
        let names = zootr_game::names::Names::load(romfs, std::iter::empty())?;
        let faces = drawn(&plan);
        let storey = faces.iter().map(|&f| plan.faces[f].floor).collect();
        let heights = plan.floors.iter().map(|f| f.height).collect();
        let (frame, size) = framed(&plan, &faces, &[]);
        let area = Area {
            name: map.to_owned(),
            label: names.area(map),
            maps: [Some(map.to_owned()), Some(map.to_owned())],
            pictures: [map.to_owned(), map.to_owned()],
            frame: Some(frame),
            world: None,
            plan: true,
            dungeon: false,
            host: None,
            door: None,
        };
        Ok(Sketch {
            plan,
            area,
            faces,
            storey,
            heights,
            frame,
            size,
        })
    }

    /// `room`'s plan on its map's `plan`, its storeys by its navmesh rooms'
    /// heights as a dungeon's are by its rooms', shown from `host`. None for
    /// a room with no floor found.
    fn room(plan: &Arc<Plan>, room: &Room, host: &Area, label: String) -> Option<Self> {
        let faces = room_plans::faces(plan, room);
        if faces.is_empty() {
            return None;
        }
        let rooms = |f: usize| plan.faces[f].room as u32;
        let levels = storeys(
            &(faces.iter())
                .map(|&f| (rooms(f), plan.centers[f][1]))
                .collect::<Vec<_>>(),
        );
        let storey = (faces.iter())
            .map(|&f| {
                let on = |l: &super::plan::Floor| l.rooms.contains(&rooms(f));
                levels.iter().position(on).unwrap_or(0)
            })
            .collect();
        let (frame, size) = framed(plan, &faces, &room.on);
        let picture = room_picture(&room.id);
        let area = Area {
            name: room.id.clone(),
            label,
            maps: (host.maps.clone()).map(|m| m.filter(|m| *m == room.map)),
            pictures: [picture.clone(), picture],
            frame: Some(frame),
            world: None,
            plan: true,
            dungeon: false,
            host: Some(host.name.clone()),
            door: Some(room.door),
        };
        Some(Sketch {
            plan: plan.clone(),
            area,
            faces,
            storey,
            heights: levels.iter().map(|l| l.height).collect(),
            frame,
            size,
        })
    }

    fn picture(&self, name: String, storey: usize) -> Texture {
        let (width, height) = self.size;
        let mut rgba = vec![0; width * height * 4];
        let [left, top, w, d] = self.frame;
        let px = |v: [f32; 3]| {
            [
                (v[0] - left) / w * width as f32,
                (v[2] - top) / d * height as f32,
            ]
        };
        for pass in [false, true] {
            let faces = (self.faces.iter().zip(&self.storey))
                .filter(|&(_, &s)| (s == storey) == pass)
                .map(|(&f, _)| &self.plan.faces[f]);
            for face in faces {
                let ring: Vec<[f32; 2]> = (face.ring.iter())
                    .map(|&i| px(self.plan.vertices[i]))
                    .collect();
                fill(
                    &mut rgba,
                    width,
                    height,
                    &ring,
                    if pass { FLOOR } else { BELOW },
                );
            }
        }
        Texture {
            name,
            width,
            height,
            rgba,
        }
    }

    /// How many storeys it draws: a map with no dungeon rooms (a boss's
    /// stage) is one.
    fn storeys(&self) -> usize {
        self.heights.len().max(1)
    }

    /// Storey `i`'s floor label: the lowest is 1F.
    fn label(storey: usize) -> String {
        label(storey as i32 + 1)
    }
}

/// The frame round `faces` of `plan` and the spots `on` them (a pot on a
/// wall stands past the floor), with [`MARGIN`] round them, and the
/// picture's size, which keeps the frame's shape.
fn framed(plan: &Plan, faces: &[usize], on: &[[f32; 3]]) -> ([f32; 4], (usize, usize)) {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    let corners = faces.iter().flat_map(|&f| &plan.faces[f].ring);
    for v in corners.map(|&i| plan.vertices[i]).chain(on.iter().copied()) {
        for (i, c) in [v[0], v[2]].into_iter().enumerate() {
            lo[i] = lo[i].min(c);
            hi[i] = hi[i].max(c);
        }
    }
    let extent = [hi[0] - lo[0], hi[1] - lo[1]];
    let pad = extent[0].max(extent[1]) * MARGIN;
    let (w, d) = (extent[0] + 2.0 * pad, extent[1] + 2.0 * pad);
    // The picture keeps the frame's own shape, so nothing stretches.
    let size = match w >= d {
        true => (LONG, ((LONG as f32) * d / w).round() as usize),
        false => (((LONG as f32) * w / d).round() as usize, LONG),
    };
    let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    ([centre[0] - w / 2.0, centre[1] - d / 2.0, w, d], size)
}

/// The faces of `plan` that are the map: all but the navmesh rooms with
/// no placement lying wholly [`UNDER`] below every placement.
fn drawn(plan: &Plan) -> Vec<usize> {
    let lowest = (plan.placed.iter())
        .map(|p| p.at[1])
        .fold(f32::MAX, f32::min);
    let mut tops: HashMap<usize, f32> = HashMap::new();
    for f in &plan.faces {
        let top = (f.ring.iter())
            .map(|&i| plan.vertices[i][1])
            .fold(f32::MIN, f32::max);
        let had = tops.entry(f.room).or_insert(f32::MIN);
        *had = had.max(top);
    }
    let used: HashSet<usize> = plan.placed.iter().filter_map(|p| p.room).collect();
    let under = |room: usize| !used.contains(&room) && tops[&room] < lowest - UNDER;
    (0..plan.faces.len())
        .filter(|&f| !under(plan.faces[f].room))
        .collect()
}

/// Paints the polygon `ring` (in px) over `rgba`, even-odd by row.
fn fill(rgba: &mut [u8], width: usize, height: usize, ring: &[[f32; 2]], colour: [u8; 4]) {
    let top = ring.iter().map(|p| p[1]).fold(f32::MAX, f32::min).max(0.0) as usize;
    let bottom = (ring.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as usize).min(height);
    for y in top..bottom {
        let row = y as f32 + 0.5;
        let mut xs: Vec<f32> = (0..ring.len())
            .filter_map(|i| {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                ((a[1] <= row) != (b[1] <= row))
                    .then(|| a[0] + (row - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            })
            .collect();
        xs.sort_by(f32::total_cmp);
        for [a, b] in xs.as_chunks::<2>().0 {
            let from = a.round().max(0.0) as usize;
            let to = (b.round().max(0.0) as usize).min(width);
            for x in from..to {
                let at = (y * width + x) * 4;
                rgba[at..at + 4].copy_from_slice(&colour);
            }
        }
    }
}

/// Every plan: the [`MAPS`]', then the room plans', drawn once per dump.
fn sketches(romfs: &Romfs, game: &Path) -> Result<Arc<Vec<Sketch>>> {
    type Held = Mutex<Option<(PathBuf, Arc<Vec<Sketch>>)>>;
    static HELD: Held = Mutex::new(None);
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((had, sketches)) = held.as_ref()
        && had == game
    {
        return Ok(sketches.clone());
    }
    let mut out = (MAPS.iter())
        .map(|map| Sketch::of(romfs, game, map))
        .collect::<Result<Vec<_>>>()?;
    out.extend(rooms(romfs, game)?);
    let out = Arc::new(out);
    *held = Some((game.to_owned(), out.clone()));
    Ok(out)
}

/// Room `id`'s picture name: a plain one, letters, digits and `_`, as the
/// app serves: a `#` would end a URL's path, and the app refuses a `-`.
pub fn room_picture(id: &str) -> String {
    let plain = id.chars().map(|c| match c.is_ascii_alphanumeric() {
        true => c,
        false => '_',
    });
    format!("{ROOM}{}", plain.collect::<String>())
}

/// Each room plan, named from the logic its checks stand in.
fn rooms(romfs: &Romfs, game: &Path) -> Result<Vec<Sketch>> {
    let areas = art::areas(romfs, game)?;
    let regions = Regions::all(romfs)?;
    // Where every check and stone stands: a grotto's floor is wherever
    // they stand in it as well as where Link lands.
    let none = HashMap::new();
    let checks = pins::posed(romfs, &none, &pins::every_check(romfs)?)?;
    let stones = pins::stones(romfs, &none)?;
    let held: Vec<room_plans::Held> = (checks.iter())
        .filter_map(|p| {
            let room = p.room.as_deref()?;
            Some(room_plans::Held {
                room,
                at: p.at,
                check: Some(p.hash),
            })
        })
        .chain(stones.iter().filter_map(|s| {
            let room = s.room.as_deref()?;
            Some(room_plans::Held {
                room,
                at: s.at,
                check: None,
            })
        }))
        .collect();
    let book = zootr_logic::rules::Book::load()?;
    let region = |hash: u64| book.check(hash).and_then(|c| c.region.clone());
    let rooms = room_plans::rooms(&areas, &regions, &held)?;
    let mut named: Vec<room_names::Named> = (rooms.iter())
        .filter_map(|room| {
            let host = room_plans::host(&areas, &regions, &room.map, room.door)?;
            let label = room_names::label(room, host, zootr_logic::check_names::of, region);
            Some(room_names::Named { room, host, label })
        })
        .collect();
    room_names::distinct(&mut named);
    let mut plans: HashMap<String, Arc<Plan>> = HashMap::new();
    let mut out = Vec::new();
    for room_names::Named { room, host, label } in named {
        if !plans.contains_key(&room.map) {
            let read = Arc::new(plan(romfs, game, &room.map)?);
            plans.insert(room.map.clone(), read);
        }
        out.extend(Sketch::room(&plans[&room.map], room, host, label));
    }
    Ok(out)
}

/// An area per plan, drawn as a dungeon is: one picture per floor. A room
/// plan's names its host.
pub fn areas(romfs: &Romfs, game: &Path) -> Result<Vec<Area>> {
    Ok(sketches(romfs, game)?
        .iter()
        .map(|s| s.area.clone())
        .collect())
}

/// Each plan's floors, by its area's name (a room plan's by its room's):
/// by height for Link, halfway between storeys, and by placement for the
/// checks a map's plan puts on a storey.
pub fn floors(romfs: &Romfs, game: &Path) -> Result<HashMap<String, Floors>> {
    Ok(sketches(romfs, game)?
        .iter()
        .map(|s| {
            let grounds = (0..s.storeys())
                .map(|i| {
                    let ground = match i {
                        0 => f32::MIN,
                        _ => (s.heights[i - 1] + s.heights[i]) / 2.0,
                    };
                    (i as i32 + 1, ground)
                })
                .collect();
            let placed = match s.area.host {
                Some(_) => HashMap::new(),
                None => (s.plan.placed.iter())
                    .filter_map(|p| Some((p.hash.as_ref()?.parse().ok()?, p.floor as i32 + 1)))
                    .collect(),
            };
            (s.area.name.clone(), Floors::planned(grounds, placed))
        })
        .collect())
}

/// A room plan's floor, for Follow: each face's corners.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomFloor {
    /// Its room plan's area.
    pub id: String,
    /// The map holding it, drawn.
    pub map: String,
    pub faces: Vec<Vec<[f32; 3]>>,
}

impl RoomFloor {
    /// Whether Link at `at` stands on it.
    pub fn holds(&self, at: [f32; 3]) -> bool {
        self.faces.iter().any(|ring| on_face(ring, at))
    }
}

/// Whether Link at `at` stands on a room plan's face with corners `ring`.
pub fn on_face(ring: &[[f32; 3]], at: [f32; 3]) -> bool {
    let height = ring.iter().map(|v| v[1]).sum::<f32>() / ring.len() as f32;
    (height - at[1]).abs() <= ON_FLOOR && room_plans::holds(ring, at)
}

/// Each room plan's floor.
pub fn room_floors(romfs: &Romfs, game: &Path) -> Result<Vec<RoomFloor>> {
    Ok(sketches(romfs, game)?
        .iter()
        .filter(|s| s.area.host.is_some())
        .map(|s| RoomFloor {
            id: s.area.name.clone(),
            map: s.plan.map.clone(),
            faces: (s.faces.iter())
                .map(|&f| {
                    (s.plan.faces[f].ring.iter())
                        .map(|&v| s.plan.vertices[v])
                        .collect()
                })
                .collect(),
        })
        .collect())
}

/// Writes each plan's floor pictures into `dir`, named as a dungeon's
/// floor pictures are (`InsideGanonCastle_1F_Plan`). Once per drawing: a
/// marker named for what the plans draw keeps it, so a plan drawn anew (a
/// room plan's faces picked otherwise) draws again without a new bake of
/// the game's pictures.
pub(super) fn bake(romfs: &Romfs, game: &Path, dir: &Path) -> Result<()> {
    let sketches = sketches(romfs, game)?;
    let drawn = dir.join(format!("plans.{:016x}", stamp(&sketches)));
    if drawn.exists() {
        return Ok(());
    }
    for s in sketches.iter() {
        for storey in 0..s.storeys() {
            let name = format!("{}_{}{PLAN}", s.area.pictures[0], Sketch::label(storey));
            let png = zootr_game::pictures::png(&s.picture(name.clone(), storey))?;
            std::fs::write(dir.join(format!("{name}.png")), png)?;
        }
    }
    std::fs::write(drawn, "")?;
    Ok(())
}

/// What `sketches` draw, as a number: their pictures, frames, faces and
/// storeys.
fn stamp(sketches: &[Sketch]) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    for s in sketches {
        s.area.pictures.hash(&mut hasher);
        s.frame.map(f32::to_bits).hash(&mut hasher);
        s.size.hash(&mut hasher);
        s.faces.hash(&mut hasher);
        s.storey.hash(&mut hasher);
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_s_picture_has_a_plain_name_a_url_keeps() {
        for id in [
            "FakeHill_Child#c",
            "FakeHill_Adult#past-12",
            "FakeTown#past-1",
        ] {
            let name = room_picture(id);
            // The app serves only these (`Baked::read`), and a `#` would
            // end the URL's path.
            assert!(
                name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "{name}"
            );
        }
        assert_eq!(room_picture("FakeTown#past-1"), "Room_FakeTown_past_1");
    }

    #[test]
    fn a_ring_paints_the_pixels_inside_it() {
        let mut rgba = vec![0; 4 * 4 * 4];
        fill(
            &mut rgba,
            4,
            4,
            &[[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]],
            FLOOR,
        );
        let painted: Vec<usize> = (0..16).filter(|i| rgba[i * 4 + 3] > 0).collect();
        assert_eq!(painted, [5, 6, 9, 10]);
    }

    #[test]
    fn every_map_with_a_check_is_drawn_by_a_picture_or_a_plan() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
        let mut areas = zootr_seed::map::art::areas(&romfs, game).unwrap();
        areas.extend(super::areas(&romfs, game).unwrap());
        let spots = zootr_seed::map::pins::every_check(&romfs).unwrap();
        let pins = super::super::with_plans::pins(&romfs, game, &spots).unwrap();
        let mut undrawn: Vec<String> = (pins.into_iter())
            .map(|p| p.map)
            .filter(|m| !areas.iter().any(|a| a.maps.contains(&Some(m.clone()))))
            .filter(|m| !zootr_seed::map::pins::LEFT_OUT.contains(&m.as_str()))
            .collect();
        undrawn.dedup();
        assert!(undrawn.is_empty(), "no picture or plan: {undrawn:?}");
    }

    #[test]
    fn each_plan_frames_its_picture_without_stretching() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
        for s in sketches(&romfs, game).unwrap().iter() {
            let [_, _, w, d] = s.frame;
            let (pw, ph) = s.size;
            assert!(
                (w / d - pw as f32 / ph as f32).abs() < 0.01,
                "{}",
                s.area.name
            );
            assert_eq!(pw.max(ph), LONG);
        }
    }
}
