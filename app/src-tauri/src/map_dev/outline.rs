//! A zone's outline (hand-owned places spec, C4): joined from the game's
//! floor zones, and saved, with where the map's data puts each check,
//! switch and exit for the writer to sort.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_game::known::MapName;
use zootr_game::world::placed_exits;
use zootr_logic::rules::rooms::draw::{self, Outline, Sorted, Stands, Thing};
use zootr_logic::rules::rooms::{Key, Point, spot};
use zootr_logic::shape::{Rings, a_point_in, encloses};
use zootr_seed::map::join::joined;
use zootr_services::config::Config;

use super::DevLogics;
use super::rooms::outlined;
use super::undo::saved;
use crate::map::{FloorZone, Maps, floor_zones};
use crate::{Res, blocking};

/// What saving an outline moved.
#[derive(Serialize, Type)]
pub(crate) struct DevSorted {
    /// What joined the zone.
    joined: DevMoved,
    /// What of the zone's went back to the room.
    left: DevMoved,
    /// The entries with no position, left where they were.
    unplaced: Vec<String>,
    /// The save's id, as an undo names it.
    edit: u32,
    /// The version of the logic it makes.
    version: u32,
}

/// How many of a room's entries moved, by kind.
#[derive(Default, Serialize, Type)]
pub(crate) struct DevMoved {
    checks: u32,
    switches: u32,
    exits: u32,
}

impl DevMoved {
    fn of(things: &[Thing]) -> Self {
        let mut moved = Self::default();
        for t in things {
            *match t {
                Thing::Check(_) => &mut moved.checks,
                Thing::Switch(..) => &mut moved.switches,
                Thing::Exit(_) => &mut moved.exits,
            } += 1;
        }
        moved
    }
}

/// Floor zones joined, for a new zone.
#[derive(Serialize, Type)]
pub(crate) struct DevJoined {
    rings: Rings,
    /// The new zone's spot: a point well inside, on the floor there.
    at: [f32; 3],
}

/// One outline round map `map`'s floor zones `picked`, by their places in
/// its list, all of one room and one floor.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_join_zones(map: String, picked: Vec<u32>) -> Res<DevJoined> {
    blocking(move || {
        let zones = floor_zones(&map)?;
        let (mine, others): (Vec<_>, Vec<_>) =
            (zones.iter().zip(0u32..)).partition(|(_, i)| picked.contains(i));
        let mine: Vec<&FloorZone> = mine.into_iter().map(|(z, _)| z).collect();
        let first = *mine.first().context("no floor zone picked")?;
        let beside = |z: &FloorZone| z.room == first.room && z.floor == first.floor;
        ensure!(
            mine.iter().all(|z| beside(z)),
            "the floor zones picked aren't of one room and floor"
        );
        // A sliver in a gap is no floor to keep out of it.
        let others: Vec<&Rings> = (others.iter())
            .filter(|(z, _)| beside(z) && !z.small)
            .map(|(z, _)| &z.rings)
            .collect();
        let rings = joined(&mine.iter().map(|z| &z.rings).collect::<Vec<_>>(), &others)
            .context("too little floor to outline")?;
        let [x, z] = a_point_in(&rings).context("no point inside the outline")?;
        let under = mine.iter().find(|m| encloses(&m.rings, [x, z]));
        let [low, high] = under.unwrap_or(&first).heights;
        Ok(DevJoined {
            rings,
            at: [x, (low + high) / 2.0, z],
        })
    })
    .await
}

impl DevSorted {
    /// What save `edit` moved, the logic read again after it.
    fn of(app: &AppHandle, sorted: Sorted, edit: u32) -> anyhow::Result<Self> {
        Ok(Self {
            joined: DevMoved::of(&sorted.joined),
            left: DevMoved::of(&sorted.left),
            unplaced: sorted.unplaced,
            edit,
            version: app.state::<DevLogics>().refresh()?.version,
        })
    }
}

/// An outline drawn on a map, to save.
#[derive(Deserialize, Type)]
pub(crate) struct DevOutline {
    map: String,
    /// The room's leaf.
    leaf: String,
    rings: Rings,
    floor: String,
}

impl DevOutline {
    /// Saves it in `dir` on zone `zone`, then sorts the room's entries by
    /// where they stand: a check by its pin, a switch by what sets it, an
    /// exit by where Link lands beside it, else its trigger.
    fn save(&self, app: &AppHandle, dir: &Path, zone: Key) -> anyhow::Result<Sorted> {
        let map = &self.map;
        let maps = app.state::<Maps>();
        let floors = maps.heights(app, map)?;
        let pins = maps.plando(app)?;
        let romfs = Config::load()?.romfs()?;
        let name = MapName::of(map);
        let lands = zootr_live::dev::spots(&romfs, &name)?;
        let drawn = outlined(app, &name)?;
        let switch = |hash| drawn.switches.iter().find(|s| s.hash == hash);
        let exits: HashMap<u32, [f32; 3]> = (placed_exits(&romfs)?.into_iter())
            .filter(|(e, _)| e.from == *map)
            .map(|(e, at)| {
                let landed = e.name.as_ref().and_then(|n| lands.get(n));
                (spot(&e.to, &e.to_start), landed.copied().unwrap_or(at))
            })
            .collect();
        let standing = |at: [f32; 3]| Stands {
            at: [at[0], at[2]],
            floor: floors.as_ref().map(|f| f.at(at[1])),
        };
        let stands = |t: Thing| match t {
            Thing::Check(h) => (pins.pins.iter())
                .find(|p| p.map == *map && (p.hash == h || p.also.contains(&h)))
                .map(|p| Stands {
                    at: [p.at[0], p.at[2]],
                    floor: p.floor.clone(),
                }),
            Thing::Switch(h, at) => at.or_else(|| Some(switch(h)?.at)).map(standing),
            Thing::Exit(h) => exits.get(&h).copied().map(standing),
        };
        let outline = Outline {
            ground: floors.as_ref().and_then(|f| f.ground(&self.floor)),
            rings: self.rings.clone(),
            floor: self.floor.clone(),
        };
        draw::outline_zone(dir, &self.leaf, zone, &outline, stands)
    }
}

/// Saves `outline` on zone `zone` of its room, kept to undo.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_outline_zone(
    app: AppHandle,
    outline: DevOutline,
    zone: String,
) -> Res<DevSorted> {
    blocking(move || {
        let zone = zone.parse()?;
        let (sorted, edit) = saved(&app, "outline change", |dir| outline.save(&app, dir, zone))?;
        DevSorted::of(&app, sorted, edit)
    })
    .await
}

/// A new zone, drawn and saved.
#[derive(Serialize, Type)]
pub(crate) struct DevDrawn {
    /// Its key.
    zone: String,
    sorted: DevSorted,
}

/// Adds a zone named `name` to `outline`'s room and saves the outline on
/// it, kept to undo as one. `at` is its spot, which moves inside.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_draw_zone(
    app: AppHandle,
    outline: DevOutline,
    name: String,
    at: [f32; 3],
) -> Res<DevDrawn> {
    blocking(move || {
        let ((zone, sorted), edit) = saved(&app, "new zone", |dir| {
            let zone = draw::add_zone(dir, &outline.leaf, &name, Point(at))?;
            Ok((zone, outline.save(&app, dir, zone)?))
        })?;
        Ok(DevDrawn {
            zone: zone.to_string(),
            sorted: DevSorted::of(&app, sorted, edit)?,
        })
    })
    .await
}
