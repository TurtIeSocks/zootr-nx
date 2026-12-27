//! A bucket's fill or a brush's stroke on the 3D map's ground.

use serde::Deserialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{Dab, Edge, Paint};
use zootr_seed::map::shown::Shown;

use super::drape::{Drapes, MapShape, PATH, meant};
use super::ground;
use crate::{Res, blocking};

/// One go of paint.
#[derive(Deserialize, Type)]
pub(crate) struct MapPaint {
    /// Where it starts, in m.
    from: [f32; 3],
    /// How far a brush was drawn (x, z), and how wide it is, in m: none for
    /// the bucket.
    to: Option<([f32; 2], f32)>,
    /// The highest ledge it crosses, in m.
    step: f32,
    /// It stops at a water's edge.
    shore: bool,
    /// The zones it stays out of.
    zones: Vec<MapShape>,
}

/// Where the map's scheme serves the squares `paint` covers on area `area` in
/// `state`, once: x, y and z of each one's middle, then its corners' heights.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_paint(
    app: AppHandle,
    area: String,
    state: Shown,
    paint: MapPaint,
) -> Res<String> {
    blocking(move || {
        let level = meant(&app, &area, state.child)?;
        let ground = ground(&app, &area, &state)?;
        let zones: Vec<_> = (paint.zones.into_iter())
            .map(|s| {
                let on = level(&s.on, &s.rings);
                (s.rings, on)
            })
            .collect();
        let edge = Edge {
            step: paint.step,
            shore: paint.shore,
            zones: &zones,
        };
        let dab = paint.to.map(|(to, radius)| Dab { to, radius });
        let made = ground.paint(paint.from, &edge, dab, &state);
        let id = app.state::<Drapes>().keep(body(&made));
        Ok(format!("{}{PATH}{id}", super::PATH))
    })
    .await
}

/// Every number of `made`, in order: 32-bit, little end first.
fn body(made: &[Paint]) -> Vec<u8> {
    (made.iter())
        .flat_map(|p| p.at.into_iter().chain(p.corners))
        .flat_map(f32::to_le_bytes)
        .collect()
}
