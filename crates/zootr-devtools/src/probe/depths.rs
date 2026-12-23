//! What lies under a map's water and lava: for each surface, how deep the
//! first floor under it is and what that floor is made of. Lava comes in
//! three kinds by its collision: a hot floor Link stands on (`Stone/Hot`,
//! Goron City's and Dodongo's Cavern's), a hard lava plane he sinks to
//! (`Stone/Soft`, a box of its own), and a lava model with nothing under
//! it, which he falls through.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::collision::material;
use zootr_derive::nav::Level;
use zootr_derive::nav::filter::Filter;
use zootr_derive::nav::mesh::{self, Wall};
use zootr_derive::nav::water::{self, Water};
use zootr_game::placed::Placement;

/// How far apart a surface is sampled, in m, unless it's so wide that
/// [`MOST`] samples spread sparser.
const STEP: f32 = 1.0;
const MOST: f32 = 4000.0;
/// How far under a surface its floor is looked for, in m.
const LOOK: f32 = 30.0;
/// How far over a surface a floor may stand and still be its bottom: a
/// hot floor is the lava's own surface.
const FLUSH: f32 = 0.05;
/// The side of a cell in the floors' index, in m.
const CELL: f32 = 4.0;

/// The floors Link's feet meet in a map, each with its material, indexed
/// by the cells of the ground they lie over.
struct Floors {
    /// The pieces with solid collision of their own.
    solid: HashSet<String>,
    triangles: Vec<([[f32; 3]; 3], usize)>,
    labels: Vec<String>,
    cells: HashMap<(i32, i32), Vec<usize>>,
}

fn cell(v: f32) -> i32 {
    (v / CELL).floor() as i32
}

impl Floors {
    /// Every solid triangle in `placed` that faces up gently enough to
    /// stand on, by a material that meets Link on foot.
    fn of(romfs: &Romfs, game: &Path, placed: &[Placement]) -> Result<Self> {
        let filter = Filter::get(romfs)?;
        let mut uses = HashMap::new();
        for p in placed {
            if !uses.contains_key(p.name.as_str()) {
                uses.insert(p.name.as_str(), mesh::mesh_names(romfs, filter, &p.name)?);
            }
        }
        let wanted: HashSet<&str> = uses.values().flatten().map(|u| u.name.as_str()).collect();
        let meshes = mesh::meshes(romfs, game, &wanted)?;
        let solid = (uses.iter())
            .filter(|(_, u)| u.iter().any(|u| !u.air))
            .map(|(name, _)| (*name).to_owned())
            .collect();
        let mut labels: BTreeMap<String, usize> = BTreeMap::new();
        let mut triangles = vec![];
        for p in placed {
            for u in uses[p.name.as_str()].iter().filter(|u| !u.air) {
                let Some(m) = meshes.get(&u.name) else {
                    continue;
                };
                let touches = mesh::touches(filter, u.body, m);
                let posed = Wall::posed(&u.name, m, &p.pose);
                for (i, t) in posed.triangles.into_iter().enumerate() {
                    let k = usize::from(m.triangle_materials.get(i).copied().unwrap_or(0));
                    let on_foot = touches
                        .get(k)
                        .or(touches.first())
                        .is_some_and(|t| t.on_foot);
                    if !on_foot || !mesh::floor_normal(&t) || !mesh::facing_up(&t) {
                        continue;
                    }
                    let label = m
                        .materials
                        .get(k)
                        .map_or("-".to_owned(), |m| material(filter, m));
                    let n = labels.len();
                    triangles.push((t, *labels.entry(label).or_insert(n)));
                }
            }
        }
        let mut names = vec![String::new(); labels.len()];
        for (label, i) in labels {
            names[i] = label;
        }
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, (t, _)) in triangles.iter().enumerate() {
            let lo = |a: usize| t.iter().map(|v| v[a]).fold(f32::MAX, f32::min);
            let hi = |a: usize| t.iter().map(|v| v[a]).fold(f32::MIN, f32::max);
            for x in cell(lo(0))..=cell(hi(0)) {
                for z in cell(lo(2))..=cell(hi(2)) {
                    cells.entry((x, z)).or_default().push(i);
                }
            }
        }
        Ok(Self {
            solid,
            triangles,
            labels: names,
            cells,
        })
    }

    /// The highest floor at (x, z) between `low` and `high`: its height
    /// and its material's label.
    fn highest(&self, x: f32, z: f32, low: f32, high: f32) -> Option<(f32, usize)> {
        (self.cells.get(&(cell(x), cell(z)))?.iter())
            .filter_map(|&i| {
                let (t, label) = &self.triangles[i];
                let h = mesh::height_in(t, x, z)?;
                (low..=high).contains(&h).then_some((h, *label))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The floor under a surface at `top` over (x, z), from [`FLUSH`] over
    /// it to [`LOOK`] under it, or `None` on its bank: no floor under it
    /// but ground over it, the surface's box spreading under a hill. Under
    /// a bridge, the floor under the surface still counts.
    fn under(&self, x: f32, z: f32, top: f32) -> Option<Option<(f32, usize)>> {
        match self.highest(x, z, top - LOOK, top + FLUSH) {
            Some(floor) => Some(Some(floor)),
            None => self
                .highest(x, z, top + FLUSH, top + LOOK)
                .is_none()
                .then_some(None),
        }
    }
}

/// Whether a placement named `name` is lava's look alone: a lava piece of
/// the scenery with no collision of its own, falls aside. The crater's
/// crust and Dodongo's Cavern's hot floors go by lava's name too, and
/// have their own.
fn lava_look(name: &str, floors: &Floors) -> bool {
    let low = name.to_lowercase();
    name.starts_with("Land_")
        && (low.contains("lava") || low.contains("lave"))
        && !low.contains("fall")
        && !floors.solid.contains(name)
}

/// Prints each water and lava surface in `map`: its height, how many of
/// its samples lie over a floor, on its bank (ground over it, none under)
/// or over nothing within [`LOOK`] either way (past the map's edge, inside
/// a house, or bottomless), how deep the floor is under it (least, middle,
/// most), and what that floor is made of. Water also says how much of it
/// each age wades in rather than swims. Shares are of the samples over a
/// floor.
pub fn depths(romfs: &Romfs, game: &Path, map: &str) -> Result<()> {
    let level = Level::of(romfs, game, map)?;
    let floors = Floors::of(romfs, game, &level.placed)?;
    let looks = water::planes(
        &level.placed,
        |name| lava_look(name, &floors),
        |a| water::volume(romfs, game, a),
        |_| true,
    )?;
    let kinds = [
        ("water", &level.waters),
        ("lava plane", &level.lava),
        ("lava look", &looks),
    ];
    for (kind, surfaces) in kinds {
        for w in surfaces {
            report(kind, w, &floors);
        }
    }
    hot(&floors);
    Ok(())
}

fn report(kind: &str, w: &Water, floors: &Floors) {
    let (lo, hi) = (w.corners.iter()).fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), c| {
        (
            [lo[0].min(c[0]), lo[1].min(c[1])],
            [hi[0].max(c[0]), hi[1].max(c[1])],
        )
    });
    let step = STEP.max(((hi[0] - lo[0]) * (hi[1] - lo[1]) / MOST).sqrt());
    let (mut depths, mut nothing, mut bank) = (vec![], 0, 0);
    let mut by: BTreeMap<usize, usize> = BTreeMap::new();
    let mut x = lo[0] + step / 2.0;
    while x < hi[0] {
        let mut z = lo[1] + step / 2.0;
        while z < hi[1] {
            if w.spreads(x, z) {
                match floors.under(x, z, w.surface) {
                    Some(Some((h, label))) => {
                        depths.push(w.surface - h);
                        *by.entry(label).or_default() += 1;
                    }
                    Some(None) => nothing += 1,
                    None => bank += 1,
                }
            }
            z += step;
        }
        x += step;
    }
    let hash = w.hash.map_or("-".into(), |h| h.to_string());
    print!(
        "{kind} {} {hash} surface {:.1}: {} over a floor, {bank} on its bank, {nothing} over nothing",
        w.name,
        w.surface,
        depths.len()
    );
    depths.sort_by(f32::total_cmp);
    let (Some(least), Some(most)) = (depths.first(), depths.last()) else {
        println!();
        return;
    };
    let middle = depths[depths.len() / 2];
    print!("; depth {least:.1} / {middle:.1} / {most:.1}");
    let share = |n: usize| 100 * n / depths.len();
    if kind == "water" {
        let wades = |child| share(depths.iter().filter(|&&d| d < water::float(child)).count());
        print!("; wades child {}% adult {}%", wades(true), wades(false));
    }
    let mut found: Vec<(usize, usize)> = by.into_iter().collect();
    found.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    let found: Vec<String> = (found.iter().take(3))
        .map(|&(l, n)| format!("{} {}%", floors.labels[l], share(n)))
        .collect();
    println!("; floor {}", found.join(", "));
}

/// Prints the hot floors: each material with a `Hot` sub-material, its
/// triangles, their area from above and the heights they span.
fn hot(floors: &Floors) {
    for (l, label) in floors
        .labels
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("/Hot"))
    {
        let ts: Vec<_> = floors.triangles.iter().filter(|(_, k)| *k == l).collect();
        let area: f32 = (ts.iter())
            .map(|([p, q, r], _)| {
                ((q[0] - p[0]) * (r[2] - p[2]) - (r[0] - p[0]) * (q[2] - p[2])).abs() / 2.0
            })
            .sum();
        let ys = ts.iter().flat_map(|(t, _)| t.iter().map(|v| v[1]));
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
        println!(
            "hot floor {label}: {} triangles, {area:.0} m², y {lo:.1} to {hi:.1}",
            ts.len()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A floor of one flat square 10 m wide at `y`, labelled `label`.
    fn square(y: f32, label: usize) -> [([[f32; 3]; 3], usize); 2] {
        let [a, b, c, d] = [
            [0.0, y, 0.0],
            [10.0, y, 0.0],
            [10.0, y, 10.0],
            [0.0, y, 10.0],
        ];
        [([a, c, b], label), ([a, d, c], label)]
    }

    fn floors(triangles: Vec<([[f32; 3]; 3], usize)>) -> Floors {
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for i in 0..triangles.len() {
            for x in 0..=2 {
                for z in 0..=2 {
                    cells.entry((x, z)).or_default().push(i);
                }
            }
        }
        Floors {
            solid: HashSet::new(),
            triangles,
            labels: vec!["Stone/Undefined".into(), "Stone/Soft".into()],
            cells,
        }
    }

    #[test]
    fn a_surface_reads_the_highest_floor_under_it() {
        let f = floors([square(90.0, 0), square(99.3, 1)].concat());
        let (h, label) = f.under(5.0, 5.0, 100.0).unwrap().unwrap();
        assert_eq!((h, label), (99.3, 1));
    }

    #[test]
    fn ground_over_a_surface_with_none_under_is_its_bank() {
        let f = floors(square(101.0, 0).to_vec());
        assert_eq!(f.under(5.0, 5.0, 100.0), None);
    }

    #[test]
    fn a_bridge_over_water_leaves_the_bed_under_it() {
        let f = floors([square(103.0, 0), square(99.0, 1)].concat());
        assert_eq!(f.under(5.0, 5.0, 100.0), Some(Some((99.0, 1))));
    }

    #[test]
    fn nothing_within_reach_either_way_is_nothing() {
        let f = floors(square(100.0 - LOOK - 1.0, 0).to_vec());
        assert_eq!(f.under(5.0, 5.0, 100.0), Some(None));
    }
}
