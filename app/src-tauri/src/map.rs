//! The Map tab and its pop out: the pause map's pictures, a run's seed's
//! checks pinned on them, where Link is for Follow, and dev mode's
//! warp to a check.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::Context;
use ounce_romfs::Romfs;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr::area_volumes::Regions;
use zootr::config::Config;
use zootr::generate::DoorKind;
use zootr::generate::plando::{self, PlandoPins};
use zootr::history::History;
use zootr::map::art::{self, Area, Floor};
use zootr::map::links::Link;
use zootr::map::nearby::{self, Near, Way};
use zootr::map::pins::{self, Floors, FrontDoor, Pin, StonePin};
use zootr::map::rooms::GameRoom;
use zootr::map::states::{self, Following};
use zootr::placed;
use zootr::placed::Pose;
use zootr_live::dev::stand::Spot;
use zootr_live::dev::{self, Place};
use zootr_live::map::{sketch, with_plans};

use crate::baked::{Bake, Baked, kept};
use crate::bench::Benches;
use crate::tracked::Source;
use crate::{Res, blocking, icon_dump, romfs, tracked};

/// Serves the pause map's pictures at `zootr-map://localhost/<name>.png`.
pub(crate) const SCHEME: &str = "zootr-map";
/// The map pop out's window, from `tauri.conf.json`.
const WINDOW: &str = "map";

pub(crate) struct MapPictures;

impl Bake for MapPictures {
    fn bake(romfs: &Romfs, game: &Path) -> anyhow::Result<PathBuf> {
        with_plans::baked(romfs, game)
    }
}

/// The pause map's pictures.
pub(crate) type Pictures = Baked<MapPictures>;

/// What the map draws for a run's seed.
#[derive(Serialize, Type)]
pub(crate) struct MapState {
    /// The run's seed's history entry, once it has one.
    id: Option<u32>,
    areas: Vec<Area>,
    /// Each dungeon's floors that have pictures, by its picture name.
    floors: BTreeMap<String, Vec<Floor>>,
    doors: Vec<FrontDoor>,
    /// The ways from each map into another.
    links: Vec<Link>,
    pins: Vec<Pin>,
    /// Each gossip stone, in a seed with stone hints.
    stones: Vec<StonePin>,
}

/// A seed's checks and stones where they stand.
type Pins = (Vec<Pin>, Vec<StonePin>);

/// What a dump gives the map, read once and kept on disk.
#[derive(Serialize, Deserialize)]
struct Dump {
    areas: Vec<Area>,
    floors: BTreeMap<String, Vec<Floor>>,
    doors: Vec<FrontDoor>,
    links: Vec<Link>,
    /// Each dungeon map's floors by height, for pins and Follow.
    heights: HashMap<String, Floors>,
    /// The areas of each map holding several, for Follow.
    regions: HashMap<String, Regions>,
    /// Each room plan's floor, for Follow.
    rooms: Vec<sketch::RoomFloor>,
    /// Each dungeon's rooms as the game's map draws them, by its picture
    /// name, then floor.
    game_rooms: zootr::map::rooms::Rooms,
}

#[derive(Default)]
pub(crate) struct Maps {
    dump: Mutex<Option<(PathBuf, Arc<Dump>)>>,
    pins: Mutex<Option<(u32, Arc<Pins>)>>,
    /// The bench seed's pins, by its version.
    bench: Mutex<Option<(u32, Arc<Vec<Pin>>)>>,
    /// Every check a plando can pin, by the dump it came from.
    plando: Mutex<Option<(PathBuf, Arc<PlandoPins>)>>,
}

impl Maps {
    fn dump(&self, app: &AppHandle) -> anyhow::Result<Arc<Dump>> {
        let config = Config::load()?;
        let game = icon_dump(&config)?;
        held(&self.dump, game.clone(), || {
            kept(&game, "map", || Dump::read(app, &config, &game))
        })
    }

    fn state(&self, app: &AppHandle, source: &Source) -> anyhow::Result<MapState> {
        let dump = self.dump(app)?;
        let (id, (mut pins, stones)) = match source {
            Source::Bench => (None, self.bench_pins(app, &dump.heights)?),
            _ => {
                let history = History::load()?;
                let id = tracked::tracked(source, &history)?.and_then(|t| t.seed);
                let pins = match id {
                    Some(id) => self.pins(id, &history, &dump.heights)?.as_ref().clone(),
                    None => (vec![], vec![]),
                };
                (id, pins)
            }
        };
        // A map with no drawing keeps no pins: its checks list off the map.
        pins.retain(|p| !pins::LEFT_OUT.contains(&p.map.as_str()));
        Ok(MapState {
            id,
            areas: dump.areas.clone(),
            floors: dump.floors.clone(),
            doors: dump.doors.clone(),
            links: dump.links.clone(),
            pins,
            stones,
        })
    }

    /// Every check a plando can pin, where it stands.
    pub(crate) fn plando(&self, app: &AppHandle) -> anyhow::Result<Arc<PlandoPins>> {
        let dump = self.dump(app)?;
        let config = Config::load()?;
        let game = icon_dump(&config)?;
        held(&self.plando, game.clone(), || {
            kept(&game, "plando", || {
                plando::pins(&romfs(&config)?, &dump.heights)
            })
        })
    }

    fn pins(
        &self,
        id: u32,
        history: &History,
        heights: &HashMap<String, Floors>,
    ) -> anyhow::Result<Arc<Pins>> {
        held(&self.pins, id, || {
            let report = history.report(id)?;
            let romfs = romfs(&Config::load()?)?;
            let stones = match report.stones.is_empty() {
                true => vec![],
                false => pins::stones(&romfs, heights)?,
            };
            Ok((pins::pins_on(&romfs, heights, &report.spots)?, stones))
        })
    }

    /// The bench seed's checks where they stand, none before its first
    /// shuffle.
    fn bench_pins(
        &self,
        app: &AppHandle,
        heights: &HashMap<String, Floors>,
    ) -> anyhow::Result<Pins> {
        let Some(benched) = app.state::<Benches>().held() else {
            return Ok((vec![], vec![]));
        };
        let pins = held(&self.bench, benched.version, || {
            let romfs = romfs(&Config::load()?)?;
            pins::pins_on(&romfs, heights, &benched.bench.spots)
        })?;
        Ok((pins.as_ref().clone(), vec![]))
    }

    /// The pause map's areas, and how each map holding several splits
    /// between them.
    pub(crate) fn areas(
        &self,
        app: &AppHandle,
    ) -> anyhow::Result<(Vec<Area>, HashMap<String, Regions>)> {
        let dump = self.dump(app)?;
        Ok((dump.areas.clone(), dump.regions.clone()))
    }

    /// Map `map`'s floors by height, when it's a dungeon's or has a plan.
    pub(crate) fn heights(&self, app: &AppHandle, map: &str) -> anyhow::Result<Option<Floors>> {
        Ok(self.dump(app)?.heights.get(map).cloned())
    }

    /// Reads the dump's map and plando pins ahead of the first look.
    pub(crate) fn warm(&self, app: &AppHandle) -> anyhow::Result<()> {
        self.plando(app).map(drop)
    }
}

impl Dump {
    fn read(app: &AppHandle, config: &Config, game: &Path) -> anyhow::Result<Self> {
        let romfs = romfs(config)?;
        let names = art::names(&app.state::<Pictures>().folder()?)?;
        let mut areas = art::areas(&romfs, game)?;
        areas.extend(sketch::areas(&romfs, game)?);
        let floors = art::drawn_floors(&mut areas, &names);
        let heights = with_plans::floors(&romfs, game)?;
        let regions = Regions::all(&romfs)?;
        let links = zootr::map::links::links(&romfs, &heights, &regions)?;
        let rooms = sketch::room_floors(&romfs, game)?;
        let game_rooms = zootr::map::rooms::rooms(&romfs, game, &areas, &floors)?;
        Ok(Dump {
            game_rooms,
            areas,
            floors,
            doors: pins::doors(&links),
            links,
            heights,
            regions,
            rooms,
        })
    }
}

/// What `slot` holds for `key`, loaded into it by `load` when it holds
/// nothing or another key's.
fn held<K: PartialEq, T>(
    slot: &Mutex<Option<(K, Arc<T>)>>,
    key: K,
    load: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<Arc<T>> {
    let mut slot = slot.lock().unwrap();
    if let Some((had, kept)) = slot.as_ref()
        && *had == key
    {
        return Ok(kept.clone());
    }
    let loaded = Arc::new(load()?);
    *slot = Some((key, loaded.clone()));
    Ok(loaded)
}

/// The map's pictures, pins and doors for `source`'s seed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_state(app: AppHandle, source: Source) -> Res<MapState> {
    blocking(move || app.state::<Maps>().state(&app, &source)).await
}

/// Dungeon `dungeon`'s rooms as the game's map draws them, by floor: each
/// floor's room mask traced.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_game_rooms(
    app: AppHandle,
    dungeon: String,
) -> Res<BTreeMap<String, Vec<GameRoom>>> {
    blocking(move || {
        let dump = app.state::<Maps>().dump(&app)?;
        Ok(dump.game_rooms.get(&dungeon).cloned().unwrap_or_default())
    })
    .await
}

/// A way between two of a dungeon's rooms.
#[derive(Clone, Serialize, Type)]
pub(crate) struct GameLink {
    from: u32,
    to: u32,
    /// How it goes, as a room file writes it: walk, door, drop and so on.
    via: String,
    /// The floor it leaves from, and where: x and z in m.
    floor: String,
    at: [f32; 2],
    /// The floor it lands on, and where.
    lands: String,
    land: [f32; 2],
    /// Whether it lands higher than it leaves.
    up: bool,
    /// The way between floors it takes, which every link through one pit
    /// or one ladder shares: none on one floor.
    gate: Option<u32>,
}

/// Map `map`'s ways between its rooms as the game's map draws them. Read
/// from its nav graph on each call: the page keeps them.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_game_links(map: String) -> Res<Vec<GameLink>> {
    blocking(move || {
        let config = Config::load()?;
        let game = icon_dump(&config)?;
        let found = zootr_live::map::room_links::links(&romfs(&config)?, &game, &map)?;
        let links = found.map(|f| f.links).unwrap_or_default();
        Ok((links.into_iter())
            .map(|l| GameLink {
                from: l.from,
                to: l.to,
                via: l.via.word().to_string(),
                floor: l.floor,
                at: [l.at[0], l.at[2]],
                lands: l.lands,
                land: [l.land[0], l.land[2]],
                up: l.land[1] > l.at[1],
                gate: l.gate.map(|g| g as u32),
            })
            .collect())
    })
    .await
}

/// A stretch of floor of one surface in one room (derive from rooms spec,
/// step 3).
#[derive(Clone, Serialize, Deserialize, Type)]
pub(crate) struct FloorZone {
    /// The game's room number, none on an area's map.
    room: Option<u32>,
    /// Its room's name in logic's rooms, when logic has it.
    name: Option<String>,
    /// ground, water, poison water, poison bog or lava.
    surface: String,
    /// Its area seen from above, in m2.
    area: f32,
    /// Its lowest and highest floor, in m.
    heights: [f32; 2],
    /// The dungeon floor it draws on, none on an area's map.
    floor: Option<String>,
    /// Its outline: rings of x, z points in m, drawn even-odd.
    rings: Vec<Vec<[f32; 2]>>,
    /// Under 1 m2: most likely a navmesh sliver.
    small: bool,
}

/// What `build` reads from the dump for map `map`, kept as
/// `<what>/<map>.json` until the dump or the app changes ([`kept`]): a
/// big area's zones take minutes to build.
fn kept_for<T: Serialize + DeserializeOwned>(
    what: &str,
    map: &str,
    build: impl FnOnce(&Romfs, &Path, &str) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let plain = !map.is_empty() && map.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    anyhow::ensure!(plain, "{map} isn't a map name");
    let config = Config::load()?;
    let game = icon_dump(&config)?;
    kept(&game, &format!("{what}/{map}"), || {
        build(&romfs(&config)?, &game, map)
    })
}

/// Map `map`'s floor zones, kept on disk until the dump or the app
/// changes.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_floor_zones(map: String) -> Res<Vec<FloorZone>> {
    blocking(move || kept_for("zones", &map, floor_zones_of)).await
}

/// [`map_floor_zones`], built.
fn floor_zones_of(romfs: &Romfs, game: &Path, map: &str) -> anyhow::Result<Vec<FloorZone>> {
    let zones = zootr_live::map::zones::zones(romfs, game, map)?;
    Ok((zones.into_iter())
        .map(|z| FloorZone {
            room: z.room,
            name: z.name,
            surface: z.surface.name().to_string(),
            area: z.area,
            heights: z.heights,
            floor: z.floor,
            rings: z.rings,
            small: z.small,
        })
        .collect())
}

/// One thing on a map Link interacts with, or an enemy spawn (derive from
/// rooms spec, step 4).
#[derive(Clone, Serialize, Deserialize, Type)]
pub(crate) struct MapObject {
    /// enemy, hookshot, climb, crawl, door, chest, obstacle, switch,
    /// torch, platform, breakable, tree, soil, person, item, sign, wall or other.
    kind: String,
    /// Its actor's name.
    name: String,
    /// Its placement's own name, when it has one.
    label: Option<String>,
    /// Where it stands: x, y (up), z in m.
    at: [f32; 3],
    /// The game's room number, none on an area's map.
    room: Option<u32>,
    /// The surface of the floor zone it stands on, none off any zone.
    surface: Option<String>,
    /// The dungeon floor it draws on, none on an area's map.
    floor: Option<String>,
    /// A wall's outline seen from above: x, z points in m. None for the
    /// rest, which stand at a point.
    ring: Option<Vec<[f32; 2]>>,
    /// What a wall stops: foot, climbing, unridable.
    stops: Option<String>,
}

/// Map `map`'s objects, kept on disk until the dump or the app changes.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_objects(map: String) -> Res<Vec<MapObject>> {
    blocking(move || kept_for("objects", &map, map_objects_of)).await
}

/// [`map_objects`], built.
fn map_objects_of(romfs: &Romfs, game: &Path, map: &str) -> anyhow::Result<Vec<MapObject>> {
    let (objects, _) = zootr_live::map::objects::objects(romfs, game, map)?;
    Ok((objects.into_iter())
        .map(|o| MapObject {
            kind: o.kind.name().to_string(),
            name: o.name,
            label: o.label,
            at: o.at,
            room: o.room,
            surface: o.surface.map(|s| s.name().to_string()),
            floor: o.floor,
            stops: o.footprint.as_ref().map(|f| f.stops()),
            ring: o.footprint.map(|f| f.ring),
        })
        .collect())
}

/// A hookshot target and the floor Link can use it from (derive from rooms
/// spec, step 6).
#[derive(Clone, Serialize, Deserialize, Type)]
pub(crate) struct MapHook {
    /// Its actor's name.
    name: String,
    /// Its placement's own name, when it has one.
    label: Option<String>,
    /// Where a pull is aimed: x, y (up), z in m.
    at: [f32; 3],
    /// The dungeon floor it draws on, none on an area's map.
    floor: Option<String>,
    /// The floor zone its pull lands Link in, in words, none where no
    /// floor is under it.
    lands: Option<String>,
    /// The Hookshot's reach, then the Longshot's.
    reach: Vec<MapReach>,
}

/// The floor one weapon reaches a target from.
#[derive(Clone, Serialize, Deserialize, Type)]
pub(crate) struct MapReach {
    /// hookshot or longshot.
    weapon: String,
    /// How far from Link's hand its tip sticks, in m.
    range: f32,
    /// How many floor zones that floor lies in.
    zones: u32,
    /// Its outline on each dungeon floor.
    parts: Vec<MapReachPart>,
}

/// The floor in a weapon's reach on one dungeon floor.
#[derive(Clone, Serialize, Deserialize, Type)]
pub(crate) struct MapReachPart {
    /// The dungeon floor, none on an area's map.
    floor: Option<String>,
    /// Rings of x, z points in m, drawn even-odd.
    rings: Vec<Vec<[f32; 2]>>,
}

/// Map `map`'s hookshot targets, each with the floor in each weapon's
/// reach, kept on disk until the dump or the app changes.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_hooks(map: String) -> Res<Vec<MapHook>> {
    blocking(move || kept_for("hooks", &map, map_hooks_of)).await
}

/// [`map_hooks`], built.
fn map_hooks_of(romfs: &Romfs, game: &Path, map: &str) -> anyhow::Result<Vec<MapHook>> {
    let (hooks, zones) = zootr_live::map::hooks::hooks(romfs, game, map)?;
    let said = |z: usize| {
        let zone = &zones[z];
        let surface = zone.surface.name();
        match (zone.room, &zone.name) {
            (Some(_), Some(name)) => format!("{surface} in {name}"),
            (Some(room), None) => format!("{surface} in room {room}"),
            (None, _) => surface.to_string(),
        }
    };
    Ok((hooks.into_iter())
        .map(|h| MapHook {
            name: h.name,
            label: h.label,
            at: h.at,
            floor: h.floor,
            lands: h.lands.map(said),
            reach: (h.reach.into_iter())
                .map(|r| MapReach {
                    weapon: r.weapon.to_string(),
                    range: r.range,
                    zones: r.zones.len() as u32,
                    parts: (r.parts.into_iter())
                        .map(|p| MapReachPart {
                            floor: p.floor,
                            rings: p.rings,
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect())
}

/// Every check a plando can pin, and where each stands on the map.
#[tauri::command]
#[specta::specta]
pub(crate) async fn plando_pins(app: AppHandle) -> Res<PlandoPins> {
    blocking(move || Ok(app.state::<Maps>().plando(&app)?.as_ref().clone())).await
}

/// Where Link is, as the map shows it.
#[derive(Serialize, Type)]
pub(crate) struct Here {
    /// His map, by Banc param name.
    pub(crate) map: String,
    /// x, y (up), z in m: the lake and the ranch share Hyrule Field's
    /// map, so the spot picks between their pictures.
    pub(crate) at: [f32; 3],
    /// In a dungeon, the floor its map shows him on.
    pub(crate) floor: Option<String>,
    /// Which way he faces, in radians: toward `(sin, 0, cos)` of it.
    yaw: f32,
    /// Whether he's a child: a dungeon's map is both ages'.
    child: bool,
    /// The area he stands in, where his map holds several (the field
    /// holds the ranch and the lake).
    area: Option<String>,
    /// The room plan whose floor he stands on: a grotto's, or a room's
    /// past its picture's edge.
    pub(crate) room: Option<String>,
}

/// Where Link is in the running game, for Follow. Fails with no game.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_here(app: AppHandle) -> Res<Here> {
    blocking(move || here(&app)).await
}

/// The way the running game draws each dungeon floor it draws several
/// ways, for the map to follow. Fails with no game.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_states(app: AppHandle) -> Res<Following> {
    blocking(move || {
        let dev = crate::dev_panel::dev_game()?;
        let (game, global) = (dev.game(), dev.global());
        let bools = zootr_live::live::bools(game, global, &states::BOOLS)?;
        let level = zootr_live::live::value(game, global, states::WATER_LEVEL)?;
        let level = i32::from_le_bytes(level.get(..4).context("a short water level")?.try_into()?);
        let dump = app.state::<Maps>().dump(&app)?;
        Ok(states::following(&dump.floors, |hash| match states::BOOLS
            .iter()
            .position(|b| *b == hash)
        {
            Some(i) => i64::from(bools[i]),
            None if hash == states::WATER_LEVEL => i64::from(level),
            None => 0,
        }))
    })
    .await
}

/// Where Link is in the running game, as the map shows it.
pub(crate) fn here(app: &AppHandle) -> anyhow::Result<Here> {
    let dev = crate::dev_panel::dev_game()?;
    // One question to the hook: the map polls this often.
    let at = dev.link()?;
    let (map, room) = dev.map_room()?;
    let yaw = dev.yaw()?;
    let child = dev.child()?;
    let dump = app.state::<Maps>().dump(app)?;
    let (map, mut floor) = zootr::map::pins::followed(&dump.heights, &map, room, at[1]);
    let area = (dump.regions.get(&map))
        .and_then(|r| r.link_at(at, child))
        .map(str::to_owned);
    let room = (dump.rooms.iter())
        .find(|r| r.map == map && r.holds(at))
        .map(|r| r.id.clone());
    if let Some(room) = &room {
        floor = dump.heights.get(room).map(|f| f.at(at[1]));
    }
    Ok(Here {
        map,
        at,
        floor,
        yaw,
        child,
        area,
        room,
    })
}

/// A shuffled door as the Checks page has it: what Link found behind it.
#[derive(Deserialize, Type)]
pub(crate) struct DoorWay {
    id: String,
    kind: DoorKind,
    found: Option<String>,
}

/// How near each check of the run's seed is to Link, by its hash, and
/// where he stood when asked.
#[derive(Serialize, Type)]
pub(crate) struct Nearby {
    map: String,
    at: [f32; 3],
    checks: HashMap<String, Near>,
}

/// How near each check is to Link in the running game, for the Checks
/// page's Nearest. `doors` are the seed's shuffled doors as the page has
/// them, so the sort goes only through those Link has found. Fails with
/// no game.
#[tauri::command]
#[specta::specta]
pub(crate) async fn checks_nearby(
    app: AppHandle,
    run: Option<String>,
    doors: Vec<DoorWay>,
) -> Res<Nearby> {
    blocking(move || {
        let here = here(&app)?;
        let maps = app.state::<Maps>();
        let dump = maps.dump(&app)?;
        let history = History::load()?;
        let Some(id) = tracked::tracked(&run.into(), &history)?.and_then(|t| t.seed) else {
            return Ok(Nearby {
                map: here.map,
                at: here.at,
                checks: HashMap::new(),
            });
        };
        let (pins, _) = maps.pins(id, &history, &dump.heights)?.as_ref().clone();
        let ways: Vec<Way> = (doors.iter())
            .map(|d| Way {
                id: &d.id,
                kind: d.kind,
                found: d.found.as_deref(),
            })
            .collect();
        let links = nearby::known(&dump.links, &ways);
        let spots = (pins.iter())
            .flat_map(|p| {
                std::iter::once(p.hash)
                    .chain(p.also.iter().copied())
                    .map(move |h| (h, p))
            })
            .map(|(hash, p)| (hash, p.map.as_str(), p.at));
        let checks = nearby::nearby(&links, &here.map, here.at, spots)
            .into_iter()
            .map(|(hash, near)| (hash.to_string(), near))
            .collect();
        Ok(Nearby {
            map: here.map,
            at: here.at,
            checks,
        })
    })
    .await
}

/// What the pause map would leave out in the running game.
#[derive(Serialize, Type)]
pub(crate) struct Unseen {
    /// Dungeons whose map Link hasn't found, by map name.
    unmapped: Vec<String>,
    /// Areas Link hasn't visited, by name.
    unvisited: Vec<String>,
}

/// What the pause map would leave out, for the map's reveal setting.
/// Fails with no game.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_unseen(app: AppHandle) -> Res<Unseen> {
    blocking(move || {
        let dev = crate::dev_panel::dev_game()?;
        let dump = app.state::<Maps>().dump(&app)?;
        let names = dump.areas.iter().map(|a| a.name.as_str());
        Ok(Unseen {
            unmapped: dev.maps_unfound()?.into_iter().map(String::from).collect(),
            unvisited: dev.unvisited(names).into_iter().map(String::from).collect(),
        })
    })
    .await
}

/// Teleport Link to a map placing check `hash`, then to `spot` by its
/// placement: dev mode's "Warp here". Says what the game did.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_warp_check(app: AppHandle, hash: String, spot: Spot) -> Res<String> {
    blocking(move || {
        let hash: u64 = (hash.parse()).with_context(|| format!("{hash} isn't a check"))?;
        let config = Config::load()?;
        let romfs = romfs(&config)?;
        let every = app.state::<Maps>().plando(&app)?;
        let check = (every.spots.iter())
            .find(|s| s.hash == hash)
            .with_context(|| format!("{hash} isn't a check the map pins"))?;
        let maps = placed::poses_in(&romfs, &check.area)?;
        let mut on = placed(&maps, &[hash]);
        if on.is_empty() {
            on = placed(&maps, &stand_ins(&romfs, hash)?);
        }
        let places = app.state::<crate::dev_panel::Places>().get(&config)?;
        let game = crate::dev_panel::dev_game()?;
        let (place, near) = arrival(&on, &places, game.child()?, |map| dev::spots(&romfs, map))?
            .with_context(|| format!("no exit arrives in a map placing {}", check.name()))?;
        let near = near.to_string();
        let game_dir = config.game.as_ref().context("Set the game dump first")?;
        let went = game.teleport(
            &romfs,
            game_dir,
            &place.to_string(),
            Some(&near),
            spot,
            None,
        )?;
        Ok(went.to_string())
    })
    .await
}

/// A placement standing for a check: in which map, its hash, and where.
#[derive(Debug, PartialEq)]
struct Placed {
    map: String,
    hash: u64,
    at: [f32; 3],
}

/// Where the first of `hashes` each of an area's `maps` places stands.
fn placed(maps: &BTreeMap<String, HashMap<u64, Pose>>, hashes: &[u64]) -> Vec<Placed> {
    (maps.iter())
        .filter_map(|(map, poses)| {
            let (&hash, pose) = hashes.iter().find_map(|h| poses.get_key_value(h))?;
            Some(Placed {
                map: map.clone(),
                hash,
                at: pose.at,
            })
        })
        .collect()
}

/// What stands for check `hash` where no map places it: a gift's givers,
/// a silver rupee's rupee. As [`pins::pins_on`] pins it.
fn stand_ins(romfs: &Romfs, hash: u64) -> anyhow::Result<Vec<u64>> {
    if let Some(givers) = zootr::map::givers::givers(romfs)?.remove(&hash) {
        return Ok(givers);
    }
    Ok((zootr::silver::spots(romfs)?.into_iter())
        .filter(|&(_, _, copy)| copy == hash)
        .map(|(_, rupee, _)| rupee)
        .collect())
}

/// Where a warp to a check lands, and the placement to stand beside: a
/// map of `on` an exit arrives in, one Link's age (`child`) needs no
/// switch for first and an alternative map last, then that map's
/// arrival nearest the placement, by where `spots` puts each.
fn arrival(
    on: &[Placed],
    places: &BTreeSet<Place>,
    child: bool,
    spots: impl Fn(&str) -> anyhow::Result<HashMap<String, [f32; 3]>>,
) -> anyhow::Result<Option<(Place, u64)>> {
    let mut maps: Vec<&Placed> = on.iter().collect();
    maps.sort_by_key(|p| {
        let switch = placed::era(&p.map).is_some_and(|c| c != child);
        (
            switch,
            zootr::world::plain_map(&p.map) != p.map,
            p.map.clone(),
        )
    });
    for p in maps {
        let arrivals: Vec<&Place> = places.iter().filter(|a| a.map == p.map).collect();
        if arrivals.is_empty() {
            continue;
        }
        let nearest = nearest_first(arrivals, &spots(&p.map)?, p.at);
        return Ok(nearest.first().map(|&a| (a.clone(), p.hash)));
    }
    Ok(None)
}

/// `arrivals` by where `spots` puts each, the nearest `at` first. One
/// `spots` has no place for goes last.
pub(crate) fn nearest_first<'a>(
    arrivals: impl IntoIterator<Item = &'a Place>,
    spots: &HashMap<String, [f32; 3]>,
    at: [f32; 3],
) -> Vec<&'a Place> {
    let away = |a: &Place| {
        (spots.get(&a.spot)).map_or(f32::INFINITY, |s| {
            (0..3).map(|i| (s[i] - at[i]).powi(2)).sum::<f32>()
        })
    };
    let mut sorted: Vec<&Place> = arrivals.into_iter().collect();
    sorted.sort_by(|a, b| away(a).total_cmp(&away(b)));
    sorted
}

/// Opens the map pop out, or brings it forward.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_pop_out(app: AppHandle) -> Res<()> {
    crate::pop_out::open(&app, WINDOW)
}

/// Opens the minimap, or brings it forward: the map, bare, as an overlay
/// over the game in place of its own minimap.
#[tauri::command]
#[specta::specta]
pub(crate) async fn minimap_pop_out(app: AppHandle) -> Res<()> {
    crate::pop_out::open(&app, crate::pop_out::MINIMAP)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(map: &str, spot: &str) -> Place {
        Place {
            map: map.into(),
            spot: spot.into(),
        }
    }

    fn on(map: &str, hash: u64, at: [f32; 3]) -> Placed {
        Placed {
            map: map.into(),
            hash,
            at,
        }
    }

    /// Two arrivals in the child field, one in the adult field, one in
    /// the field's alternative map.
    fn places() -> BTreeSet<Place> {
        BTreeSet::from([
            place("FakeField_Child", "FakeGate"),
            place("FakeField_Child", "FakeBridge"),
            place("FakeField_Adult", "FakeGate"),
            place("FakeField_Adult_Alternative", "FakeGate"),
        ])
    }

    fn spots(_: &str) -> anyhow::Result<HashMap<String, [f32; 3]>> {
        Ok(HashMap::from([
            ("FakeGate".to_string(), [0.0, 0.0, 0.0]),
            ("FakeBridge".to_string(), [100.0, 0.0, 0.0]),
        ]))
    }

    #[test]
    fn a_warp_lands_at_the_arrival_nearest_the_check() {
        let field = [on("FakeField_Child", 7, [90.0, 0.0, 0.0])];
        let (to, near) = arrival(&field, &places(), true, spots).unwrap().unwrap();
        assert_eq!(to, place("FakeField_Child", "FakeBridge"));
        assert_eq!(near, 7);
    }

    #[test]
    fn a_warp_keeps_links_age_where_it_can_and_switches_where_it_must() {
        let both = [
            on("FakeField_Adult_Alternative", 7, [0.0; 3]),
            on("FakeField_Adult", 7, [0.0; 3]),
            on("FakeField_Child", 7, [0.0; 3]),
        ];
        let to = |child| arrival(&both, &places(), child, spots).unwrap().unwrap().0;
        assert_eq!(to(true), place("FakeField_Child", "FakeGate"));
        assert_eq!(to(false), place("FakeField_Adult", "FakeGate"));
        let adult = [on("FakeField_Adult", 7, [0.0; 3])];
        let (to, _) = arrival(&adult, &places(), true, spots).unwrap().unwrap();
        assert_eq!(to, place("FakeField_Adult", "FakeGate"), "switches age");
    }

    #[test]
    fn arrivals_sort_nearest_first_and_unplaced_last() {
        let all = places();
        let child = all.iter().filter(|p| p.map == "FakeField_Child");
        let mut spots = spots("").unwrap();
        let sorted = nearest_first(child.clone(), &spots, [80.0, 0.0, 0.0]);
        assert_eq!(
            sorted,
            [
                &place("FakeField_Child", "FakeBridge"),
                &place("FakeField_Child", "FakeGate")
            ]
        );
        spots.remove("FakeBridge");
        let sorted = nearest_first(child, &spots, [80.0, 0.0, 0.0]);
        assert_eq!(sorted[1], &place("FakeField_Child", "FakeBridge"));
    }

    #[test]
    fn a_map_name_that_isnt_plain_is_refused_before_anything_builds() {
        for map in ["", "../FakeMap", "Fake/Map", "Fake.Map"] {
            let built = kept_for("zones", map, |_, _, _| -> anyhow::Result<u8> {
                panic!("{map} built")
            });
            assert!(built.is_err(), "{map:?}");
        }
    }

    #[test]
    fn a_check_in_no_map_an_exit_arrives_in_has_no_warp() {
        let inside = [on("FakeShed", 7, [0.0; 3])];
        assert_eq!(arrival(&inside, &places(), true, spots).unwrap(), None);
        assert_eq!(arrival(&[], &places(), true, spots).unwrap(), None);
    }

    #[test]
    fn a_check_stands_where_its_own_placement_does_else_a_stand_in() {
        let pose = |x| Pose {
            at: [x, 0.0, 0.0],
            rotate: [0.0; 3],
            scale: [1.0; 3],
        };
        let maps = BTreeMap::from([
            (
                "FakeField_Child".to_string(),
                HashMap::from([(7, pose(1.0)), (8, pose(2.0))]),
            ),
            (
                "FakeField_Adult".to_string(),
                HashMap::from([(8, pose(3.0))]),
            ),
            ("FakeShed".to_string(), HashMap::new()),
        ]);
        assert_eq!(
            placed(&maps, &[7]),
            [on("FakeField_Child", 7, [1.0, 0.0, 0.0])]
        );
        assert_eq!(
            placed(&maps, &[7, 8]),
            [
                on("FakeField_Adult", 8, [3.0, 0.0, 0.0]),
                on("FakeField_Child", 7, [1.0, 0.0, 0.0]),
            ]
        );
    }
}
