//! The ground the 3D map draws (map in 3D spec): an area's, what of it is
//! there in the state shown, and the floors at a spot of it.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use ounce_romfs::Romfs;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{
    Clip, Fetch, Ground, Kind, Outline, Piece, Place, Search, Uncut, Way, Zone,
};
use zootr_derive::nav::mesh::steepest;
use zootr_derive::nav::water::float;
use zootr_game::checks::ItemCheck;
use zootr_game::known::MapName;
use zootr_logic::rules::Book;
use zootr_logic::shape::Rings;
use zootr_seed::map::art::Area;
use zootr_seed::map::pins::Floors;
use zootr_seed::map::shown::{self, Shown, State};

pub(crate) mod cover;
pub(crate) mod drape;
pub(crate) mod paint;
pub(crate) mod skins;

use crate::map::Maps;
use crate::{Res, blocking, held};

/// What a ground's path on the map's scheme starts with.
pub(crate) const PATH: &str = "ground/";

/// Whose ground a path means, in it: the child's, the adult's, and the
/// adult's once the Water Temple is done.
const CHILD: &str = "child";
const ADULT: &str = "adult";
const AFTER: &str = "after";

/// The dump a ground is from, and its map and area.
type Named = (PathBuf, String);

/// The ground last asked for: a big area's takes a while to read, and the
/// pointer asks it for floors all the time.
#[derive(Default)]
pub(crate) struct Grounds(Mutex<Option<(Named, Arc<Ground>)>>);

/// An area's ground, all but its triangles.
#[derive(Serialize, Type)]
pub(crate) struct MapGround {
    /// Where the map's scheme serves its triangles.
    path: String,
    /// How many points its triangles share.
    points: u32,
    /// Its pieces, in its triangles' order, neighbours alike as one.
    pieces: Vec<GroundPiece>,
    /// Its waters, in its triangles' order.
    waters: Vec<GroundWater>,
    /// From how low to how high it goes, in m.
    heights: [f32; 2],
    /// From how low to how high nearly all its floors lie, in m.
    spread: [f32; 2],
    /// How deep Link floats, at the age shown, in m.
    float: f32,
    /// The steepest ground Link walks, in degrees.
    steepest: f32,
    /// A dungeon's floors, the lowest first.
    floors: Vec<GroundFloor>,
    /// Where each of them is.
    plans: Option<GroundPlans>,
}

/// Where each of a dungeon's floors is, a byte a cell after its triangles,
/// one floor under the other.
#[derive(Serialize, Type)]
pub(crate) struct GroundPlans {
    /// The part of the map each is over: `[left, top, width, depth]`, in m.
    frame: [f32; 4],
    /// How many cells across one, and down all of them.
    size: [u32; 2],
}

/// One of a dungeon's floors.
#[derive(Serialize, Type)]
pub(crate) struct GroundFloor {
    label: String,
    /// How high it goes, in m: none for the highest.
    top: Option<f32>,
    /// Its states only change its picture: what the game moves for them is
    /// drawn as placed.
    still: bool,
}

/// Pieces of ground of one kind, which every state shows or hides
/// together.
#[derive(Debug, PartialEq, Serialize, Type)]
pub(crate) struct GroundPiece {
    /// Link bumps into it and doesn't see it.
    unseen: bool,
    /// It's trees, which the pointer goes through.
    trees: bool,
    triangles: u32,
}

/// A water's surface.
#[derive(Serialize, Type)]
pub(crate) struct GroundWater {
    /// How far under its surface it reaches, in m.
    deep: f32,
    triangles: u32,
}

/// What of a ground is there in one state.
#[derive(Serialize, Type)]
pub(crate) struct GroundShown {
    /// Whether each of its pieces is.
    pieces: Vec<bool>,
    /// How much higher than placed each of its waters stands, in m: none for
    /// one that isn't there.
    waters: Vec<Option<f32>>,
}

/// A floor at a spot of the map.
#[derive(Serialize, Type)]
pub(crate) struct MapFloor {
    /// How high it is, in m.
    y: f32,
    /// How steep it is, in degrees from level.
    slope: f32,
    /// How deep it lies in water, in m: none when it's dry.
    water: Option<f32>,
}

/// The map an area's ground is on in one state.
struct On {
    game: PathBuf,
    romfs: Romfs,
    map: MapName,
    clip: Clip,
    /// What a file kept of it is called.
    name: String,
}

/// Where `area`'s ground is in `state`.
fn on(app: &AppHandle, area: &str, state: &Shown) -> anyhow::Result<On> {
    let (game, romfs, drawn) = app.state::<Maps>().drawn(app)?;
    let (area, map) = named(&drawn.areas, area, state.child)?;
    let mut map = MapName::of(map);
    if state.after {
        map = shown::after(&map);
    }
    Ok(On {
        game,
        romfs,
        clip: Clip::of(area, &drawn.rooms).context("it has no picture")?,
        name: format!("{map}.{}", plain(&area.name)),
        map,
    })
}

/// `area`'s ground on the map `state` has it on, kept on disk until the dump
/// or the app changes.
fn ground(app: &AppHandle, area: &str, state: &Shown) -> anyhow::Result<Arc<Ground>> {
    let on = on(app, area, state)?;
    let key = (on.game, on.name.clone());
    held(&app.state::<Grounds>().0, key, || {
        let name = format!("ground/{}", on.name);
        Ground::kept(&on.romfs, &on.map, Some(&on.clip), &name)
    })
}

/// Area `area`'s floors by height, when it's a dungeon or a room plan.
fn floors(app: &AppHandle, area: &str, child: bool) -> anyhow::Result<Option<Floors>> {
    let maps = app.state::<Maps>();
    let drawn = maps.drawn(app)?.2;
    let (area, map) = named(&drawn.areas, area, child)?;
    Ok(match maps.heights(app, &area.name)? {
        Some(own) => Some(own),
        None => maps.heights(app, map)?,
    })
}

/// What a search between zones finds, each by its zones' places.
pub(crate) struct Found {
    pub ways: Vec<Way>,
    pub fetches: Vec<Fetch>,
}

/// The easiest way from each of `places` on area `area` to each other one in
/// `state`, as [`Ground::ways`] finds them by `book`, and which of the checks
/// `every` Link fetches from one ([`Ground::fetches`]).
pub(crate) fn found(
    app: &AppHandle,
    (area, state): (&str, &Shown),
    (book, every): (&Book, &[ItemCheck]),
    jumps: f32,
    places: impl FnOnce(&MapName) -> Vec<Place>,
    stop: &AtomicBool,
) -> anyhow::Result<Found> {
    let ground = ground(app, area, state)?;
    let on = on(app, area, state)?;
    let places = places(&on.map);
    let search = Search {
        book,
        places: &places,
        jumps,
        stop,
    };
    Ok(Found {
        ways: ground.ways(&on.romfs, &on.map, &search, state)?,
        fetches: ground.fetches(&on.romfs, &on.map, (book, &places), every, state)?,
    })
}

/// The ground under an outline, as its map's age finds it on a new file.
pub(crate) struct Under {
    ground: Arc<Ground>,
    state: Shown,
}

impl Under {
    /// The ground of map `map` under `rings`: none where no area draws it.
    pub(crate) fn of(app: &AppHandle, map: &str, rings: &Rings) -> anyhow::Result<Option<Self>> {
        let drawn = app.state::<Maps>().drawn(app)?.2;
        let Some((area, child)) = drawing(&drawn.areas, map, rings) else {
            return Ok(None);
        };
        let state = Shown::new_file(child);
        let ground = ground(app, &area.name, &state)?;
        Ok(Some(Self { ground, state }))
    }

    /// How high each floor at (x, z) is, the highest first.
    pub(crate) fn floors(&self, [x, z]: [f32; 2]) -> Vec<f32> {
        let floors = self.ground.floors_when(x, z, &self.state);
        floors.into_iter().map(|f| f.y).collect()
    }

    /// Two of `zones` by their places, the first over the other.
    pub(crate) fn stacked(&self, zones: &[Zone]) -> Option<[usize; 2]> {
        self.ground.stacked(zones, &self.state)
    }

    /// The outline of `zones` as one, as [`Ground::joined`] says.
    pub(crate) fn joined(&self, zones: Vec<Zone>, others: &[Zone], wide: f32) -> Option<Outline> {
        self.ground.joined(zones, others, wide, &self.state)
    }

    /// `zone`'s two halves along `line`, as [`Ground::cut`] says.
    pub(crate) fn cut(&self, zone: &Zone, line: &[[f32; 2]]) -> Result<[Outline; 2], Uncut> {
        self.ground.cut(zone, line, &self.state)
    }
}

/// The area of `areas` that draws most of `rings`' corners on `map`, a room
/// plan only where no other does, and whether it's a child's map.
fn drawing<'a>(areas: &'a [Area], map: &str, rings: &Rings) -> Option<(&'a Area, bool)> {
    let drawn = |a: &Area| {
        let Some([left, top, width, depth]) = a.frame else {
            return 0;
        };
        let inside = |[x, z]: &&[f32; 2]| {
            (left..=left + width).contains(x) && (top..=top + depth).contains(z)
        };
        rings.iter().flatten().filter(inside).count()
    };
    (areas.iter())
        .filter_map(|a| {
            Some((
                a,
                a.maps.iter().position(|m| m.as_deref() == Some(map))? == 0,
            ))
        })
        .filter(|(a, _)| drawn(a) > 0)
        .max_by_key(|(a, _)| (drawn(a), a.host.is_none()))
}

/// The area called `name` among `areas`, by its name or its path's, and its
/// map for a child or an adult.
fn named<'a>(areas: &'a [Area], name: &str, child: bool) -> anyhow::Result<(&'a Area, &'a str)> {
    let area = (areas.iter())
        .find(|a| a.name == name || plain(&a.name) == name)
        .with_context(|| format!("no area is called {name}"))?;
    let map = (area.maps[usize::from(!child)].as_deref())
        .with_context(|| format!("{} has no map at that age", area.name))?;
    Ok((area, map))
}

/// An area's name as a path and a file have it: a room plan's `#` starts a
/// URL's last part.
fn plain(area: &str) -> String {
    area.replace('#', ".")
}

/// The triangles of the ground at `path`, as [`Ground::body`] writes them:
/// an area's name and an age, as [`path`] puts them. Or those of shapes laid
/// over one ([`drape`]).
pub(crate) fn serve(app: &AppHandle, path: &str) -> anyhow::Result<Vec<u8>> {
    if let Some(id) = path.strip_prefix(drape::PATH) {
        return app.state::<drape::Drapes>().take(id);
    }
    let (area, age) = path.split_once('/').context("no age")?;
    let state = Shown {
        after: age == AFTER,
        ..Shown::new_file(age == CHILD)
    };
    Ok(ground(app, area, &state)?.body())
}

/// Where area `area`'s triangles are served, on the map `state` has it on.
fn path(area: &str, state: &Shown) -> String {
    let age = match (state.child, state.after) {
        (true, _) => CHILD,
        (_, false) => ADULT,
        (_, true) => AFTER,
    };
    format!("{PATH}{}/{age}", plain(area))
}

/// Area `area`'s ground as the 3D map draws it, for a child or an adult,
/// `after` the Water Temple or before.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_ground(
    app: AppHandle,
    area: String,
    child: bool,
    after: bool,
) -> Res<MapGround> {
    blocking(move || {
        let state = Shown {
            after,
            ..Shown::new_file(child)
        };
        let ground = ground(&app, &area, &state)?;
        let drawn = app.state::<Maps>().drawn(&app)?.2;
        let dungeon = &named(&drawn.areas, &area, child)?.0.pictures[0];
        let pictures = drawn.floors.get(dungeon);
        let still = |label: &str| {
            let mut floors = pictures.into_iter().flatten();
            floors.any(|f| f.label == label && shown::still(dungeon, f))
        };
        let ys = || ground.mesh.points.iter().map(|p| p[1]);
        Ok(MapGround {
            path: path(&area, &state),
            points: ground.mesh.points.len() as u32,
            pieces: pieces(&ground).map(|(piece, _)| piece).collect(),
            waters: (ground.waters.iter())
                .map(|w| GroundWater {
                    deep: w.deep,
                    triangles: w.triangles.len() as u32,
                })
                .collect(),
            heights: [
                ys().min_by(f32::total_cmp).unwrap_or_default(),
                ys().max_by(f32::total_cmp).unwrap_or_default(),
            ],
            spread: ground.spread(),
            float: float(child),
            steepest: steepest(),
            plans: (ground.plans.as_ref()).map(|p| GroundPlans {
                frame: p.frame,
                size: p.size.map(|n| n as u32),
            }),
            floors: (floors(&app, &area, child)?.iter().flat_map(Floors::tops))
                .map(|(label, top)| GroundFloor {
                    still: still(&label),
                    label,
                    top,
                })
                .collect(),
        })
    })
    .await
}

/// `ground`'s pieces, those next to each other that every state shows or
/// hides together as one, each with those it is.
fn pieces(ground: &Ground) -> impl Iterator<Item = (GroundPiece, &[Piece])> {
    let unseen = |p: &Piece| p.kind == Kind::Unseen;
    let alike = move |a: &Piece, b: &Piece| {
        let [first, next] = [a, b].map(|p| (p.placed, p.presence.as_ref()));
        let kind = |p: &Piece| (unseen(p), p.is_tree());
        kind(a) == kind(b) && shown::together(first, next)
    };
    ground.mesh.pieces.chunk_by(alike).map(move |some| {
        let piece = GroundPiece {
            unseen: unseen(&some[0]),
            trees: some[0].is_tree(),
            triangles: some.iter().map(|p| p.triangles.len() as u32).sum(),
        };
        (piece, some)
    })
}

/// What of area `area`'s ground is there in `state`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_shown(app: AppHandle, area: String, state: Shown) -> Res<GroundShown> {
    blocking(move || {
        let ground = ground(&app, &area, &state)?;
        Ok(GroundShown {
            pieces: pieces(&ground)
                .map(|(_, some)| state.there(some[0].placed, some[0].presence.as_ref()))
                .collect(),
            waters: ground.waters.iter().map(|w| w.shown(&state)).collect(),
        })
    })
    .await
}

/// The floors at `at` (x, z) on area `area` in `state`, the highest first.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_floors(
    app: AppHandle,
    area: String,
    state: Shown,
    at: [f32; 2],
) -> Res<Vec<MapFloor>> {
    blocking(move || {
        let ground = ground(&app, &area, &state)?;
        let floors = ground.floors_when(at[0], at[1], &state);
        Ok((floors.into_iter())
            .map(|f| MapFloor {
                y: f.y,
                slope: f.slope,
                water: f.waters.first().map(|w| w.deep),
            })
            .collect())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_plans_path_has_nothing_a_url_would_cut() {
        let mut state = Shown::new_file(true);
        assert_eq!(
            path("FakeField_Child#c", &state),
            "ground/FakeField_Child.c/child"
        );
        state.child = false;
        assert_eq!(path("FakeField", &state), "ground/FakeField/adult");
        state.after = true;
        assert_eq!(path("FakeField", &state), "ground/FakeField/after");
    }

    /// A map two areas and a room plan draw: an outline is on the ground of
    /// the one that shows most of it, the plan's only past the two's.
    #[test]
    fn an_outline_is_on_the_area_that_draws_it() {
        let area = |name: &str, left: f32, maps: [Option<&str>; 2], host: Option<&str>| Area {
            name: name.into(),
            label: name.into(),
            maps: maps.map(|m| m.map(String::from)),
            pictures: Default::default(),
            frame: Some([left, 0.0, 10.0, 10.0]),
            world: None,
            plan: false,
            dungeon: false,
            host: host.map(String::from),
            door: None,
        };
        let both = [Some("FakeChild"), Some("FakeAdult")];
        let areas = [
            area("FakeRoom", 15.0, both, Some("FakeEast")),
            area("FakeWest", 0.0, both, None),
            area("FakeEast", 8.0, both, None),
        ];
        let on = |map: &str, left: f32| {
            let ring = vec![[left, 1.0], [left + 3.0, 1.0], [left, 4.0]];
            drawing(&areas, map, &vec![ring]).map(|(a, child)| (a.name.as_str(), child))
        };
        assert_eq!(on("FakeChild", 6.0), Some(("FakeWest", true)));
        assert_eq!(on("FakeAdult", 9.0), Some(("FakeEast", false)));
        assert_eq!(on("FakeChild", 15.0), Some(("FakeEast", true)));
        assert_eq!(on("FakeChild", 21.0), Some(("FakeRoom", true)));
        assert_eq!(on("FakeChild", 90.0), None);
        assert_eq!(on("FakeOther", 6.0), None);
    }
}
