//! A map's objects (derive from rooms, step 4): every placement Link
//! interacts with, and every enemy spawn, in its room and floor zone,
//! sorted by kind. Nothing here says what one needs or lets Link do: that
//! is steps 5 and 6.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3};
use serde::Serialize;

use super::room_links::WIDEN;
use super::zones::{Surface, Zone, zones};
use crate::around::seen;
use crate::derive::TORCHES;
use crate::known::actor;
use crate::nav::air::air_boxes;
use crate::nav::kinds;
use crate::rules::Book;
use crate::rules::kinds::{Kind as Derived, Sets};
use crate::warp::{Placement, placements_in, rooms_in};
use zootr::map::rooms::Lookup;

/// What an object is, for its glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Enemy,
    Hookshot,
    Climb,
    /// A crawlspace's end.
    Crawl,
    Door,
    Chest,
    /// In the way until it's gone or open: a boulder, a crack, a web.
    Obstacle,
    /// Sets a flag when hit, stepped on or lit.
    Switch,
    Torch,
    /// Carries Link: it moves, rises, sinks or floats.
    Platform,
    /// A pot, grass, a box or a rock to break or lift.
    Breakable,
    Tree,
    /// Bean soil.
    Soil,
    Person,
    Item,
    Sign,
    /// An invisible wall: it stops Link on foot, or only while he climbs.
    Wall,
    /// Something Link sees or touches that no rule above knows.
    Other,
}

impl Kind {
    /// Its name, as the probe and the app write it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Enemy => "enemy",
            Kind::Hookshot => "hookshot",
            Kind::Climb => "climb",
            Kind::Crawl => "crawl",
            Kind::Door => "door",
            Kind::Chest => "chest",
            Kind::Obstacle => "obstacle",
            Kind::Switch => "switch",
            Kind::Torch => "torch",
            Kind::Platform => "platform",
            Kind::Breakable => "breakable",
            Kind::Tree => "tree",
            Kind::Soil => "soil",
            Kind::Person => "person",
            Kind::Item => "item",
            Kind::Sign => "sign",
            Kind::Wall => "wall",
            Kind::Other => "other",
        }
    }
}

/// One object on the map.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Object {
    pub kind: Kind,
    /// Its actor's name.
    pub name: String,
    /// Its placement's hash, as text: past what a JS number holds.
    pub hash: Option<String>,
    /// Its placement's own name, when it has one.
    pub label: Option<String>,
    pub at: [f32; 3],
    /// Its room: the game's `DefaultDungeonRoomIndex`, else the room masks'.
    pub room: Option<u32>,
    /// The floor zone it stands on, by its index in [`zones`]' list.
    pub zone: Option<usize>,
    /// That zone's surface.
    pub surface: Option<Surface>,
    /// The map floor it's drawn on, by its label: none off a dungeon.
    pub floor: Option<String>,
    /// What it fills, for a wall: none for the rest, which stand at a point.
    pub footprint: Option<Footprint>,
}

/// A wall's footprint and what it stops.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Footprint {
    /// Its outline seen from above: x, z in m, convex, counterclockwise.
    pub ring: Vec<[f32; 2]>,
    /// Its lowest and highest point, in m.
    pub heights: [f32; 2],
    /// It stops Link walking, jumping or falling.
    pub on_foot: bool,
    /// It stops him climbing.
    pub climbing: bool,
    /// He can stand on its top.
    pub ridable: bool,
}

impl Footprint {
    /// What it stops, in words: `foot`, `climbing`, or both, and
    /// `unridable` when he can't stand on it.
    pub fn stops(&self) -> String {
        let words = [
            (self.on_foot, "foot"),
            (self.climbing, "climbing"),
            (self.on_foot && !self.ridable, "unridable"),
        ];
        (words.iter().filter(|(on, _)| *on))
            .map(|(_, w)| *w)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// How far above or below a zone's floor an object may stand and be on
/// it, in m.
const ON_ZONE: f32 = 1.0;
/// How far off a zone's outline an object may stand and still take it, in
/// m: a chest against a wall stands past the navmesh's edge.
const NEAR_ZONE: f32 = 2.0;

/// `map`'s objects and its floor zones, the objects' `zone` indexing them.
pub fn objects(romfs: &Romfs, game: &Path, map: &str) -> Result<(Vec<Object>, Vec<Zone>)> {
    let zones = zones(romfs, game, map)?;
    Ok((objects_on(romfs, game, map, &zones)?, zones))
}

/// `map`'s objects, their `zone` indexing `zones`.
pub fn objects_on(romfs: &Romfs, game: &Path, map: &str, zones: &[Zone]) -> Result<Vec<Object>> {
    let book = Book::load()?;
    let derived: HashMap<u32, &Derived> = book.kinds.iter().map(|k| (k.hash, k)).collect();
    let rooms = rooms_in(romfs, map)?;
    let lookup = Lookup::of(romfs, game, map)?;
    let placed = placements_in(romfs, map)?;
    let room_of = |hash: Option<u64>, at: [f32; 3]| {
        (hash.and_then(|h| rooms.get(&h).copied()))
            .or_else(|| lookup.as_ref().and_then(|l| l.near(at, WIDEN)))
    };
    let object = |kind, p: &Placement, footprint| {
        let at = p.pose.at;
        let zone = zone_of(zones, at);
        Object {
            kind,
            name: p.name.clone(),
            hash: p.hash.map(|h| h.to_string()),
            label: p.label.clone(),
            at,
            room: room_of(p.hash, at),
            zone,
            surface: zone.map(|z| zones[z].surface),
            floor: lookup.as_ref().map(|l| l.heights.at(at[1])),
            footprint,
        }
    };
    let mut out = vec![];
    for p in &placed {
        let derived = derived.get(&murmur3(p.name.as_bytes())).copied();
        if let Some(kind) = kind_of(&p.name, derived) {
            out.push(object(kind, p, None));
        }
    }
    for wall in air_boxes(romfs, &placed)? {
        let footprint = Footprint {
            ring: wall.solid.ring,
            heights: [wall.solid.low, wall.solid.high],
            on_foot: wall.touch.on_foot,
            climbing: wall.touch.climbing,
            ridable: wall.touch.ridable,
        };
        out.push(object(Kind::Wall, &placed[wall.placed], Some(footprint)));
    }
    Ok(out)
}

/// What a placement named `name` is, `derived` its actor's derived kind;
/// none for one Link neither sees nor touches. The first rule that
/// matches wins, so an enemy is an enemy whatever else its name says.
pub fn kind_of(name: &str, derived: Option<&Derived>) -> Option<Kind> {
    let sets = derived.map(|d| d.sets);
    let word = kinds::word(name);
    let has = |parts: &[&str]| parts.iter().any(|p| name.contains(p));
    // Scenery and the game's own areas and helpers are no object, but a
    // ladder or a door may be named as scenery.
    let door = matches!(word, Some("door" | "lock"));
    let crawl = *name == **actor::CRAWL_ANCHOR;
    if (!seen(name) && !kinds::climbs(name) && !door && !crawl) || has(NOT_OBJECTS) {
        return None;
    }
    Some(match () {
        _ if name.starts_with("Enemy_") => Kind::Enemy,
        _ if has(&["HookShotTarget"]) || sets == Some(Sets::TargetHookshot) => Kind::Hookshot,
        _ if kinds::climbs(name) => Kind::Climb,
        _ if crawl => Kind::Crawl,
        _ if door => Kind::Door,
        _ if word == Some("chest") => Kind::Chest,
        _ if has(&["SmallFarm"]) => Kind::Soil,
        _ if has(TORCHES) => Kind::Torch,
        _ if name.starts_with("WallCrack") || sets == Some(Sets::Opens) => Kind::Obstacle,
        _ if sets == Some(Sets::Flag) => Kind::Switch,
        _ if has(&["MagicBeanLeaf"]) || sets == Some(Sets::Platform) => Kind::Platform,
        _ if matches!(word, Some("pot" | "grass" | "box" | "rock")) || has(&["BombFlower"]) => {
            Kind::Breakable
        }
        _ if word == Some("tree") => Kind::Tree,
        _ if matches!(word, Some("person" | "scrub")) || name.starts_with("Shop_") => Kind::Person,
        _ if word == Some("item") || has(ITEMS) => Kind::Item,
        _ if word == Some("sign") || has(SIGNS) => Kind::Sign,
        _ => Kind::Other,
    })
}

/// Name parts of what Link sees but doesn't interact with: invisible
/// walls, the water planes zones already read, managers and counters, a
/// broken rock's fragments, the helper beside each grass placement.
const NOT_OBJECTS: &[&str] = &[
    "AirWall",
    "WaterPlane",
    "Manager",
    "Counter",
    "Pedestal",
    "Fragment",
    "Grass_A_04",
];
/// Name parts of loose things Link picks up.
const ITEMS: &[&str] = &["Rupee", "SmallKey", "FairySpirit", "Heart"];
/// Name parts of things Link reads.
const SIGNS: &[&str] = &["SignBoard", "Signboard", "GuidePost", "GossipStone"];

/// The zone under `at`: one whose outline holds it and whose floor lies
/// within [`ON_ZONE`] of it, the nearest in height first, else the one
/// whose outline passes nearest, within [`NEAR_ZONE`].
pub(super) fn zone_of(zones: &[Zone], at: [f32; 3]) -> Option<usize> {
    let [x, y, z] = at;
    let level = |zone: &Zone| y >= zone.heights[0] - ON_ZONE && y <= zone.heights[1] + ON_ZONE;
    let off = |zone: &Zone| {
        let [low, high] = zone.heights;
        (low - y).max(y - high).max(0.0)
    };
    let inside = (zones.iter().enumerate())
        .filter(|(_, zone)| level(zone) && holds(&zone.rings, x, z))
        .min_by(|a, b| off(a.1).total_cmp(&off(b.1)));
    if let Some((i, _)) = inside {
        return Some(i);
    }
    (zones.iter().enumerate())
        .filter(|(_, zone)| level(zone))
        .map(|(i, zone)| (i, edge(&zone.rings, x, z)))
        .filter(|&(_, d)| d <= NEAR_ZONE)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Whether `rings`, drawn even-odd, hold `x`, `z`.
pub(super) fn holds(rings: &[Vec<[f32; 2]>], x: f32, z: f32) -> bool {
    let mut inside = false;
    for ring in rings {
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a[1] > z) != (b[1] > z) && x < a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                inside = !inside;
            }
        }
    }
    inside
}

/// How far `x`, `z` lies from the nearest edge of `rings`, in m.
pub(super) fn edge(rings: &[Vec<[f32; 2]>], x: f32, z: f32) -> f32 {
    let segment = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let len = dx * dx + dz * dz;
        let t = match len > 0.0 {
            true => (((x - a[0]) * dx + (z - a[1]) * dz) / len).clamp(0.0, 1.0),
            false => 0.0,
        };
        (a[0] + t * dx - x).hypot(a[1] + t * dz - z)
    };
    (rings.iter())
        .flat_map(|ring| (0..ring.len()).map(move |i| segment(ring[i], ring[(i + 1) % ring.len()])))
        .fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn derived(sets: &str) -> Derived {
        let row = format!("hash = 0\nname = 'Fake'\nneeds = 'always'\nsets = '{sets}'\nwhy = ''");
        toml::from_str(&row).unwrap()
    }

    /// A wall's card says what it stops: on foot, climbing, and whether
    /// Link can stand on it.
    #[test]
    fn a_wall_says_what_it_stops() {
        let wall = |on_foot, climbing, ridable| Footprint {
            ring: vec![],
            heights: [0.0, 4.0],
            on_foot,
            climbing,
            ridable,
        };
        assert_eq!(wall(true, true, true).stops(), "foot, climbing");
        assert_eq!(wall(true, true, false).stops(), "foot, climbing, unridable");
        assert_eq!(wall(false, true, true).stops(), "climbing");
    }

    #[test]
    fn an_enemy_is_an_enemy_whatever_else_it_matches() {
        let d = derived("flag");
        assert_eq!(kind_of("Enemy_FakeTree_A_01", Some(&d)), Some(Kind::Enemy));
    }

    #[test]
    fn a_hookshot_target_is_one_before_an_obj() {
        assert_eq!(
            kind_of("Obj_FakeHookShotTarget_A_01", None),
            Some(Kind::Hookshot)
        );
        let d = derived("target:hookshot");
        assert_eq!(kind_of("Obj_FakePost_A_01", Some(&d)), Some(Kind::Hookshot));
    }

    #[test]
    fn derived_sets_name_obstacles_switches_and_platforms() {
        let kind = |sets| kind_of("Obj_FakeThing_A_01", Some(&derived(sets)));
        assert_eq!(kind("opens"), Some(Kind::Obstacle));
        assert_eq!(kind("flag"), Some(Kind::Switch));
        assert_eq!(kind("platform"), Some(Kind::Platform));
    }

    #[test]
    fn scenery_is_no_object_and_an_unknown_seen_one_is_other() {
        assert_eq!(kind_of("Land_FakeHill_A_01", None), None);
        assert_eq!(kind_of("Obj_FakeThing_A_01", None), Some(Kind::Other));
    }

    fn zone(rings: Vec<Vec<[f32; 2]>>, heights: [f32; 2]) -> Zone {
        Zone {
            room: None,
            name: None,
            surface: Surface::Ground,
            area: 0.0,
            heights,
            floor: None,
            rings,
            label: [0.0; 3],
            small: false,
            bare: false,
            doorway: None,
            pit: false,
        }
    }

    fn square(x: f32, z: f32, side: f32) -> Vec<[f32; 2]> {
        vec![[x, z], [x + side, z], [x + side, z + side], [x, z + side]]
    }

    #[test]
    fn an_object_takes_the_zone_under_it_nearest_in_height() {
        let zones = [
            zone(vec![square(0.0, 0.0, 10.0)], [0.0, 0.0]),
            zone(vec![square(0.0, 0.0, 10.0)], [5.0, 5.0]),
        ];
        assert_eq!(zone_of(&zones, [5.0, 5.2, 5.0]), Some(1));
        assert_eq!(zone_of(&zones, [5.0, 0.3, 5.0]), Some(0));
    }

    #[test]
    fn an_object_past_the_edge_takes_the_nearest_zone_within_reach() {
        let zones = [zone(vec![square(0.0, 0.0, 10.0)], [0.0, 0.0])];
        assert_eq!(
            zone_of(&zones, [11.5, 0.0, 5.0]),
            Some(0),
            "a chest by the wall"
        );
        assert_eq!(zone_of(&zones, [15.0, 0.0, 5.0]), None);
        assert_eq!(
            zone_of(&zones, [5.0, 8.0, 5.0]),
            None,
            "a target high on a wall"
        );
    }

    #[test]
    fn a_ring_inside_another_is_a_hole() {
        let rings = vec![square(0.0, 0.0, 10.0), square(4.0, 4.0, 2.0)];
        assert!(holds(&rings, 1.0, 1.0));
        assert!(!holds(&rings, 5.0, 5.0));
    }
}
