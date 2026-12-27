//! What the 3D map lays over its ground (map in 3D spec, 3): shapes seen
//! from above, each on the floor it means, and how high single spots are.

use std::collections::VecDeque;
use std::sync::Mutex;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{Drape, Level};
use zootr_game::world::on_new_file;
use zootr_logic::shape::{Corners, Heights, Rings};

use super::{ground, named};
use crate::map::Maps;
use crate::{Res, blocking, lock_fresh};

/// What shapes' path on the ground's starts with.
pub(super) const PATH: &str = "over/";

/// How many answers wait to be fetched before the oldest goes.
const WAITING: usize = 16;

/// The shapes laid out and not yet fetched.
#[derive(Default)]
pub(crate) struct Drapes(Mutex<Waiting>);

#[derive(Default)]
struct Waiting {
    /// The last answer's number.
    last: u32,
    /// Each answer by its number, the oldest first.
    bodies: VecDeque<(u32, Vec<u8>)>,
}

impl Drapes {
    /// Keeps `body` until it's fetched. Returns its number.
    fn keep(&self, body: Vec<u8>) -> u32 {
        let mut held = lock_fresh(&self.0);
        held.last += 1;
        let id = held.last;
        held.bodies.push_back((id, body));
        if held.bodies.len() > WAITING {
            held.bodies.pop_front();
        }
        id
    }

    /// The body number `id`, which goes with it.
    pub(super) fn take(&self, id: &str) -> anyhow::Result<Vec<u8>> {
        let id: u32 = id.parse()?;
        let waiting = &mut lock_fresh(&self.0).bodies;
        let at = (waiting.iter().position(|w| w.0 == id)).context("those shapes are gone")?;
        Ok(waiting.remove(at).context("those shapes are gone")?.1)
    }
}

/// Which floors a shape or a spot means.
#[derive(Clone, Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MapLevel {
    /// The one nearest this height, in m.
    Near(f32),
    /// Every one between these heights, in m.
    Between([f32; 2]),
    /// Every one of this dungeon floor, by its label.
    Floor(String),
    /// The one a zone takes, by the height of each corner of its shape.
    Corners(Heights),
}

/// A shape on the map, seen from above.
#[derive(Deserialize, Type)]
pub(crate) struct MapShape {
    /// A ring round each stretch of it and each hole, by corners, x and z.
    rings: Rings,
    on: MapLevel,
}

/// A spot on the map.
#[derive(Deserialize, Type)]
pub(crate) struct MapSpot {
    /// Its x and z, in m.
    at: [f32; 2],
    on: MapLevel,
}

/// Shapes laid over the ground, all but their points.
#[derive(Serialize, Type)]
pub(crate) struct MapDrapes {
    /// Where the map's scheme serves their points, once: each shape's
    /// triangles, point by point, then its borders.
    path: String,
    /// In the order asked.
    shapes: Vec<MapDrape>,
}

/// One shape's.
#[derive(Serialize, Type)]
pub(crate) struct MapDrape {
    triangles: u32,
    /// How many points each of its rings' borders has.
    borders: Vec<u32>,
}

/// What a level means on area `area`'s map, for a shape of those rings.
fn meant(
    app: &AppHandle,
    area: &str,
    child: bool,
) -> anyhow::Result<impl Fn(&MapLevel, &Rings) -> Level> {
    let maps = app.state::<Maps>();
    let drawn = maps.drawn(app)?.2;
    let floors = maps.heights(app, named(&drawn.areas, area, child)?.1)?;
    const EVERY: Level = Level::Between([f32::MIN, f32::MAX]);
    Ok(move |level: &MapLevel, rings: &Rings| match level {
        MapLevel::Near(y) => Level::Near(*y),
        MapLevel::Between(heights) => Level::Between(*heights),
        MapLevel::Floor(label) => {
            let band = floors.as_ref().and_then(|f| f.band(label));
            band.map_or(EVERY, Level::Between)
        }
        MapLevel::Corners(heights) => Corners::of(rings, heights).map_or(EVERY, Level::Corners),
    })
}

/// `shapes` laid over area `area`'s ground, each on the floors it means, as
/// a child or an adult finds them on a new file.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_drape(
    app: AppHandle,
    area: String,
    child: bool,
    shapes: Vec<MapShape>,
) -> Res<MapDrapes> {
    blocking(move || {
        let level = meant(&app, &area, child)?;
        let ground = ground(&app, &area, child)?;
        let shapes: Vec<_> = (shapes.into_iter())
            .map(|s| {
                let on = level(&s.on, &s.rings);
                (s.rings, on)
            })
            .collect();
        let made = ground.drapes(&shapes, |p| on_new_file(p, child));
        let id = app.state::<Drapes>().keep(body(&made));
        Ok(MapDrapes {
            path: format!("{}{PATH}{id}", super::PATH),
            shapes: (made.iter())
                .map(|d| MapDrape {
                    triangles: d.triangles.len() as u32,
                    borders: d.borders.iter().map(|b| b.len() as u32).collect(),
                })
                .collect(),
        })
    })
    .await
}

/// Every point of `made`, in order: 32-bit, little end first.
fn body(made: &[Drape]) -> Vec<u8> {
    (made.iter())
        .flat_map(|d| (d.triangles.iter().flatten()).chain(d.borders.iter().flatten()))
        .flat_map(|p| p.map(f32::to_le_bytes))
        .flatten()
        .collect()
}

/// How high each of `spots` is on area `area`, on the highest floor it
/// means, or the nearest ground where there's no such floor.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_heights(
    app: AppHandle,
    area: String,
    child: bool,
    spots: Vec<MapSpot>,
) -> Res<Vec<f32>> {
    blocking(move || {
        let level = meant(&app, &area, child)?;
        let ground = ground(&app, &area, child)?;
        Ok((spots.iter())
            .map(|s| ground.stand(s.at, &level(&s.on, &vec![]), |p| on_new_file(p, child)))
            .collect())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each answer is fetched once, and one nobody fetched makes room.
    #[test]
    fn shapes_wait_until_theyre_fetched() {
        let kept = Drapes::default();
        let first = kept.keep(vec![1]);
        let second = kept.keep(vec![2]);
        assert_eq!(kept.take(&second.to_string()).unwrap(), [2]);
        assert!(kept.take(&second.to_string()).is_err());
        for _ in 0..WAITING {
            kept.keep(vec![]);
        }
        assert!(kept.take(&first.to_string()).is_err());
    }

    #[test]
    fn a_shapes_points_come_before_its_borders() {
        let made = Drape {
            triangles: vec![[[1.0; 3], [2.0; 3], [3.0; 3]]],
            borders: vec![vec![[4.0; 3]]],
        };
        let body = body(&[made]);
        assert_eq!(body.len(), 4 * 3 * 4);
        assert_eq!(body[36..40], 4.0f32.to_le_bytes());
    }
}
