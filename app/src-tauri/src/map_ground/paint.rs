//! A bucket's fill or a brush's stroke on the 3D map's ground.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{Dab, Edge, Level, Outline, Paint, Zone};
use zootr_logic::shape::{Heights, Rings};
use zootr_seed::map::shown::Shown;

use super::drape::{Drapes, MapLevel, MapShape, PATH, meant};
use super::{ground, on};
use crate::map::Maps;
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
        let zones: Vec<_> = paint.zones.into_iter().map(|s| zone(s, &level)).collect();
        let drawn = app.state::<Maps>().drawn(&app)?.2;
        let map = on(&app, &area, &state)?.map;
        let areas = drawn.regions.get(map.get());
        let edge = Edge {
            step: paint.step,
            shore: paint.shore,
            zones: &zones,
            area: &|at| areas?.at(at),
        };
        let dab = paint.to.map(|(to, radius)| Dab { to, radius });
        let made = ground.paint(paint.from, &edge, dab, &state);
        Ok(served(&app, &made))
    })
    .await
}

/// Shape `s` as a zone, on the floor `level` says it means.
fn zone(s: MapShape, level: &impl Fn(&MapLevel, &Rings) -> Level) -> Zone {
    let on = level(&s.on, &s.rings);
    (s.rings, on)
}

/// Where the map's scheme serves `made`, once.
fn served(app: &AppHandle, made: &[Paint]) -> String {
    let id = app.state::<Drapes>().keep(body(made));
    format!("{}{PATH}{id}", super::PATH)
}

/// Where the map's scheme serves the ground of `shape` on area `area` in
/// `state` as [`map_paint`]'s squares, once.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_painted(
    app: AppHandle,
    area: String,
    state: Shown,
    shape: MapShape,
) -> Res<String> {
    blocking(move || {
        let (rings, level) = zone(shape, &meant(&app, &area, state.child)?);
        let made = ground(&app, &area, &state)?.painted(&rings, &level, &state);
        Ok(served(&app, &made))
    })
    .await
}

/// Paint to save.
#[derive(Deserialize, Type)]
pub(crate) struct MapPaintDone {
    /// Its squares' middles.
    squares: Vec<[f32; 3]>,
    /// The zone it was before, none for a new one.
    had: Option<MapShape>,
    /// The other zones, whose borders it meets.
    others: Vec<MapShape>,
}

/// Paint as a zone's outline.
#[derive(Serialize, Type)]
pub(crate) struct MapPaintOutline {
    rings: Rings,
    heights: Heights,
    /// Well inside it, on its floor.
    at: [f32; 3],
    /// How many of its squares it takes on another floor than the paint's.
    off: u32,
}

/// The outline of `paint` on area `area` in `state`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_paint_outline(
    app: AppHandle,
    area: String,
    state: Shown,
    paint: MapPaintDone,
) -> Res<MapPaintOutline> {
    blocking(move || {
        let level = meant(&app, &area, state.child)?;
        let had = paint.had.map(|s| zone(s, &level));
        let others: Vec<_> = paint.others.into_iter().map(|s| zone(s, &level)).collect();
        let ground = ground(&app, &area, &state)?;
        let made = ground.outline(&paint.squares, had.as_ref(), &others, &state);
        let Outline {
            rings,
            heights,
            at,
            off,
        } = made.context("too little ground is painted to outline")?;
        Ok(MapPaintOutline {
            rings,
            heights,
            at,
            off: off as u32,
        })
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
