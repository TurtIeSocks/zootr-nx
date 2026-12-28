//! A bucket's fill, a brush's stroke or a whole map's drafts on the 3D map's
//! ground.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{
    Dab, Drafts, Edge, Grower, Holes, Level, Outline, Paint, Patch, Wet, Zone,
};
use zootr_derive::nav::water::float;
use zootr_logic::shape::{Corners, Heights, Rings};
use zootr_seed::map::shown::Shown;

use super::drape::{Drapes, MapLevel, MapShape, PATH, meant};
use super::{ground, on};
use crate::map::Maps;
use crate::map_dev::outline::standing;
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
            wet: match paint.shore {
                true => Wet::Shore,
                false => Wet::Crossed,
            },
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

/// How a map is cut into drafts.
#[derive(Deserialize, Type)]
pub(crate) struct MapCut {
    /// The highest ledge a draft crosses, in m.
    step: f32,
    /// One stops where Link starts to swim.
    swum: bool,
    /// Holes in them smaller than this, in m², are filled.
    fill: f32,
    /// How much of his longest jump Link is counted on to make, in %.
    jumps: f32,
    /// The zones they stay out of.
    zones: Vec<MapShape>,
}

/// A map's draft zones.
#[derive(Serialize, Type)]
pub(crate) struct MapDrafts {
    /// Where the map's scheme serves their squares as [`map_paint`]'s, once,
    /// a draft after the other.
    at: String,
    /// Each one, the largest first.
    each: Vec<MapDraft>,
}

/// A draft zone.
#[derive(Serialize, Type)]
pub(crate) struct MapDraft {
    /// How many squares it has.
    size: u32,
    /// How many things are placed on it.
    holds: u32,
}

/// The smallest draft worth showing, in m².
const LEAST: f32 = 2.0;

/// The drafting under way, by the id it was given, and whether it's to stop.
#[derive(Default)]
pub(crate) struct Drafting(Mutex<Option<(u32, Arc<AtomicBool>)>>);

impl Drafting {
    /// Starts drafting `id`, and stops the one before.
    pub(crate) fn start(&self, id: u32) -> Arc<AtomicBool> {
        let stop = Arc::<AtomicBool>::default();
        let had = self.0.lock().unwrap().replace((id, stop.clone()));
        if let Some((_, stop)) = had {
            stop.store(true, Ordering::Relaxed);
        }
        stop
    }

    fn stop(&self, id: u32) {
        if let Some((_, stop)) = self.0.lock().unwrap().as_ref().filter(|d| d.0 == id) {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

/// Stops drafting `id`, zones or links.
#[tauri::command]
#[specta::specta]
pub(crate) fn map_drafts_stop(drafting: tauri::State<Drafting>, id: u32) {
    drafting.stop(id);
}

/// Draft zones of all the ground Link gets to on area `area` in `state`, by
/// the id [`map_drafts_stop`] stops it by.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_drafts(
    app: AppHandle,
    area: String,
    state: Shown,
    cut: MapCut,
    id: u32,
) -> Res<MapDrafts> {
    let stop = app.state::<Drafting>().start(id);
    blocking(move || {
        let level = meant(&app, &area, state.child)?;
        let ground = ground(&app, &area, &state)?;
        let zones: Vec<_> = cut.zones.into_iter().map(|s| zone(s, &level)).collect();
        let on = on(&app, &area, &state)?;
        let drawn = app.state::<Maps>().drawn(&app)?.2;
        let areas = drawn.regions.get(on.map.get());
        let [left, top, width, depth] = on.clip.frame;
        let drafts = Drafts {
            edge: Edge {
                step: cut.step,
                wet: match cut.swum {
                    true => Wet::Swum(float(state.child)),
                    false => Wet::Crossed,
                },
                zones: &zones,
                area: &|at| areas?.at(at),
            },
            within: [[left, top], [left + width, top + depth]],
            holes: Holes {
                under: cut.fill,
                things: &standing(&app, on.map.get())?,
                float: float(state.child),
            },
            jumps: cut.jumps / 100.0,
            stop: &stop,
        };
        let mut made = ground.drafts(&on.romfs, &on.map, &drafts, &state)?;
        // A map of several areas is cut in this one alone.
        let here = |p: &Patch| {
            let Some(areas) = areas.filter(|a| a.sizes().any(|(name, _)| name == area)) else {
                return true;
            };
            areas.at(p.squares[0].at) == Some(&area)
        };
        made.retain(|p| p.size() >= LEAST && here(p));
        let each = (made.iter())
            .map(|p| MapDraft {
                size: p.squares.len() as u32,
                holds: p.holds as u32,
            })
            .collect();
        let all: Vec<Paint> = made.into_iter().flat_map(|p| p.squares).collect();
        Ok(MapDrafts {
            at: served(&app, &all),
            each,
        })
    })
    .await
}

/// The outline of each of `drafts` on area `area` in `state`, by its squares'
/// middles, meeting the ones before it and `others`. None for one too small.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_draft_outlines(
    app: AppHandle,
    area: String,
    state: Shown,
    drafts: Vec<Vec<[f32; 3]>>,
    others: Vec<MapShape>,
) -> Res<Vec<Option<MapPaintOutline>>> {
    blocking(move || {
        let level = meant(&app, &area, state.child)?;
        let mut others: Vec<_> = others.into_iter().map(|s| zone(s, &level)).collect();
        let ground = ground(&app, &area, &state)?;
        Ok(drafts
            .iter()
            .map(|squares| {
                let made = ground.outline(squares, None, &others, &state)?;
                if let Some(corners) = Corners::of(&made.rings, &made.heights) {
                    others.push((made.rings.clone(), Level::Corners(corners)));
                }
                Some(made.into())
            })
            .collect())
    })
    .await
}

/// A zone whose gaps are closed.
#[derive(Deserialize, Type)]
pub(crate) struct MapGrower {
    shape: MapShape,
    /// It may grow, and isn't only met.
    grows: bool,
}

/// What closes the gaps between a map's zones.
#[derive(Serialize, Type)]
pub(crate) struct MapGaps {
    /// Where the map's scheme serves the ground the zones take, as
    /// [`map_paint`]'s squares, once, a zone after the other.
    at: String,
    /// How many squares each zone takes.
    each: Vec<u32>,
    /// Each one's outline with them, none for one that takes none.
    outlines: Vec<Option<MapPaintOutline>>,
}

/// Closes the gaps up to `wide` m across between `zones` on area `area` in
/// `state`, and the holes in each smaller than `fill` m². Nothing is saved.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_gaps(
    app: AppHandle,
    area: String,
    state: Shown,
    zones: Vec<MapGrower>,
    wide: f32,
    fill: f32,
) -> Res<MapGaps> {
    blocking(move || {
        let level = meant(&app, &area, state.child)?;
        let zones: Vec<Grower> = (zones.into_iter())
            .map(|z| Grower {
                zone: zone(z.shape, &level),
                grows: z.grows,
            })
            .collect();
        let ground = ground(&app, &area, &state)?;
        let holes = Holes {
            under: fill,
            things: &standing(&app, on(&app, &area, &state)?.map.get())?,
            float: float(state.child),
        };
        let gaps = ground.gaps(&zones, wide, &holes, &state);
        let outlines = ground.closed(&zones, &gaps, &state);
        let squares: Vec<Paint> = gaps.iter().flat_map(|g| &g.squares).copied().collect();
        Ok(MapGaps {
            each: gaps.iter().map(|g| g.squares.len() as u32).collect(),
            at: served(&app, &squares),
            outlines: outlines.into_iter().map(|o| o.map(Into::into)).collect(),
        })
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

impl From<Outline> for MapPaintOutline {
    fn from(made: Outline) -> Self {
        Self {
            rings: made.rings,
            heights: made.heights,
            at: made.at,
            off: made.off as u32,
        }
    }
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
        Ok(made
            .context("too little ground is painted to outline")?
            .into())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A stop ends the drafting it names alone, and one started ends the one
    /// before.
    #[test]
    fn a_stop_ends_the_drafting_it_names() {
        let drafting = Drafting::default();
        let stopped = |stop: &AtomicBool| stop.load(Ordering::Relaxed);
        let first = drafting.start(1);
        drafting.stop(0);
        assert!(!stopped(&first));
        let second = drafting.start(2);
        assert!(stopped(&first) && !stopped(&second));
        drafting.stop(1);
        assert!(!stopped(&second));
        drafting.stop(2);
        assert!(stopped(&second));
    }
}
