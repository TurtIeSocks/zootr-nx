//! The ground the 3D map draws (map in 3D spec): an area's, with what's on
//! it on a new file, and the floors at a spot of it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{Clip, Ground, Kind};
use zootr_derive::nav::mesh::steepest;
use zootr_derive::nav::water::float;
use zootr_game::known::MapName;
use zootr_game::world::on_new_file;
use zootr_seed::map::art::Area;

pub(crate) mod drape;

use crate::map::Maps;
use crate::{Res, blocking, held};

/// What a ground's path on the map's scheme starts with.
pub(crate) const PATH: &str = "ground/";

/// The age in a child's ground's path.
const CHILD: &str = "child";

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
}

/// Pieces of ground of one kind.
#[derive(Debug, PartialEq, Serialize, Type)]
pub(crate) struct GroundPiece {
    /// Link bumps into it and doesn't see it.
    unseen: bool,
    /// It's there on a new file, at the age shown.
    shown: bool,
    triangles: u32,
}

/// A water's surface.
#[derive(Serialize, Type)]
pub(crate) struct GroundWater {
    /// How far under its surface it reaches, in m.
    deep: f32,
    /// It's there on a new file, at the age shown.
    shown: bool,
    triangles: u32,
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

/// `area`'s ground on its child map or its adult map, kept on disk until
/// the dump or the app changes.
fn ground(app: &AppHandle, area: &str, child: bool) -> anyhow::Result<Arc<Ground>> {
    let (game, romfs, drawn) = app.state::<Maps>().drawn(app)?;
    let (area, map) = named(&drawn.areas, area, child)?;
    let key = format!("{map}.{}", plain(&area.name));
    held(&app.state::<Grounds>().0, (game, key.clone()), || {
        let clip = Clip::of(area, &drawn.rooms).context("it has no picture")?;
        let name = format!("ground/{key}");
        Ground::kept(&romfs, &MapName::of(map), Some(&clip), &name)
    })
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
    Ok(ground(app, area, age == CHILD)?.body())
}

/// Where area `area`'s triangles are served for a child or an adult.
fn path(area: &str, child: bool) -> String {
    let age = if child { CHILD } else { "adult" };
    format!("{PATH}{}/{age}", plain(area))
}

/// Area `area`'s ground as the 3D map draws it, for a child or an adult.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_ground(app: AppHandle, area: String, child: bool) -> Res<MapGround> {
    blocking(move || {
        let ground = ground(&app, &area, child)?;
        let ys = || ground.mesh.points.iter().map(|p| p[1]);
        Ok(MapGround {
            path: path(&area, child),
            points: ground.mesh.points.len() as u32,
            pieces: pieces(&ground, child),
            waters: (ground.waters.iter())
                .map(|w| GroundWater {
                    deep: w.deep,
                    shown: on_new_file(w.presence.as_ref(), child),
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
        })
    })
    .await
}

/// `ground`'s pieces, those next to each other that draw alike as one.
fn pieces(ground: &Ground, child: bool) -> Vec<GroundPiece> {
    let mut out: Vec<GroundPiece> = vec![];
    for p in &ground.mesh.pieces {
        let unseen = p.kind == Kind::Unseen;
        let shown = on_new_file(p.presence.as_ref(), child);
        let triangles = p.triangles.len() as u32;
        match out.last_mut() {
            Some(last) if (last.unseen, last.shown) == (unseen, shown) => {
                last.triangles += triangles;
            }
            _ => out.push(GroundPiece {
                unseen,
                shown,
                triangles,
            }),
        }
    }
    out
}

/// The floors at `at` (x, z) on area `area`, the highest first, as a child
/// or an adult finds them on a new file.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_floors(
    app: AppHandle,
    area: String,
    child: bool,
    at: [f32; 2],
) -> Res<Vec<MapFloor>> {
    blocking(move || {
        let ground = ground(&app, &area, child)?;
        let floors = ground.floors_when(at[0], at[1], |p| on_new_file(p, child));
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
        assert_eq!(
            path("FakeField_Child#c", true),
            "ground/FakeField_Child.c/child"
        );
        assert_eq!(path("FakeField", false), "ground/FakeField/adult");
    }
}
