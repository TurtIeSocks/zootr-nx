//! A zone's outline (hand-owned places spec, C4): joined from the game's
//! floor zones, and saved, with where the map's data puts each check,
//! switch and exit for the writer to sort.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::switches::places;
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::known::MapName;
use zootr_game::placed::Map;
use zootr_game::world::placed_exits;
use zootr_logic::rules::rooms::draw::{self, Batch, Known, OnMap, Outline, Sorted, Stands, Thing};
use zootr_logic::rules::rooms::{Key, Point, spot};
use zootr_logic::shape::{Heights, Rings, a_point_in, encloses, nearest_in};
use zootr_seed::generate::plando::PlandoPins;
use zootr_seed::map::join::joined;
use zootr_seed::map::pins::Floors;
use zootr_services::config::Config;

use super::DevLogics;
use super::undo::saved;
use crate::map::{FloorZone, Maps, floor_zones};
use crate::map_ground::Under;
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
    /// Those that moved by the outline alone, with no floor where they are.
    floorless: Vec<String>,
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
    /// About how high each corner is, by the floor zone it's nearest.
    heights: Heights,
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
        let middle = |z: &FloorZone| z.heights.iter().sum::<f32>() / 2.0;
        let heights = (rings.iter())
            .map(|r| (r.iter()).map(|c| middle(beneath(&mine, *c))).collect())
            .collect();
        Ok(DevJoined {
            rings,
            heights,
            at: [x, middle(under.unwrap_or(&first)), z],
        })
    })
    .await
}

/// The one of `zones`, which has some, nearest `p`.
fn beneath<'a>(zones: &[&'a FloorZone], p: [f32; 2]) -> &'a FloorZone {
    let far = |z: &FloorZone| {
        let [x, y] = nearest_in(&z.rings, p);
        (x - p[0]).hypot(y - p[1])
    };
    (zones.iter().copied())
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .unwrap_or(zones[0])
}

/// What saving several outlines moved, as one: a thing one zone let go and
/// another took only joined.
fn together(all: Vec<Sorted>) -> Sorted {
    let mut one = Sorted::default();
    let once = |into: &mut Vec<String>, names: Vec<String>| {
        for name in names {
            if !into.contains(&name) {
                into.push(name);
            }
        }
    };
    for sorted in all {
        one.joined.extend(sorted.joined);
        one.left.extend(sorted.left);
        once(&mut one.unplaced, sorted.unplaced);
        once(&mut one.floorless, sorted.floorless);
    }
    let joined = &one.joined;
    one.left.retain(|t| !joined.contains(t));
    one
}

impl DevSorted {
    /// What save `edit` moved, the logic read again after it.
    pub(super) fn of(app: &AppHandle, sorted: Sorted, edit: u32) -> anyhow::Result<Self> {
        Ok(Self {
            joined: DevMoved::of(&sorted.joined),
            left: DevMoved::of(&sorted.left),
            unplaced: sorted.unplaced,
            floorless: sorted.floorless,
            edit,
            version: app.state::<DevLogics>().refresh()?.version,
        })
    }
}

/// An outline drawn on a map, to save.
#[derive(Deserialize, Type)]
pub(crate) struct DevOutline {
    pub(super) map: String,
    /// The room's leaf.
    pub(super) leaf: String,
    pub(super) rings: Rings,
    pub(super) floor: String,
    /// About how high each corner is, where what drew it knows, or empty:
    /// each goes on the floor nearest. One it doesn't know keeps to the
    /// floor it was on.
    pub(super) heights: Known,
}

/// The maps one save asks about, each read once.
pub(super) struct Sorters<'a> {
    app: &'a AppHandle,
    read: RefCell<HashMap<String, Rc<Placed>>>,
}

impl<'a> Sorters<'a> {
    pub(super) fn new(app: &'a AppHandle) -> Self {
        Self {
            app,
            read: RefCell::default(),
        }
    }

    /// Map `map` as the save of `rings` asks it.
    pub(super) fn of(&self, map: &str, rings: &Rings) -> anyhow::Result<Sorter> {
        let had = self.read.borrow().get(map).cloned();
        let placed = match had {
            Some(placed) => placed,
            None => {
                let placed = Rc::new(Placed::of(self.app, map)?);
                (self.read.borrow_mut()).insert(map.to_owned(), placed.clone());
                placed
            }
        };
        Ok(Sorter {
            ground: Under::of(self.app, map, rings)?,
            placed,
        })
    }
}

/// A map as an outline's save asks it: its ground, and where its room's
/// entries stand on it.
pub(super) struct Sorter {
    ground: Option<Under>,
    placed: Rc<Placed>,
}

/// Where a map's entries stand.
struct Placed {
    map: String,
    /// Its floors by height, when it has several.
    floors: Option<Floors>,
    pins: Arc<PlandoPins>,
    /// Where each switch is set, by its hash.
    switches: HashMap<u32, [f32; 3]>,
    exits: HashMap<u32, [f32; 3]>,
}

impl Placed {
    fn of(app: &AppHandle, map: &str) -> anyhow::Result<Self> {
        let maps = app.state::<Maps>();
        let romfs = Config::load()?.romfs()?;
        let name = MapName::of(map);
        let (logic, _) = app.state::<DevLogics>().logic()?;
        let lands = zootr_live::dev::spots(&romfs, &name)?;
        Ok(Self {
            map: map.to_owned(),
            floors: maps.heights(app, map)?,
            pins: maps.plando(app)?,
            switches: places(
                &romfs,
                &Map::open(&romfs, &name)?,
                &rooms_on(&logic.book, &name),
            )?,
            exits: (placed_exits(&romfs)?.into_iter())
                .filter(|(e, _)| e.from == map)
                .map(|(e, at)| {
                    let landed = e.name.as_ref().and_then(|n| lands.get(n));
                    (spot(&e.to, &e.to_start), landed.copied().unwrap_or(at))
                })
                .collect(),
        })
    }
}

/// Where every check, switch and exit of map `map` stands.
pub(crate) fn standing(app: &AppHandle, map: &str) -> anyhow::Result<Vec<[f32; 3]>> {
    let placed = Placed::of(app, map)?;
    let checks = (placed.pins.pins.iter())
        .filter(|p| p.map == map)
        .map(|p| p.at);
    Ok(checks
        .chain(placed.switches.values().copied())
        .chain(placed.exits.values().copied())
        .collect())
}

impl OnMap for Sorter {
    /// A check stands by its pin, a switch by what sets it, an exit by
    /// where Link lands beside it, else its trigger.
    fn stands(&self, thing: Thing) -> Option<Stands> {
        let (at, floor) = match thing {
            Thing::Check(h) => (self.placed.pins.pins.iter())
                .find(|p| p.map == self.placed.map && (p.hash == h || p.also.contains(&h)))
                .map(|p| (p.at, p.floor.clone()))?,
            Thing::Switch(h, at) => {
                let at = at.or_else(|| self.placed.switches.get(&h).copied())?;
                (at, self.label(at[1]))
            }
            Thing::Exit(h) => {
                let at = *self.placed.exits.get(&h)?;
                (at, self.label(at[1]))
            }
        };
        Some(Stands { at, floor })
    }

    fn floors(&self, at: [f32; 2]) -> Vec<f32> {
        (self.ground.as_ref())
            .map(|g| g.floors(at))
            .unwrap_or_default()
    }

    fn label(&self, y: f32) -> Option<String> {
        self.placed.floors.as_ref().map(|f| f.at(y))
    }
}

impl DevOutline {
    /// Saves it in `batch` on zone `zone`, and on its match on the other
    /// age's map. Returns what moved on this one's.
    pub(super) fn save(
        &self,
        maps: &Sorters,
        batch: &mut Batch,
        zone: Key,
    ) -> anyhow::Result<Sorted> {
        let sorted = self.save_here(maps, batch, zone, false)?;
        for z in batch.zones_of(&self.leaf, zone)?.into_iter().skip(1) {
            let there = Self {
                map: z.map,
                leaf: z.leaf,
                rings: self.rings.clone(),
                floor: self.floor.clone(),
                heights: self.heights.clone(),
            };
            there.save_here(maps, batch, z.key, true)?;
        }
        Ok(sorted)
    }

    /// Saves it on zone `zone` of its own map alone, then sorts the room's
    /// entries by where they stand. With `keeps`, a corner the zone has
    /// keeps to its floor.
    fn save_here(
        &self,
        maps: &Sorters,
        batch: &mut Batch,
        zone: Key,
        keeps: bool,
    ) -> anyhow::Result<Sorted> {
        let outline = Outline {
            rings: self.rings.clone(),
            floor: self.floor.clone(),
            heights: self.heights.clone(),
            keeps,
        };
        let map = maps.of(&self.map, &self.rings)?;
        batch.outline(&self.leaf, zone, &outline, &map)
    }
}

/// An outline of a zone its room has.
#[derive(Deserialize, Type)]
pub(crate) struct DevZoneOutline {
    /// The zone's key.
    zone: String,
    outline: DevOutline,
}

/// Saves each of `outlines` on its zone, all of them or none, kept to undo
/// as one.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_outline_zones(
    app: AppHandle,
    outlines: Vec<DevZoneOutline>,
) -> Res<DevSorted> {
    blocking(move || {
        let (sorted, edit) = saved(&app, "outline change", |dir| {
            let maps = Sorters::new(&app);
            let mut batch = Batch::load(dir)?;
            let sorted = (outlines.iter())
                .map(|o| o.outline.save(&maps, &mut batch, o.zone.parse()?))
                .collect::<anyhow::Result<_>>()?;
            batch.write(dir)?;
            Ok(sorted)
        })?;
        DevSorted::of(&app, together(sorted), edit)
    })
    .await
}

/// A new zone, drawn and saved.
#[derive(Serialize, Type)]
pub(crate) struct DevDrawn {
    /// Its key.
    pub(super) zone: String,
    pub(super) sorted: DevSorted,
}

/// Makes zone `zone` of the room at `leaf` one of both ages in `dir`, its
/// outline saved on the other age's map. Returns what moved there.
fn share(maps: &Sorters, dir: &Path, leaf: &str, zone: Key) -> anyhow::Result<Sorted> {
    let (there, outline) = draw::share_zone(dir, leaf, zone)?;
    let map = maps.of(&there.map, &outline.rings)?;
    draw::outline_zone(dir, &there.leaf, there.key, &outline, &map)
}

/// Makes zone `zone` of the room at `leaf` one of both ages, or with
/// `both` off each age's its own, kept to undo as one. Returns what moved
/// on the other age's map.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_share_zone(
    app: AppHandle,
    leaf: String,
    zone: String,
    both: bool,
) -> Res<DevSorted> {
    blocking(move || {
        let zone = zone.parse()?;
        let (sorted, edit) = saved(&app, "zone's ages", |dir| match both {
            true => share(&Sorters::new(&app), dir, &leaf, zone),
            false => draw::split_zone(dir, &leaf, zone).map(|()| together(vec![])),
        })?;
        DevSorted::of(&app, sorted, edit)
    })
    .await
}

/// Adds a zone named `name` to `outline`'s room and saves the outline on
/// it, on the other age's map too when it's of `both`, kept to undo as one.
/// `at` is its spot, which moves inside.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_draw_zone(
    app: AppHandle,
    outline: DevOutline,
    name: String,
    at: [f32; 3],
    both: bool,
) -> Res<DevDrawn> {
    blocking(move || {
        let ((zone, sorted), edit) = saved(&app, "new zone", |dir| {
            let new = [DevNewZone { outline, name, at }];
            let made = added(&Sorters::new(&app), dir, &new, both)?.pop();
            made.context("no zone was added")
        })?;
        Ok(DevDrawn {
            zone: zone.to_string(),
            sorted: DevSorted::of(&app, sorted, edit)?,
        })
    })
    .await
}

/// A zone to add.
#[derive(Deserialize, Type)]
pub(crate) struct DevNewZone {
    outline: DevOutline,
    name: String,
    /// Its spot, which moves inside.
    at: [f32; 3],
}

/// Adds `zones` in `dir`, on the other age's map too when they're of `both`.
/// Returns each one's key, and what moved on its own map.
fn added(
    maps: &Sorters,
    dir: &Path,
    zones: &[DevNewZone],
    both: bool,
) -> anyhow::Result<Vec<(Key, Sorted)>> {
    let mut batch = Batch::load(dir)?;
    let keys = (zones.iter())
        .map(|z| batch.add(&z.outline.leaf, &z.name, Point(z.at), both))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let mut made = vec![];
    for (DevNewZone { outline, .. }, key) in zones.iter().zip(keys) {
        let sorted = outline.save_here(maps, &mut batch, key, false)?;
        for there in batch.zones_of(&outline.leaf, key)?.into_iter().skip(1) {
            // Its corners as high there as they came out here.
            let same = batch.outline_of(&outline.leaf, key)?;
            let map = maps.of(&there.map, &same.rings)?;
            batch.outline(&there.leaf, there.key, &same, &map)?;
        }
        made.push((key, sorted));
    }
    batch.write(dir)?;
    Ok(made)
}

/// Adds each of `zones` as [`dev_draw_zone`] does, all of them or none, kept
/// to undo as one.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_draw_zones(
    app: AppHandle,
    zones: Vec<DevNewZone>,
    both: bool,
) -> Res<DevSorted> {
    blocking(move || {
        let (sorted, edit) = saved(&app, "new zones", |dir| {
            let made = added(&Sorters::new(&app), dir, &zones, both)?;
            Ok(made.into_iter().map(|(_, sorted)| sorted).collect())
        })?;
        DevSorted::of(&app, together(sorted), edit)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A check one zone lets go as another takes it joined, and nothing
    /// went back to the room.
    #[test]
    fn a_check_that_changes_zones_only_joins() {
        let sorted = |joined: &[u64], left: &[u64]| Sorted {
            joined: joined.iter().map(|h| Thing::Check(*h)).collect(),
            left: left.iter().map(|h| Thing::Check(*h)).collect(),
            unplaced: vec!["Fake Exit".into()],
            floorless: vec!["Fake Rock".into()],
        };
        let one = together(vec![sorted(&[], &[1, 2]), sorted(&[1], &[])]);
        assert_eq!(one.joined, [Thing::Check(1)]);
        assert_eq!(one.left, [Thing::Check(2)]);
        assert_eq!(one.unplaced, ["Fake Exit"]);
        assert_eq!(one.floorless, ["Fake Rock"]);
    }
}
