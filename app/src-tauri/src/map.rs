//! The Map tab and its pop out: the pause map's pictures, the installed
//! seed's checks pinned on them, and where Link is for Follow.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ounce_formats::Romfs;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::generate::plando::{self, PlandoPins};
use zootr::history::History;
use zootr::map::art::{self, Area, Floor};
use zootr::map::links::Link;
use zootr::map::pins::{self, Floors, FrontDoor, Pin, StonePin};
use zootr::map::regions::Regions;
use zootr_live::map::{sketch, with_plans};

use crate::baked::{Bake, Baked, kept};
use crate::{Res, blocking, icon_dump, romfs};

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

/// What the map draws for the installed seed.
#[derive(Serialize, Type)]
pub(crate) struct MapState {
    /// The installed seed's history entry, if one is installed.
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
}

#[derive(Default)]
pub(crate) struct Maps {
    dump: Mutex<Option<(PathBuf, Arc<Dump>)>>,
    pins: Mutex<Option<(u32, Arc<Pins>)>>,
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

    fn state(&self, app: &AppHandle) -> anyhow::Result<MapState> {
        let dump = self.dump(app)?;
        let history = History::load()?;
        let id = history.installed().id;
        let (mut pins, stones) = match id {
            Some(id) => self.pins(id, &history, &dump.heights)?.as_ref().clone(),
            None => (vec![], vec![]),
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

    fn plando(&self, app: &AppHandle) -> anyhow::Result<Arc<PlandoPins>> {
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
        let floors = (areas.iter())
            .filter(|a| a.pictures[0] == a.pictures[1])
            .map(|a| {
                (
                    a.pictures[0].clone(),
                    art::floors(&a.pictures[0], names.iter().map(String::as_str)),
                )
            })
            .filter(|(_, f)| !f.is_empty())
            .collect();
        let heights = with_plans::floors(&romfs, game)?;
        let regions = Regions::all(&romfs)?;
        let links = zootr::map::links::links(&romfs, &heights, &regions)?;
        Ok(Dump {
            areas,
            floors,
            doors: pins::doors(&links),
            links,
            heights,
            regions,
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

/// The map's pictures, pins and doors for the installed seed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_state(app: AppHandle) -> Res<MapState> {
    blocking(move || app.state::<Maps>().state(&app)).await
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
    map: String,
    /// x, y (up), z in m: the lake and the ranch share Hyrule Field's
    /// map, so the spot picks between their pictures.
    at: [f32; 3],
    /// In a dungeon, the floor its map shows him on.
    floor: Option<String>,
    /// Which way he faces, in radians: toward `(sin, 0, cos)` of it.
    yaw: f32,
    /// Whether he's a child: a dungeon's map is both ages'.
    child: bool,
    /// The area he stands in, where his map holds several (the field
    /// holds the ranch and the lake).
    area: Option<String>,
}

/// Where Link is in the running game, for Follow. Fails with no game.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_here(app: AppHandle) -> Res<Here> {
    blocking(move || {
        let dev = crate::dev_panel::dev_game()?;
        let here = dev.here()?;
        let at = dev.link()?;
        let yaw = dev.yaw()?;
        let child = dev.child()?;
        let dump = app.state::<Maps>().dump(&app)?;
        let (map, floor) = zootr::map::pins::followed(&dump.heights, &here.map, here.room, at[1]);
        let area = (dump.regions.get(&map))
            .and_then(|r| r.at(at))
            .map(str::to_owned);
        Ok(Here {
            map,
            at,
            floor,
            yaw,
            child,
            area,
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

/// Opens the map pop out, or brings it forward.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_pop_out(app: AppHandle) -> Res<()> {
    crate::pop_out(&app, WINDOW)
}
