//! `zootr probe parts --route`: the shortest way between two points over
//! the floor's arcs and gaps, each step with how it crosses.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use crate::nav::Far;
use crate::nav::graph::{Cross, dist};

/// Prints each step of the cheapest way from `a` to `b` on `map`: where
/// it lands, how (an edge, a link's way, a gap), the rise, and whether
/// the floor has an arc straight back.
/// With `walks`, only what derive's walks join, both ways: edges, walks,
/// steps and gaps. With `unseen`, no way runs over floor a guard sees or
/// water Link swims, as in derive's parts.
pub(super) fn route(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    a: [f32; 3],
    b: [f32; 3],
    walks: bool,
    unseen: bool,
) -> Result<()> {
    let level = crate::derive::rooms::area_level(romfs, game, map)?;
    let graph = level.graph();
    let gaps = graph.gaps(2.0);
    let n = graph.centers.len();
    let sights = zootr::sight::sights(romfs)?;
    let watch = crate::derive::rooms::watch::Watch::of(romfs, &level.placed, &sights)?;
    for (at, facing, s) in watch.guards() {
        println!("guard at {at:?} looking {facing:?}: {s:?}");
    }
    let seer = |f: usize| watch.seer(&graph, graph.centers[f]);
    let seen: Vec<bool> = match unseen {
        true => (0..n)
            .map(|f| graph.deep(graph.centers[f]) || seer(f).is_some())
            .collect(),
        false => vec![false; n],
    };
    let mut out: Vec<Vec<(usize, f32, String)>> = vec![vec![]; n];
    for (f, arcs) in graph.arcs.iter().enumerate() {
        for arc in arcs.iter().filter(|a| !seen[f] && !seen[a.to]) {
            let how = match arc.cross {
                Cross::Edge(_) => "edge".to_owned(),
                Cross::Link { via, .. } => format!("{via:?}").to_lowercase(),
            };
            if walks && !matches!(how.as_str(), "edge" | "walk" | "step") {
                continue;
            }
            if walks {
                out[arc.to].push((
                    f,
                    dist(graph.centers[f], graph.centers[arc.to]),
                    format!("{how}<"),
                ));
            }
            out[f].push((arc.to, dist(graph.centers[f], graph.centers[arc.to]), how));
        }
    }
    for h in gaps.iter().filter(|h| !seen[h.from] && !seen[h.to]) {
        let cost = dist(h.leave, h.land) + 1.0;
        out[h.from].push((h.to, cost, "gap".to_owned()));
        if walks {
            out[h.to].push((h.from, cost, "gap<".to_owned()));
        }
    }
    let from = graph
        .locate(a)
        .context("no floor under the first point")?
        .face;
    let to = graph
        .locate(b)
        .context("no floor under the second point")?
        .face;
    let mut best = vec![f32::INFINITY; n];
    let mut prev: Vec<Option<(usize, String)>> = vec![None; n];
    let mut heap = BinaryHeap::from([Reverse((Far(0.0), from))]);
    best[from] = 0.0;
    while let Some(Reverse((Far(d), f))) = heap.pop() {
        if f == to {
            break;
        }
        if d > best[f] {
            continue;
        }
        for (g, cost, how) in &out[f] {
            let nd = d + cost.max(0.01);
            if nd < best[*g] {
                best[*g] = nd;
                prev[*g] = Some((f, how.clone()));
                heap.push(Reverse((Far(nd), *g)));
            }
        }
    }
    let reached = best.iter().filter(|d| d.is_finite()).count();
    println!(
        "from face {from} at {:?}, to face {to} at {:?}: {reached} faces reached",
        graph.centers[from], graph.centers[to]
    );
    let mut steps = vec![];
    let mut f = to;
    while let Some((p, how)) = prev[f].clone() {
        steps.push((p, f, how));
        f = p;
    }
    if f != from {
        println!("no way from {a:?} to {b:?}");
        return Ok(());
    }
    steps.reverse();
    let back = |p: usize, f: usize| out[f].iter().any(|(g, ..)| *g == p);
    let mut last = String::new();
    for (p, f, how) in steps {
        let (c, rise) = (graph.centers[f], graph.centers[f][1] - graph.centers[p][1]);
        let one_way = if back(p, f) { "" } else { " ONE WAY" };
        let seen = match seer(f) {
            Some(g) => format!(" SEEN by {:.1},{:.1},{:.1}", g[0], g[1], g[2]),
            None => String::new(),
        };
        // Runs of plain edges print once.
        let plain = one_way.is_empty() && seen.is_empty() && rise.abs() <= 0.6;
        if how != "edge" || !plain || last != "edge" {
            println!(
                "{how:6} to {:.1},{:.1},{:.1} rise {rise:+.1}{one_way}{seen}",
                c[0], c[1], c[2]
            );
        }
        last = how;
    }
    println!("cost {:.1}", best[to]);
    Ok(())
}
