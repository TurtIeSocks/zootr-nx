//! The draft zones of a map's ground, beside the zones drawn on it by hand.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use zootr_derive::map::drawn::areas;
use zootr_derive::map::ground::{Clip, Drafts, Edge, Ground, Holes, Patch, Wet};
use zootr_derive::nav::bounds::rooms_on;
use zootr_derive::nav::water::float;
use zootr_game::known::MapName;
use zootr_logic::area_volumes::Regions;
use zootr_logic::rules::Book;
use zootr_logic::shape::encloses;
use zootr_seed::map::shown::Shown;

/// A patch smaller than this, in m2, is left out: a rock's top, a trough.
const LEAST: f32 = 10.0;
/// Holes smaller than this, in m2, are filled, as the app starts out.
const HOLES: f32 = 20.0;
/// How big a square of paint is, in m2.
const SQUARE: f32 = 0.25;

fn size(squares: usize) -> f32 {
    squares as f32 * SQUARE
}

/// Prints how the drafts of map `map`, cut at steps over `step` m and where
/// Link starts to swim, match its zones drawn by hand. He is counted on to
/// make `jumps` % of his longest jump.
pub fn patches(romfs: &Romfs, map: &MapName, step: f32, jumps: f32) -> Result<()> {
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
    let regions = Regions::of_map(romfs, map)?;
    let book = Book::load()?;
    let rooms = rooms_on(&book, map);
    let drafts = Drafts {
        edge: Edge {
            step,
            wet: Wet::Swum(float(child)),
            zones: &[],
            area: &|at| regions.as_ref()?.at(at),
        },
        within: [[left, top], [left + width, top + depth]],
        holes: Holes {
            under: HOLES,
            things: &[],
            float: float(child),
        },
        jumps: jumps / 100.0,
        stop: &AtomicBool::new(false),
    };
    let all = ground.drafts(romfs, map, &drafts, &state)?;
    let got: Vec<&Patch> = all.iter().filter(|p| p.size() >= LEAST).collect();
    println!(
        "{} drafts of {LEAST} m2 or more, of {}",
        got.len(),
        all.len()
    );
    let zones: Vec<_> = (rooms.iter())
        .flat_map(|r| &r.file.part)
        .filter(|p| !p.outline.is_empty())
        .collect();
    // The highest floor Link gets to at each spot: a zone drawn in 2D says no
    // more than that.
    let mut highest: HashMap<[i32; 2], (f32, usize)> = HashMap::new();
    for (b, patch) in got.iter().enumerate() {
        for p in &patch.squares {
            let at = [p.at[0], p.at[2]].map(|v| (v * 2.0).floor() as i32);
            let had = highest.entry(at).or_insert((p.at[1], b));
            if p.at[1] > had.0 {
                *had = (p.at[1], b);
            }
        }
    }
    let mut shared = vec![vec![0; got.len()]; zones.len()];
    let mut seen = vec![0; got.len()];
    for (at, (_, b)) in &highest {
        let spot = at.map(|k| (k as f32 + 0.5) / 2.0);
        seen[*b] += 1;
        for (k, zone) in zones.iter().enumerate() {
            shared[k][*b] += usize::from(encloses(&zone.outline, spot));
        }
    }
    // Whose each patch mostly is.
    let of: Vec<Option<usize>> = (0..got.len())
        .map(|b| {
            let k = (0..zones.len()).max_by_key(|k| shared[*k][b])?;
            (shared[k][b] * 2 > seen[b]).then_some(k)
        })
        .collect();
    println!("zone m2: how well its patches fit it, how many they are");
    for (k, zone) in zones.iter().enumerate() {
        let total: usize = shared[k].iter().sum();
        let mine: Vec<usize> = (0..got.len()).filter(|b| of[*b] == Some(k)).collect();
        let both: usize = mine.iter().map(|b| shared[k][*b]).sum();
        let theirs: usize = mine.iter().map(|b| seen[*b]).sum();
        let mut by: Vec<usize> = (0..got.len())
            .filter(|b| size(shared[k][*b]) >= 2.0)
            .collect();
        by.sort_by_key(|b| std::cmp::Reverse(shared[k][*b]));
        let list: Vec<String> = (by.iter().take(6))
            .map(|b| {
                format!(
                    "#{b} {:.0}/{:.0}{}{}",
                    size(shared[k][*b]),
                    size(seen[*b]),
                    if of[*b] == Some(k) { "" } else { "!" },
                    if got[*b].holds == 0 { " empty" } else { "" }
                )
            })
            .collect();
        println!(
            "{:>4} {:5.0}: {:3.0}% {:2}  {}",
            zone.key.to_string(),
            size(total),
            100.0 * both as f32 / (total + theirs - both).max(1) as f32,
            mine.len(),
            list.join(", ")
        );
    }
    println!("in no zone, or hardly:");
    for (b, patch) in got.iter().enumerate() {
        let taken: usize = shared.iter().map(|z| z[b]).sum();
        if taken * 10 < seen[b].max(1) {
            let [x, y, z] = patch.squares[patch.squares.len() / 2].at;
            println!(
                "  #{b} {:.0} m2 at {x:.0}, {y:.0}, {z:.0}, holds {}{}",
                patch.size(),
                patch.holds,
                if patch.water { ", water" } else { "" }
            );
        }
    }
    Ok(())
}
