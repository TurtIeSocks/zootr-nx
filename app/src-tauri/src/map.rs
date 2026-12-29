//! The Map tab and its pop out: the pause map's pictures, a run's seed's
//! checks pinned on them, where Link is for Follow, and dev mode's
//! warp to a check.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Context;
use ounce_romfs::Romfs;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::derive::rooms::beans::every_check;
use zootr_derive::map::drawn::Drawn;
use zootr_derive::map::hooks;
use zootr_derive::map::with_plans;
use zootr_derive::map::zones::Zone;
use zootr_game::known::MapName;
use zootr_game::per_dump::kept;
use zootr_ids::settings::{Setting, Settings};
use zootr_live::dev::looking::Looking;
use zootr_live::dev::on_map::OnMap;
use zootr_live::dev::stand::Spot;
use zootr_logic::area_volumes::Regions;
use zootr_seed::generate::DoorKind;
use zootr_seed::generate::plando::{self, PlandoPins};
use zootr_seed::map::art::{Area, Floor};
use zootr_seed::map::dogs;
use zootr_seed::map::links::Link;
use zootr_seed::map::nearby::{self, Near, Way};
use zootr_seed::map::pins::{self, Floors, FrontDoor, HintPin, Pin};
use zootr_seed::map::rooms::GameRoom;
use zootr_seed::map::shown;
use zootr_seed::map::states::Following;
use zootr_seed::unshuffled;
use zootr_services::config::Config;
use zootr_services::history::History;

use crate::baked::{Bake, Baked};
use crate::bench::Benches;
use crate::shared_answer::Shared;
use crate::tracked::Source;
use crate::{Res, blocking, held, icon_dump, icon_romfs, tracked};

/// Serves the pause map's pictures at `zootr-map://localhost/<name>.png`.
pub(crate) const SCHEME: &str = "zootr-map";

pub(crate) struct MapPictures;

impl Bake for MapPictures {
    fn bake(romfs: &Romfs) -> anyhow::Result<PathBuf> {
        with_plans::baked(romfs)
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
    /// Where each of its hints is told: gossip stones and tellers.
    hints: Vec<HintPin>,
    /// Where each of its dogs stands, found or not, in a seed that lists
    /// them.
    dogs: Vec<HintPin>,
    /// Its seed fills Lake Hylia from the start.
    refilled: bool,
    /// The areas the Water Temple's end changes for an adult, by name, and
    /// whether each has another map from then on.
    thaws: BTreeMap<String, bool>,
}

/// A seed's checks, hints and dogs where they stand.
type Pins = (Vec<Pin>, Vec<HintPin>, Vec<HintPin>);

/// A dump, and a seed's number.
type Seed = (PathBuf, u32);

#[derive(Default)]
pub(crate) struct Maps {
    /// What a dump gives the map, read once and kept on disk.
    dump: Mutex<Option<(PathBuf, Arc<Drawn>)>>,
    /// A seed's pins, by the dump and its number in the history.
    pins: Mutex<Option<(Seed, Arc<Pins>)>>,
    /// The bench seed's pins, by the dump and its version.
    bench: Mutex<Option<(Seed, Arc<Vec<Pin>>)>>,
    /// Every check a plando can pin, by the dump it came from.
    plando: Mutex<Option<(PathBuf, Arc<PlandoPins>)>>,
}

/// What the map draws from one dump, with the config that named it, so
/// what's read after goes with the same one.
struct Dump {
    config: Config,
    game: PathBuf,
    drawn: Arc<Drawn>,
}

impl Maps {
    /// The dump the config names now, and what it gives the map.
    fn dump(&self, app: &AppHandle) -> anyhow::Result<Dump> {
        let config = Config::load()?;
        let game = icon_dump(&config)?;
        let drawn = held(&self.dump, game.clone(), || {
            let romfs = config.romfs()?;
            kept(&romfs, "map", || {
                let pictures = app.state::<Pictures>().folder()?;
                Drawn::read(&romfs, &pictures)
            })
        })?;
        Ok(Dump {
            config,
            game,
            drawn,
        })
    }

    fn state(&self, app: &AppHandle, source: &Source) -> anyhow::Result<MapState> {
        let dump = self.dump(app)?;
        let refills = |s: &Settings| s.has(Setting::LakeRefilled);
        let (id, refilled, (mut pins, hints, dogs)) = match source {
            Source::Bench => {
                let held = app.state::<Benches>().held();
                let refilled = held.is_some_and(|b| refills(&b.settings));
                (None, refilled, self.bench_pins(app, &dump)?)
            }
            _ => {
                let history = History::load()?;
                let id = tracked::tracked(app, source, &history)?.and_then(|t| t.seed);
                let pins = match id {
                    Some(id) => {
                        let (mut pins, hints, dogs) =
                            self.pins(id, &history, &dump)?.as_ref().clone();
                        pins.extend(self.unshuffled(app, &pins)?);
                        (pins, hints, dogs)
                    }
                    None => Pins::default(),
                };
                let entry = id.and_then(|id| history.get(id).ok());
                (id, entry.is_some_and(|e| refills(&e.settings)), pins)
            }
        };
        // A map with no drawing keeps no pins: its checks list off the map.
        pins.retain(|p| !p.left_out());
        let drawn = &dump.drawn;
        Ok(MapState {
            id,
            areas: drawn.areas.clone(),
            floors: drawn.floors.clone(),
            doors: drawn.doors.clone(),
            links: drawn.links.clone(),
            pins,
            hints,
            dogs,
            refilled,
            thaws: (drawn.areas.iter().filter(|a| shown::thaws(a)))
                .map(|a| (a.name.clone(), shown::second_map(a)))
                .collect(),
        })
    }

    /// Every check a plando can pin, where it stands.
    pub(crate) fn plando(&self, app: &AppHandle) -> anyhow::Result<Arc<PlandoPins>> {
        let dump = self.dump(app)?;
        held(&self.plando, dump.game.clone(), || {
            let romfs = dump.config.romfs()?;
            kept(&romfs, "plando", || {
                plando::pins(&romfs, &dump.drawn.heights)
            })
        })
    }

    /// The Skulltulas and heart pieces a seed dealing `dealt` leaves
    /// unshuffled, where they stand.
    fn unshuffled(&self, app: &AppHandle, dealt: &[Pin]) -> anyhow::Result<Vec<Pin>> {
        let dealt: HashSet<u64> = dealt.iter().map(|p| p.hash).collect();
        let every = self.plando(app)?;
        let left: HashSet<u64> = (every.spots.iter())
            .filter(|s| unshuffled::gives(&s.vanilla) && !dealt.contains(&s.hash))
            .map(|s| s.hash)
            .collect();
        let pins = every.pins.iter().filter(|p| left.contains(&p.hash));
        Ok(pins.cloned().collect())
    }

    /// Seed `id`'s checks and hints where they stand.
    fn pins(&self, id: u32, history: &History, dump: &Dump) -> anyhow::Result<Arc<Pins>> {
        held(&self.pins, (dump.game.clone(), id), || {
            let report = history.report(id)?;
            let romfs = dump.config.romfs()?;
            let heights = &dump.drawn.heights;
            Ok((
                pins::pins_on(&romfs, heights, &report.spots)?,
                pins::hints(&romfs, heights, &report)?,
                dogs::pins(&romfs, heights, &dump.drawn.areas, &report)?,
            ))
        })
    }

    /// The bench seed's checks where they stand, none before its first
    /// shuffle.
    fn bench_pins(&self, app: &AppHandle, dump: &Dump) -> anyhow::Result<Pins> {
        let Some(benched) = app.state::<Benches>().held() else {
            return Ok(Pins::default());
        };
        let seed = (dump.game.clone(), benched.version);
        let pins = held(&self.bench, seed, || {
            let heights = &dump.drawn.heights;
            pins::pins_on(&dump.config.romfs()?, heights, &benched.bench.spots)
        })?;
        Ok((pins.as_ref().clone(), vec![], vec![]))
    }

    /// The pause map's areas, and how each map holding several splits
    /// between them.
    pub(crate) fn areas(
        &self,
        app: &AppHandle,
    ) -> anyhow::Result<(Vec<Area>, HashMap<String, Regions>)> {
        let drawn = self.dump(app)?.drawn;
        Ok((drawn.areas.clone(), drawn.regions.clone()))
    }

    /// The dump's folder and its files, and what it gives the map.
    pub(crate) fn drawn(&self, app: &AppHandle) -> anyhow::Result<(PathBuf, Romfs, Arc<Drawn>)> {
        let dump = self.dump(app)?;
        Ok((dump.game, dump.config.romfs()?, dump.drawn))
    }

    /// Map `map`'s floors by height, when it's a dungeon's or has a plan.
    pub(crate) fn heights(&self, app: &AppHandle, map: &str) -> anyhow::Result<Option<Floors>> {
        Ok(self.dump(app)?.drawn.heights.get(map).cloned())
    }

    /// Reads the dump's map and plando pins ahead of the first look.
    pub(crate) fn warm(&self, app: &AppHandle) -> anyhow::Result<()> {
        self.plando(app).map(drop)
    }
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
        let drawn = app.state::<Maps>().dump(&app)?.drawn;
        Ok(drawn.game_rooms.get(&dungeon).cloned().unwrap_or_default())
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
    /// The floor it leaves from, and where: x, y (up), z in m.
    floor: String,
    at: [f32; 3],
    /// The floor it lands on, and where.
    lands: String,
    land: [f32; 3],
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
        let romfs = icon_romfs(&Config::load()?)?;
        let found = zootr_derive::map::room_links::links(&romfs, &MapName::of(&map))?;
        let links = found.map(|f| f.links).unwrap_or_default();
        Ok((links.into_iter())
            .map(|l| GameLink {
                from: l.from,
                to: l.to,
                via: l.via.word().to_string(),
                floor: l.floor,
                at: l.at,
                lands: l.lands,
                land: l.land,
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
    pub(crate) room: Option<u32>,
    /// Its room's name in logic's rooms, when logic has it.
    name: Option<String>,
    /// ground, water, poison water, poison bog or lava.
    surface: String,
    /// Its area seen from above, in m2.
    area: f32,
    /// Its lowest and highest floor, in m.
    pub(crate) heights: [f32; 2],
    /// The dungeon floor it draws on, none on an area's map.
    pub(crate) floor: Option<String>,
    /// Its outline: rings of x, z points in m, drawn even-odd.
    pub(crate) rings: Vec<Vec<[f32; 2]>>,
    /// Under 1 m2: most likely a navmesh sliver.
    pub(crate) small: bool,
}

/// What `build` reads from the dump for map `map`, kept as
/// `<what>/<map>.json` until the dump or the app changes ([`kept`]): a
/// big area's zones take minutes to build.
fn kept_for<T: Serialize + DeserializeOwned>(
    what: &str,
    map: &str,
    build: impl FnOnce(&Romfs, &MapName) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let plain = !map.is_empty() && map.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    anyhow::ensure!(plain, "{map} isn't a map name");
    let romfs = icon_romfs(&Config::load()?)?;
    kept(&romfs, &format!("{what}/{map}"), || {
        build(&romfs, &MapName::of(map))
    })
}

/// Map `map`'s floor zones, kept on disk until the dump or the app
/// changes.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_floor_zones(map: String) -> Res<Vec<FloorZone>> {
    blocking(move || floor_zones(&map)).await
}

/// [`map_floor_zones`], for a caller that already waits.
pub(crate) fn floor_zones(map: &str) -> anyhow::Result<Vec<FloorZone>> {
    kept_for("zones", map, floor_zones_of)
}

/// [`map_floor_zones`], built.
fn floor_zones_of(romfs: &Romfs, map: &MapName) -> anyhow::Result<Vec<FloorZone>> {
    let zones = zootr_derive::map::zones::zones(romfs, map)?;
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
fn map_objects_of(romfs: &Romfs, map: &MapName) -> anyhow::Result<Vec<MapObject>> {
    let (objects, _) = zootr_derive::map::objects::objects(romfs, map)?;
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
    /// Its actor's name, or the check's for one that comes back to Link.
    name: String,
    /// Its placement's hash, when it has one.
    hash: Option<String>,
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
    /// hookshot or longshot, or fetch: the Boomerang or either.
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
fn map_hooks_of(romfs: &Romfs, map: &MapName) -> anyhow::Result<Vec<MapHook>> {
    let (hooks, zones) = hooks::hooks(romfs, map)?;
    Ok(hooks.into_iter().map(|h| MapHook::of(h, &zones)).collect())
}

/// The checks of map `map` that come back on a hook or the Boomerang, each
/// with the floor either weapon fetches it from, then the Longshot's, kept on
/// disk until the dump or the app changes.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_pickups(map: String) -> Res<Vec<MapHook>> {
    let build = |romfs: &Romfs, map: &MapName| {
        let found = hooks::pickups(romfs, map, &every_check(romfs)?)?;
        Ok((found.into_iter()).map(|h| MapHook::of(h, &[])).collect())
    };
    blocking(move || kept_for("pickups", &map, build)).await
}

impl MapHook {
    /// `h`, whose zones are `zones`.
    fn of(h: hooks::Hook, zones: &[Zone]) -> Self {
        let said = |z: usize| {
            let zone = &zones[z];
            let surface = zone.surface.name();
            match (zone.room, &zone.name) {
                (Some(_), Some(name)) => format!("{surface} in {name}"),
                (Some(room), None) => format!("{surface} in room {room}"),
                (None, _) => surface.to_string(),
            }
        };
        let part = |p: hooks::Part| MapReachPart {
            floor: p.floor,
            rings: p.rings,
        };
        Self {
            name: h.name,
            hash: h.hash,
            label: h.label,
            at: h.at,
            floor: h.floor,
            lands: h.lands.map(said),
            reach: (h.reach.into_iter())
                .map(|r| MapReach {
                    weapon: r.weapon.to_string(),
                    range: r.range,
                    zones: r.zones.len() as u32,
                    parts: r.parts.into_iter().map(part).collect(),
                })
                .collect(),
        }
    }
}

/// Every check a plando can pin, and where each stands on the map.
#[tauri::command]
#[specta::specta]
pub(crate) async fn plando_pins(app: AppHandle) -> Res<PlandoPins> {
    blocking(move || Ok(app.state::<Maps>().plando(&app)?.as_ref().clone())).await
}

/// Where Link is in the running game, for Follow. Fails with no game.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_here(app: AppHandle) -> Res<OnMap> {
    blocking(move || polled(&app)).await
}

/// Where Link is and how the game's camera looks at him, for the 3D map to
/// turn with it. Fails with no game, and while an area loads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_camera() -> Res<Looking> {
    blocking(|| crate::dev_panel::turned_game()?.looking()).await
}

/// The states the running game is in, for the map to follow.
#[derive(Serialize, Type)]
pub(crate) struct GameStates {
    /// The way it draws each dungeon floor it draws several ways.
    floors: Following,
    /// The Water Temple is done.
    after: bool,
}

/// The states the map shows that the running game is in. Fails with no
/// game.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_states(app: AppHandle) -> Res<GameStates> {
    blocking(move || {
        let dev = crate::dev_panel::dev_game()?;
        let floors = &app.state::<Maps>().dump(&app)?.drawn.floors;
        Ok(GameStates {
            floors: dev.floors_drawn(floors)?,
            after: dev.thawed()?,
        })
    })
    .await
}

/// [`here`] for the windows that poll it: the hook takes one request at a
/// time, and each window's own question held up the dev panel's.
fn polled(app: &AppHandle) -> anyhow::Result<OnMap> {
    static LAST: Shared<OnMap> = Shared::standing(Duration::from_millis(200));
    LAST.ask(|| here(app))
}

/// Where Link is in the running game, as the map shows it.
pub(crate) fn here(app: &AppHandle) -> anyhow::Result<OnMap> {
    let dev = crate::dev_panel::dev_game()?;
    dev.on_map(app.state::<Maps>().dump(app)?.drawn.as_ref())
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
        let here = polled(&app)?;
        let maps = app.state::<Maps>();
        let dump = maps.dump(&app)?;
        let history = History::load()?;
        let Some(id) = tracked::tracked(&app, &run.into(), &history)?.and_then(|t| t.seed) else {
            return Ok(Nearby {
                map: here.map,
                at: here.at,
                checks: HashMap::new(),
            });
        };
        let held = maps.pins(id, &history, &dump)?;
        let (pins, ..) = held.as_ref();
        let ways: Vec<Way> = (doors.iter())
            .map(|d| Way {
                id: &d.id,
                kind: d.kind,
                found: d.found.as_deref(),
            })
            .collect();
        let links = nearby::known(&dump.drawn.links, &ways);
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
        let drawn = app.state::<Maps>().dump(&app)?.drawn;
        let names = drawn.areas.iter().map(|a| a.name.as_str());
        Ok(Unseen {
            unmapped: dev.maps_unfound()?.into_iter().map(String::from).collect(),
            unvisited: dev
                .unvisited(names)?
                .into_iter()
                .map(String::from)
                .collect(),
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
        let hash = crate::check_hash(&hash)?;
        let config = Config::load()?;
        let romfs = config.romfs()?;
        let every = app.state::<Maps>().plando(&app)?;
        let check = (every.spots.iter())
            .find(|s| s.hash == hash)
            .with_context(|| format!("{hash} isn't a check the map pins"))?;
        let places = app.state::<crate::dev_panel::Places>().get(&config)?;
        let game = crate::dev_panel::dev_game()?;
        let went = game.to_check(&romfs, &places, check, spot)?;
        Ok(went.to_string())
    })
    .await
}

/// Opens the map pop out, or brings it forward.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_pop_out(app: AppHandle) -> Res<()> {
    crate::pop_out::open(&app, crate::pop_out::MAP)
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

    #[test]
    fn a_map_name_that_isnt_plain_is_refused_before_anything_builds() {
        for map in ["", "../FakeMap", "Fake/Map", "Fake.Map"] {
            let built = kept_for("zones", map, |_, _| -> anyhow::Result<u8> {
                panic!("{map} built")
            });
            assert!(built.is_err(), "{map:?}");
        }
    }
}
