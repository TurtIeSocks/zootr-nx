//! `zootr probe terrain`: how each terrain a map lays lies under its
//! navmesh, the walked ground it should carry.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::checks::xyz;
use crate::nav::mesh::Wall;
use crate::nav::terrain::{self, SUFFIX};

/// A navmesh corner this near a terrain's floor stands on it, in m.
const ON: f32 = 0.3;

/// Prints each terrain `map` lays (its scene's, each placed terrain
/// actor's with its pose), its bounds, and against its navmesh: the
/// corners over it, those on it, those on it and no other terrain, and
/// the gaps from corner down to it at the quartiles. With `alone`, the
/// corners on that terrain and no other instead.
pub(super) fn terrain(romfs: &Romfs, game: &Path, map: &str, alone: Option<&str>) -> Result<()> {
    let placed = crate::warp::placements_in(romfs, map)?;
    let walls = terrain::walls(romfs, game, map, &placed)?;
    let mesh = crate::nav::load(romfs, game, map)?;
    let mut by: BTreeMap<&str, Vec<&Wall>> = BTreeMap::new();
    for w in &walls {
        by.entry(w.name.strip_suffix(SUFFIX).unwrap_or(&w.name))
            .or_default()
            .push(w);
    }
    let on_it = |walls: &[&Wall], v: &[f32; 3]| {
        (walls.iter().flat_map(|w| w.floors_at(v[0], v[2]))).any(|h| (v[1] - h).abs() <= ON)
    };
    let only = |name: &str, v: &[f32; 3]| {
        on_it(&by[name], v) && (by.iter()).all(|(n, w)| *n == name || !on_it(w, v))
    };
    if let Some(name) = alone {
        anyhow::ensure!(by.contains_key(name), "{map} lays no terrain {name}");
        for v in mesh.vertices.iter().filter(|v| only(name, v)) {
            println!("{}", xyz(*v));
        }
        return Ok(());
    }
    println!("terrain\tcorners over\ton\ton it alone\tgaps at 25/50/75%\tfrom\tto\tplaced");
    for (name, walls) in &by {
        let alone = mesh.vertices.iter().filter(|v| only(name, v)).count();
        // Each corner's gap to the terrain floor nearest its height.
        let mut gaps: Vec<f32> = (mesh.vertices.iter())
            .filter_map(|v| {
                (walls.iter().flat_map(|w| w.floors_at(v[0], v[2])))
                    .map(|h| v[1] - h)
                    .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            })
            .collect();
        gaps.sort_by(f32::total_cmp);
        let on = gaps.iter().filter(|g| g.abs() <= ON).count();
        let at = |f: f32| {
            let i = ((gaps.len().max(1) - 1) as f32 * f) as usize;
            gaps.get(i).map_or("-".to_owned(), |g| format!("{g:+.1}"))
        };
        let lo = walls
            .iter()
            .map(|w| w.lo)
            .reduce(|a, b| [0, 1, 2].map(|i| a[i].min(b[i])));
        let hi = walls
            .iter()
            .map(|w| w.hi)
            .reduce(|a, b| [0, 1, 2].map(|i| a[i].max(b[i])));
        let poses: Vec<String> = (placed.iter().filter(|p| p.name == *name))
            .map(|p| {
                let s = p.pose;
                format!(
                    "at {} turned {} scaled {}",
                    xyz(s.at),
                    xyz(s.rotate),
                    xyz(s.scale)
                )
            })
            .collect();
        println!(
            "{name}\t{}\t{on}\t{alone}\t{} {} {}\t{}\t{}\t{}",
            gaps.len(),
            at(0.25),
            at(0.5),
            at(0.75),
            lo.map_or("-".to_owned(), xyz),
            hi.map_or("-".to_owned(), xyz),
            match poses.is_empty() {
                true => "the scene's".to_owned(),
                false => poses.join("; "),
            }
        );
    }
    Ok(())
}
