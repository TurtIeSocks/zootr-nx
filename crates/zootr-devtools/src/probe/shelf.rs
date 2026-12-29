//! Where each shop slot's shelf is, read from the shops' maps: the plank its
//! goods stand on and the front a count sign hangs off.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};
use zootr_edits::shops::{Slot, facing};
use zootr_game::known::MapName;
use zootr_game::placed::Placement;
use zootr_logic::shape::place;

use super::heights::{MODEL, MODELS};

/// How far below a shop slot a collision floor may sit and still be its
/// plank, not the room's floor or a lower shelf's.
const PLANK_BELOW: f32 = -0.3;
/// How far above a shop slot its plank may sit: the placements sit on
/// theirs to under a centimetre above.
const PLANK_ABOVE: f32 = 0.1;
/// How far above a shop slot `probe shelves` lists floors: a shelf's
/// reach, so the one above shows.
const SHELF_REACH: f32 = 0.6;

/// Where a count sign's tag hangs, in its own space: from left to right,
/// and from its shelf's top down.
const TAG_X: [f32; 8] = [-0.14, -0.10, -0.06, -0.02, 0.02, 0.06, 0.10, 0.14];
const TAG_Y: [f32; 6] = [-0.012, -0.034, -0.056, -0.078, -0.100, -0.122];
/// How far in front of or behind a slot its shelf's front may be.
const FRONT_REACH: std::ops::Range<f32> = -0.3..0.45;
/// How far from a slot a triangle can matter to it.
const NEAR: f32 = 0.8;
/// Actors on or behind a shelf that are no part of it.
const NO_SHELF: [&str; 2] = ["Shop_", "Npc_"];

/// What `read` makes of each shop slot, by its hash, given the slot, its
/// map and all that map places. A slot no map places has none.
fn at_slots<M, T>(
    romfs: &Romfs,
    slots: &[Slot],
    load: impl Fn(&MapName, &[Placement], &[&Slot]) -> Result<M>,
    read: impl Fn(&M, &Slot) -> T,
) -> Result<HashMap<u64, T>> {
    let maps = zootr_game::placed::placed_by_map(romfs, |_| true)?;
    let mut at = HashMap::new();
    for (map, placed) in &maps {
        let here: Vec<&Slot> = (slots.iter())
            .filter(|s| placed.iter().any(|p| p.hash == Some(s.hash())))
            .collect();
        if here.is_empty() {
            continue;
        }
        let loaded = load(map, placed, &here)?;
        at.extend(here.iter().map(|s| (s.hash(), read(&loaded, s))));
    }
    Ok(at)
}

/// The collision floors near each shop slot, by its hash, as heights off
/// the slot, low to high: its plank and whatever else stands within a
/// shelf's reach.
pub(super) fn floors(romfs: &Romfs, slots: &[Slot]) -> Result<HashMap<u64, Vec<f32>>> {
    let walls = |map: &MapName, placed: &[Placement], _: &[&Slot]| {
        zootr_derive::nav::mesh::walls(romfs, map, placed)
    };
    at_slots(romfs, slots, walls, |walls, slot| {
        let [x, y, z] = slot.pos;
        let mut near: Vec<f32> = (walls.solid.iter().chain(&walls.air))
            .flat_map(|wall| wall.floors_at(x, z))
            .map(|f| f - y)
            .filter(|f| (PLANK_BELOW..SHELF_REACH).contains(f))
            .collect();
        near.sort_by(f32::total_cmp);
        near
    })
}

/// Each slot's plank, by its hash: the highest floor under it, or what's
/// drawn there where no collision stands, as in the Zora Shop. The two
/// are within 3 cm of each other everywhere else.
pub(super) fn planks(romfs: &Romfs, slots: &[Slot]) -> Result<BTreeMap<u64, f32>> {
    let drawn = at_slots(romfs, slots, shelves(romfs), |shelf, slot| {
        let [x, y, z] = slot.pos;
        let up = |c: [f32; 3]| [c[0] - x, c[2] - z, c[1] - y];
        let shelf: Vec<Triangle> = shelf.iter().map(|t| t.map(up)).collect();
        foremost(&shelf, [0.0, 0.0], PLANK_BELOW..PLANK_ABOVE)
    })?;
    let plank = |(slot, near): (u64, Vec<f32>)| {
        let floor = near.into_iter().rev().find(|&f| f <= PLANK_ABOVE);
        Some((slot, floor.or(drawn[&slot])?))
    };
    Ok((floors(romfs, slots)?.into_iter())
        .filter_map(plank)
        .collect())
}

type Triangle = [[f32; 3]; 3];

/// Each slot's shelf's drawn front, by its hash: how far in front of the
/// slot it comes where a count sign's tag hangs. The collision's edge is up
/// to 10 cm behind it.
pub(super) fn fronts(romfs: &Romfs, slots: &[Slot]) -> Result<BTreeMap<u64, f32>> {
    let planks = planks(romfs, slots)?;
    let fronts = at_slots(romfs, slots, shelves(romfs), |shelf, slot| {
        let rise = planks.get(&slot.hash()).copied().unwrap_or_default();
        let (sin, cos) = facing(slot, slots).sin_cos();
        let local = |c: [f32; 3]| {
            let [x, y, z] = std::array::from_fn(|i| c[i] - slot.pos[i]);
            [x * cos - z * sin, y - rise, x * sin + z * cos]
        };
        let shelf: Vec<Triangle> = shelf.iter().map(|t| t.map(local)).collect();
        (TAG_Y.iter())
            .flat_map(|&y| TAG_X.map(|x| (x, y)))
            .filter_map(|(x, y)| foremost(&shelf, [x, y], FRONT_REACH))
            .max_by(f32::total_cmp)
    })?;
    Ok((fronts.into_iter())
        .filter_map(|(slot, front)| Some((slot, front?)))
        .collect())
}

/// Reads the triangles a map draws near any of the slots it places.
fn shelves(romfs: &Romfs) -> impl Fn(&MapName, &[Placement], &[&Slot]) -> Result<Vec<Triangle>> {
    move |_, placed, here| {
        let mut models: HashMap<&str, Vec<Triangle>> = HashMap::new();
        let mut out = Vec::new();
        for p in placed {
            if NO_SHELF.iter().any(|n| p.name.starts_with(n)) {
                continue;
            }
            let model = (models.entry(&p.name)).or_insert_with(|| drawn(romfs, &p.name));
            out.extend(
                (model.iter())
                    .map(|t| t.map(|c| place(c, &p.pose)))
                    .filter(|t| here.iter().any(|s| near(t, s.pos))),
            );
        }
        Ok(out)
    }
}

/// Whether the box round `t` comes within [`NEAR`] of `pos`.
fn near(t: &Triangle, pos: [f32; 3]) -> bool {
    (0..3).all(|i| {
        let side = t.map(|c| c[i] - pos[i]);
        side.iter().any(|&d| d < NEAR) && side.iter().any(|&d| d > -NEAR)
    })
}

/// Every triangle `actor`'s model draws, bar the shapes it can't read.
/// None for an actor with no model.
fn drawn(romfs: &Romfs, actor: &str) -> Vec<Triangle> {
    let model = || {
        let pack = ActorPack::load(romfs, actor).ok()?;
        let (project, model) = zootr_game::actors::shown_model(&pack).ok()??;
        let data = (romfs.read(&format!("{MODELS}{project}.{model}{MODEL}"))).ok()?;
        let skeleton = ounce_formats::skeleton(&data).ok()?;
        Some((data, skeleton))
    };
    let Some((data, skeleton)) = model() else {
        return Vec::new();
    };
    (ounce_formats::shape_names(&data).iter())
        .filter_map(|shape| {
            let points = ounce_formats::model_vertices(&data, &skeleton, shape).ok()?;
            let corners = ounce_formats::drawn_triangles(&data, shape, 0).ok()?;
            Some((points, corners))
        })
        .flat_map(|(points, corners)| {
            let triangles = corners.as_chunks::<3>().0.iter();
            (triangles.map(|t| t.map(|i| points[i].0))).collect::<Vec<_>>()
        })
        .collect()
}

/// The furthest `shelf` comes along its third axis, within `reach`, at
/// `at` on its first two.
fn foremost(shelf: &[Triangle], at: [f32; 2], reach: std::ops::Range<f32>) -> Option<f32> {
    let hit = |[a, b, c]: &Triangle| {
        let side = |[px, py]: [f32; 2], [qx, qy]: [f32; 2]| px * qy - qx * py;
        let from = |p: &[f32; 3]| [p[0] - a[0], p[1] - a[1]];
        let (ab, ac, to) = (from(b), from(c), [at[0] - a[0], at[1] - a[1]]);
        let area = side(ab, ac);
        if area.abs() < 1e-9 {
            return None;
        }
        let (u, v) = (side(to, ac) / area, side(ab, to) / area);
        let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0;
        inside.then(|| a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2]))
    };
    (shelf.iter().filter_map(hit))
        .filter(|z| reach.contains(z))
        .max_by(f32::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_content::heights;
    use zootr_game::game::dev_dump;

    /// The table has the shops' own plank and front for every slot.
    #[test]
    fn every_shop_slots_plank_and_front_are_the_shops() {
        let Some(romfs) = dev_dump() else { return };
        let slots = zootr_edits::shops::slots(&romfs).unwrap();
        let planks = planks(&romfs, &slots).unwrap();
        let fronts = fronts(&romfs, &slots).unwrap();
        assert_eq!((planks.len(), fronts.len()), (slots.len(), slots.len()));
        for slot in &slots {
            let of = slot.hash();
            let same = |fresh: &BTreeMap<u64, f32>, have: Option<f32>, off: f32| {
                let want = fresh.get(&of).copied();
                let same = match (want, have) {
                    (Some(w), Some(h)) => (w - h).abs() < off,
                    (w, h) => w == h,
                };
                assert!(same, "{} {}: {want:?} vs {have:?}", slot.shop, slot.number);
            };
            same(&planks, heights::plank(of), 1e-4);
            same(&fronts, heights::shelf_front(of), 1e-3);
        }
    }
}
