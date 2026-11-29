//! Floor plans for the maps holding checks that the game draws no pause
//! map for: each storey of the map's navmesh drawn as a picture, so the
//! tracker shows it as it shows a dungeon's floors.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use ounce_formats::{Romfs, Texture};

use super::art::{Area, label};
use super::pins::Floors;
use super::plan::{Plan, plan};

/// The maps with checks and a navmesh but no map art. A dump test holds
/// that every map with a check is drawn by a picture or listed here.
pub const MAPS: [&str; 5] = [
    "GerudoTrainingGround",
    "InsideGanonCastle",
    "GanondorfStage",
    "GerudoThiefStage",
    "WolfosStage",
];

/// What marks a floor plan picture, beside the game's `_Main` and `_Back`.
pub(super) const KIND: &str = "_Plan";

/// A plan picture's long side, in px: the game's own map pictures' width.
const LONG: usize = 2000;
/// Space round the plan, as a share of its long side.
const MARGIN: f32 = 0.04;
/// A storey's own ground, and the other storeys under it.
const FLOOR: [u8; 4] = [214, 196, 150, 255];
const BELOW: [u8; 4] = [128, 128, 128, 56];

/// How far below every placement a navmesh room with none lies to be
/// ground under the map (the desert under the training ground), in m.
const UNDER: f32 = 5.0;

/// One map's plan, framed to the picture it draws.
struct Sketch {
    plan: Plan,
    /// The faces it draws: all but the ground under the map.
    faces: Vec<usize>,
    frame: [f32; 4],
    size: (usize, usize),
}

impl Sketch {
    fn of(romfs: &Romfs, game: &Path, map: &str) -> Result<Self> {
        let plan = plan(romfs, game, map)?;
        let faces = drawn(&plan);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        let corners = faces.iter().flat_map(|&f| &plan.faces[f].ring);
        for v in corners.map(|&i| plan.vertices[i]) {
            for (i, c) in [v[0], v[2]].into_iter().enumerate() {
                lo[i] = lo[i].min(c);
                hi[i] = hi[i].max(c);
            }
        }
        let extent = [hi[0] - lo[0], hi[1] - lo[1]];
        let pad = extent[0].max(extent[1]) * MARGIN;
        let (w, d) = (extent[0] + 2.0 * pad, extent[1] + 2.0 * pad);
        // The picture keeps the frame's own shape, so nothing stretches.
        let size = match w >= d {
            true => (LONG, ((LONG as f32) * d / w).round() as usize),
            false => (((LONG as f32) * w / d).round() as usize, LONG),
        };
        let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let frame = [centre[0] - w / 2.0, centre[1] - d / 2.0, w, d];
        Ok(Sketch {
            plan,
            faces,
            frame,
            size,
        })
    }

    fn picture(&self, name: String, storey: usize) -> Texture {
        let (width, height) = self.size;
        let mut rgba = vec![0; width * height * 4];
        let [left, top, w, d] = self.frame;
        let px = |v: [f32; 3]| {
            [
                (v[0] - left) / w * width as f32,
                (v[2] - top) / d * height as f32,
            ]
        };
        for pass in [false, true] {
            let faces = self.faces.iter().map(|&f| &self.plan.faces[f]);
            for face in faces.filter(|f| (f.floor == storey) == pass) {
                let ring: Vec<[f32; 2]> = (face.ring.iter())
                    .map(|&i| px(self.plan.vertices[i]))
                    .collect();
                fill(
                    &mut rgba,
                    width,
                    height,
                    &ring,
                    if pass { FLOOR } else { BELOW },
                );
            }
        }
        Texture {
            name,
            width,
            height,
            rgba,
        }
    }

    /// How many storeys it draws: a map with no dungeon rooms (a boss's
    /// stage) is one.
    fn storeys(&self) -> usize {
        self.plan.floors.len().max(1)
    }

    /// Storey `i`'s floor label: the lowest is 1F.
    fn label(storey: usize) -> String {
        label(storey as i32 + 1)
    }
}

/// The faces of `plan` that are the map: all but the navmesh rooms with
/// no placement lying wholly [`UNDER`] below every placement.
fn drawn(plan: &Plan) -> Vec<usize> {
    let lowest = (plan.placed.iter())
        .map(|p| p.at[1])
        .fold(f32::MAX, f32::min);
    let mut tops: HashMap<usize, f32> = HashMap::new();
    for f in &plan.faces {
        let top = (f.ring.iter())
            .map(|&i| plan.vertices[i][1])
            .fold(f32::MIN, f32::max);
        let had = tops.entry(f.room).or_insert(f32::MIN);
        *had = had.max(top);
    }
    let used: std::collections::HashSet<usize> =
        plan.placed.iter().filter_map(|p| p.room).collect();
    let under = |room: usize| !used.contains(&room) && tops[&room] < lowest - UNDER;
    (0..plan.faces.len())
        .filter(|&f| !under(plan.faces[f].room))
        .collect()
}

/// Paints the polygon `ring` (in px) over `rgba`, even-odd by row.
fn fill(rgba: &mut [u8], width: usize, height: usize, ring: &[[f32; 2]], colour: [u8; 4]) {
    let top = ring.iter().map(|p| p[1]).fold(f32::MAX, f32::min).max(0.0) as usize;
    let bottom = (ring.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as usize).min(height);
    for y in top..bottom {
        let row = y as f32 + 0.5;
        let mut xs: Vec<f32> = (0..ring.len())
            .filter_map(|i| {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                ((a[1] <= row) != (b[1] <= row))
                    .then(|| a[0] + (row - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            })
            .collect();
        xs.sort_by(f32::total_cmp);
        for [a, b] in xs.as_chunks::<2>().0 {
            let from = a.round().max(0.0) as usize;
            let to = (b.round().max(0.0) as usize).min(width);
            for x in from..to {
                let at = (y * width + x) * 4;
                rgba[at..at + 4].copy_from_slice(&colour);
            }
        }
    }
}

fn sketches(romfs: &Romfs, game: &Path) -> Result<Vec<Sketch>> {
    MAPS.iter()
        .map(|map| Sketch::of(romfs, game, map))
        .collect()
}

/// An area per plan, drawn as a dungeon is: one picture per floor.
pub fn areas(romfs: &Romfs, game: &Path) -> Result<Vec<Area>> {
    let names = crate::names::Names::load(romfs, std::iter::empty())?;
    Ok(sketches(romfs, game)?
        .into_iter()
        .map(|s| Area {
            name: s.plan.map.clone(),
            label: names.area(&s.plan.map),
            maps: [Some(s.plan.map.clone()), Some(s.plan.map.clone())],
            pictures: [s.plan.map.clone(), s.plan.map.clone()],
            frame: Some(s.frame),
            world: None,
            plan: true,
        })
        .collect())
}

/// Each plan's floors: by height for Link, halfway between storeys, and
/// by placement for the checks the plan puts on a storey.
pub fn floors(romfs: &Romfs, game: &Path) -> Result<HashMap<String, Floors>> {
    Ok(sketches(romfs, game)?
        .into_iter()
        .map(|s| {
            let heights: Vec<f32> = s.plan.floors.iter().map(|f| f.height).collect();
            let grounds = (0..s.storeys())
                .map(|i| {
                    let ground = match i {
                        0 => f32::MIN,
                        _ => (heights[i - 1] + heights[i]) / 2.0,
                    };
                    (i as i32 + 1, ground)
                })
                .collect();
            let placed = (s.plan.placed.iter())
                .filter_map(|p| Some((p.hash.as_ref()?.parse().ok()?, p.floor as i32 + 1)))
                .collect();
            (s.plan.map.clone(), Floors::planned(grounds, placed))
        })
        .collect())
}

/// Writes each plan's floor pictures into `dir`, named as a dungeon's
/// floor pictures are (`InsideGanonCastle_1F_Plan`).
pub(super) fn bake(romfs: &Romfs, game: &Path, dir: &Path) -> Result<()> {
    for s in sketches(romfs, game)? {
        for storey in 0..s.storeys() {
            let name = format!("{}_{}{KIND}", s.plan.map, Sketch::label(storey));
            let png = crate::sprites::png(&s.picture(name.clone(), storey))?;
            std::fs::write(dir.join(format!("{name}.png")), png)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_paints_the_pixels_inside_it() {
        let mut rgba = vec![0; 4 * 4 * 4];
        fill(
            &mut rgba,
            4,
            4,
            &[[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]],
            FLOOR,
        );
        let painted: Vec<usize> = (0..16).filter(|i| rgba[i * 4 + 3] > 0).collect();
        assert_eq!(painted, [5, 6, 9, 10]);
    }

    #[test]
    fn every_map_with_a_check_is_drawn_by_a_picture_or_a_plan() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        /// Maps with checks and nothing to draw: the boss rush's rest
        /// room has no navmesh.
        const UNDRAWN: [&str; 1] = ["BossRushIntervalRoom"];
        let mut areas = super::super::art::areas(&romfs, game).unwrap();
        areas.extend(super::areas(&romfs, game).unwrap());
        let spots = super::super::pins::every_check(&romfs).unwrap();
        let mut undrawn: Vec<String> = (super::super::pins::pins(&romfs, game, &spots).unwrap())
            .into_iter()
            .map(|p| p.map)
            .filter(|m| !areas.iter().any(|a| a.maps.contains(&Some(m.clone()))))
            .filter(|m| !UNDRAWN.contains(&m.as_str()))
            .collect();
        undrawn.dedup();
        assert!(undrawn.is_empty(), "no picture or plan: {undrawn:?}");
    }

    #[test]
    fn each_plan_frames_its_picture_without_stretching() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        for s in sketches(&romfs, game).unwrap() {
            let [_, _, w, d] = s.frame;
            let (pw, ph) = s.size;
            assert!(
                (w / d - pw as f32 / ph as f32).abs() < 0.01,
                "{}",
                s.plan.map
            );
            assert_eq!(pw.max(ph), LONG);
        }
    }
}
