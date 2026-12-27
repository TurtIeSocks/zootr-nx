//! The patches a bucket would fill of a map's ground, beside the zones drawn
//! on it by hand.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::par_map;
use ounce_romfs::Romfs;
use zootr_derive::map::drawn::areas;
use zootr_derive::map::ground::{Clip, Edge, Ground, Paint};
use zootr_derive::nav::Level;
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::known::MapName;
use zootr_game::placed::Map;
use zootr_logic::rules::Book;
use zootr_logic::shape::encloses;
use zootr_seed::map::shown::Shown;

/// A patch smaller than this, in m2, is left out: a rock's top, a trough.
const LEAST: f32 = 10.0;
/// How big a square of paint is, in m2.
const SQUARE: f32 = 0.25;
/// Two floors nearer than this, in m, are one.
const SAME: f32 = 0.05;

fn size(squares: usize) -> f32 {
    squares as f32 * SQUARE
}

/// Prints how the patches of map `map`'s floor, cut at steps over `step` m
/// and at the water's edge, match its zones drawn by hand.
pub fn patches(romfs: &Romfs, map: &MapName, step: f32) -> Result<()> {
    let areas = areas(romfs)?;
    let (area, child) = (areas.iter())
        .filter(|a| a.host.is_none())
        .find_map(|a| {
            let at = (a.maps.iter()).position(|m| m.as_deref() == Some(&**map))?;
            Some((a, at == 0))
        })
        .context("no area has a picture of that map")?;
    let clip = Clip::of(area, &[]).context("its area has no picture")?;
    let state = Shown::new_file(child);
    let ground = Ground::of(romfs, map, Some(&clip))?;
    let [left, top, width, depth] = clip.frame;
    let edge = Edge {
        step,
        shore: true,
        zones: &[],
    };
    let all = ground.patches([left, top], [left + width, top + depth], &edge, &state);
    let level = Level::read(romfs, &Map::open(romfs, map)?)?;
    let graph = level.graph();
    // Where the game's navmesh goes: cliff tops and the hills behind are
    // floors too.
    let walked = |p: &Paint| {
        let [x, y, z] = p.at;
        (graph.locate(p.at))
            .is_some_and(|s| (s.at[0] - x).hypot(s.at[2] - z) < 0.5 && (s.at[1] - y).abs() < 1.0)
    };
    let big: Vec<&Vec<Paint>> = (all.iter()).filter(|p| size(p.len()) >= LEAST).collect();
    let reached = par_map(&big, |patch| {
        let some: Vec<&Paint> = patch.iter().step_by(1 + patch.len() / 2000).collect();
        some.iter().filter(|p| walked(p)).count() * 3 >= some.len()
    });
    let floors = big.len();
    let big: Vec<&Vec<Paint>> = (big.into_iter().zip(reached))
        .filter_map(|(p, r)| r.then_some(p))
        .collect();
    println!(
        "{} patches of {LEAST} m2 or more Link walks, of {floors}",
        big.len(),
    );
    let book = Book::load()?;
    let rooms = rooms_on(&book, map);
    let zones: Vec<_> = (rooms.iter())
        .flat_map(|r| &r.file.part)
        .filter(|p| !p.outline.is_empty())
        .collect();
    // The highest floor Link walks at each spot: a zone drawn in 2D says no
    // more than that.
    let mut top: HashMap<[i32; 2], (f32, usize)> = HashMap::new();
    for (b, patch) in big.iter().enumerate() {
        for p in patch.iter() {
            let at = [p.at[0], p.at[2]].map(|v| (v * 2.0).floor() as i32);
            let had = top.entry(at).or_insert((p.at[1], b));
            if p.at[1] > had.0 {
                *had = (p.at[1], b);
            }
        }
    }
    let mut shared = vec![vec![0; big.len()]; zones.len()];
    for (at, (_, b)) in &top {
        let spot = at.map(|k| (k as f32 + 0.5) / 2.0);
        for (k, zone) in zones.iter().enumerate() {
            shared[k][*b] += usize::from(encloses(&zone.outline, spot));
        }
    }
    for (zone, in_patch) in zones.iter().zip(&shared) {
        let mut by: Vec<(usize, usize)> = (in_patch.iter().copied().enumerate())
            .filter(|(_, n)| size(*n) >= 2.0)
            .collect();
        by.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let total: usize = in_patch.iter().sum();
        let list: Vec<String> = (by.iter().take(6))
            .map(|(b, n)| format!("#{b} {:.0} of its {:.0}", size(*n), size(big[*b].len())))
            .collect();
        println!("{} {:.0} m2: {}", zone.key, size(total), list.join(", "));
    }
    println!("in no zone, or hardly:");
    for (b, patch) in big.iter().enumerate() {
        let taken: usize = shared.iter().map(|z| z[b]).sum();
        if taken * 10 < patch.len() {
            let [x, y, z] = patch[patch.len() / 2].at;
            let mesh = (ground.floors(x, z).into_iter())
                .find(|f| (f.y - y).abs() < SAME)
                .map_or(String::new(), |f| f.mesh);
            println!(
                "  #{b} {:.0} m2 at {x:.0}, {y:.0}, {z:.0}, {mesh}",
                size(patch.len())
            );
        }
    }
    Ok(())
}
