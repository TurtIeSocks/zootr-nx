//! `zootr probe joined`: a map's floor zones joined by Link's moves into
//! parts (the clean slate), the links between them by need, and how they
//! score against a folder's drawn files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::checks::xyz;
use crate::map::zone_links::{
    Drawn, Needs, Parts, ZoneLink, need, parts, placed_at, reach_need, walked_zone, ways_of,
};
use crate::map::zones::Zone;
use crate::nav::graph::Snap;
use crate::nav::picture::{Picture, Rgb};
use crate::probe::water::print_route;
use crate::probe::zones::write_tsv;

/// Parts under this, in m², are listed by count only.
const SHOWN: f32 = 20.0;

/// The biggest parts' colours, largest first; the rest are grey.
const PALETTE: [(&str, Rgb); 12] = [
    ("red", [230, 60, 60]),
    ("blue", [70, 110, 240]),
    ("yellow", [240, 210, 40]),
    ("green", [60, 190, 80]),
    ("magenta", [220, 70, 220]),
    ("cyan", [60, 220, 230]),
    ("orange", [250, 140, 30]),
    ("purple", [140, 80, 200]),
    ("lime", [170, 240, 60]),
    ("pink", [250, 160, 190]),
    ("brown", [150, 100, 50]),
    ("teal", [30, 140, 130]),
];

/// What `probe joined` shows beside the parts, as its flags give them.
pub(super) struct Shown<'a> {
    pub drawn: Option<&'a Path>,
    pub near: Option<[f32; 3]>,
    pub png: Option<&'a Path>,
    pub tsv: Option<&'a Path>,
    pub part: Option<usize>,
    /// With `near`, the route from here to it instead.
    pub from: Option<[f32; 3]>,
}

/// Prints the parts by size, the links between the shown ones, then the
/// score against `drawn`'s files.
pub(super) fn joined(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    child: Option<bool>,
    shown: Shown,
) -> Result<()> {
    let Shown {
        drawn,
        near,
        png,
        tsv,
        part,
        from,
    } = shown;
    let parts = parts(romfs, game, map, child)?;
    let drawn = drawn.map(|dir| Drawn::read(romfs, map, dir)).transpose()?;
    if let Some(out) = png {
        draw(&parts, drawn.as_ref(), near, out)?;
    }
    if let Some(out) = tsv {
        write_tsv(out, &parts.floor.zones, |z, zone| {
            let doorway = zone.doorway.map_or("-".to_owned(), |d| d.to_string());
            format!("{}\t{}\t{doorway}", parts.part[z], zone.bare)
        })?;
    }
    if let Some(p) = part {
        let crosses = |l: &&ZoneLink| (parts.part[l.from] == p) != (parts.part[l.to] == p);
        show_moves(&parts, parts.links.iter().filter(crosses));
        return Ok(());
    }
    if let (Some(to), Some(from)) = (near, from) {
        return print_route(&parts.floor.level.graph(), from, to);
    }
    if let Some(at) = near {
        show_near(&parts, at);
        return Ok(());
    }
    let areas = parts.areas();
    let mut order: Vec<usize> = (0..parts.count).collect();
    order.sort_by(|&a, &b| areas[b].total_cmp(&areas[a]));
    let label = |p: usize| {
        let zone = (0..parts.part.len())
            .filter(|&z| parts.part[z] == p)
            .max_by(|&a, &b| {
                parts.floor.zones[a]
                    .area
                    .total_cmp(&parts.floor.zones[b].area)
            });
        zone.map_or("-".to_owned(), |z| xyz(parts.floor.zones[z].label))
    };
    let zones = |p: usize| parts.part.iter().filter(|&&q| q == p).count();
    let bare: Vec<&Zone> = parts.floor.zones.iter().filter(|z| z.bare).collect();
    println!(
        "{map}: {} zones ({} bare, {:.0} m2), {} links, {} parts",
        parts.floor.zones.len(),
        bare.len(),
        bare.iter().map(|z| z.area).sum::<f32>(),
        parts.links.len(),
        parts.count
    );
    println!("part\tm2\tzones\tat");
    let shown: Vec<usize> = order
        .iter()
        .copied()
        .filter(|&p| areas[p] >= SHOWN)
        .collect();
    for &p in &shown {
        println!("p{p}\t{:.0}\t{}\t{}", areas[p], zones(p), label(p));
    }
    println!("{} more under {SHOWN} m2", order.len() - shown.len());
    let between = parts.between();
    println!("\nlinks between those:");
    for ((a, b), ways) in &between {
        if shown.contains(a) && shown.contains(b) {
            let kinds: BTreeSet<&str> = (parts.links.iter())
                .filter(|l| (parts.part[l.from], parts.part[l.to]) == (*a, *b))
                .map(|l| l.via.word())
                .collect();
            let kinds: Vec<&str> = kinds.into_iter().collect();
            println!("p{a} -> p{b}\t{}\t({})", need(ways), kinds.join(", "));
        }
    }
    show_objects(romfs, game, map, &parts)?;
    if let Some(drawn) = &drawn {
        score(romfs, map, &parts, drawn)?;
    }
    Ok(())
}

/// How far round `--near` a close-up reaches, in m.
const CLOSE: f32 = 30.0;

/// The corners of a square `r` either side of `at`.
fn square(at: [f32; 2], r: f32) -> [[f32; 2]; 4] {
    let [x, z] = at;
    [
        [x - r, z - r],
        [x + r, z - r],
        [x + r, z + r],
        [x - r, z + r],
    ]
}

/// Lists the objects that open or close a way (climbs, crawls, doors,
/// obstacles, platforms), each with the part it stands in.
fn show_objects(romfs: &Romfs, game: &Path, map: &str, parts: &Parts) -> Result<()> {
    use crate::map::objects::{Kind, objects_on};
    let shown = [
        Kind::Climb,
        Kind::Crawl,
        Kind::Door,
        Kind::Obstacle,
        Kind::Platform,
    ];
    println!("\nobjects:");
    for o in objects_on(romfs, game, map, &parts.floor.zones)? {
        if !shown.contains(&o.kind) {
            continue;
        }
        let [x, y, z] = o.at;
        let part = parts.at(o.at).map_or("-".to_owned(), |p| format!("p{p}"));
        let label = o.label.as_deref().unwrap_or("");
        println!(
            "{}\t{}\t{x:.1},{y:.1},{z:.1}\t{part}\t{label}",
            o.kind.name(),
            o.name
        );
    }
    Ok(())
}

/// Draws the parts from above, each its own colour, those over [`SHOWN`]
/// numbered, and the drawn parts' spots as white squares.
fn draw(parts: &Parts, drawn: Option<&Drawn>, near: Option<[f32; 3]>, out: &Path) -> Result<()> {
    let zones = &parts.floor.zones;
    let all = zones.iter().flat_map(|z| z.rings.iter().flatten());
    let (lo, hi) = all.fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    // Round `--near`, a close-up with the moves drawn on it.
    let (lo, hi, scale) = match near {
        Some([x, _, z]) => ([x - CLOSE, z - CLOSE], [x + CLOSE, z + CLOSE], 16.0),
        None => ([lo[0] - 4.0, lo[1] - 4.0], [hi[0] + 4.0, hi[1] + 4.0], 6.0),
    };
    let mut pic = Picture::new(lo, hi, scale, [24, 24, 24]);
    let areas = parts.areas();
    let mut big: Vec<usize> = (0..parts.count).collect();
    big.sort_by(|&a, &b| areas[b].total_cmp(&areas[a]));
    let colour = |p: usize| -> Rgb {
        match big.iter().position(|&q| q == p) {
            Some(i) if i < PALETTE.len() => PALETTE[i].1,
            _ => {
                let h = (p as u32).wrapping_mul(2_654_435_761);
                let g = 90 + (h >> 8) as u8 % 60;
                [g, g, g]
            }
        }
    };
    println!("colours:");
    for (i, (name, _)) in PALETTE.iter().enumerate().filter(|(i, _)| *i < big.len()) {
        println!("  p{}\t{name}", big[i]);
    }
    let mut order: Vec<usize> = (0..zones.len()).collect();
    order.sort_by(|&a, &b| zones[a].heights[1].total_cmp(&zones[b].heights[1]));
    for &z in &order {
        let mut c = colour(parts.part[z]);
        if zones[z].surface.name() != "ground" {
            c = c.map(|v| v / 2);
        }
        for ring in &zones[z].rings {
            pic.fill(ring, c);
        }
    }
    for p in (0..parts.count).filter(|&p| areas[p] >= SHOWN) {
        let biggest = (0..zones.len())
            .filter(|&z| parts.part[z] == p)
            .max_by(|&a, &b| zones[a].area.total_cmp(&zones[b].area));
        if let Some(z) = biggest {
            let [x, _, y] = zones[z].label;
            pic.number(p as u32, [x, y], 2.0, [0, 0, 0]);
        }
    }
    if near.is_some() {
        for l in &parts.links {
            let colour: Rgb = match l.via.word() {
                "drop" | "fall" => [255, 40, 40],
                "jump" => [255, 230, 0],
                "climb" => [0, 255, 120],
                "swim" | "dive" => [80, 160, 255],
                "crawl" => [200, 0, 255],
                _ => continue,
            };
            let (a, b) = ([l.leave[0], l.leave[2]], [l.land[0], l.land[2]]);
            pic.line(a, b, colour, 2);
            pic.fill(&square(b, 0.25), colour);
        }
    }
    for at in drawn.iter().flat_map(|d| d.spots.values()) {
        let [x, _, z] = *at;
        pic.fill(&square([x, z], 0.8), [255; 3]);
    }
    std::fs::write(out, pic.png()?)?;
    println!(
        "drew {} (from {:.1},{:.1} at {scale} px a m)",
        out.display(),
        lo[0],
        lo[1]
    );
    Ok(())
}

/// Prints each zone within 5 m of `at`: its part, surface, size and
/// heights, then every move into or out of those zones.
fn show_near(parts: &Parts, at: [f32; 3]) {
    let zones = parts.near(at, 5.0);
    println!("zones near {}:", xyz(at));
    for &z in &zones {
        let zone = &parts.floor.zones[z];
        println!(
            "z{z}\tp{}\t{}\t{:.1} m2\t{:.2} to {:.2}\tat {}",
            parts.part[z],
            zone.surface.name(),
            zone.area,
            zone.heights[0],
            zone.heights[1],
            xyz(zone.label)
        );
    }
    let graph = parts.floor.level.graph();
    let zone = |f: usize| parts.floor.zone[f].map_or("-".to_owned(), |z| format!("z{z}"));
    let snap = |s: Option<Snap>| {
        s.map_or("none".to_owned(), |s| {
            format!("f{} {} at {}", s.face, zone(s.face), xyz(s.at))
        })
    };
    let flat = |a: [f32; 3]| (a[0] - at[0]).hypot(a[2] - at[2]);
    for c in (parts.floor.level.crawls.iter()).filter(|c| c.ends.iter().any(|&e| flat(e) < 10.0)) {
        println!("crawl, its ends:");
        for e in c.ends {
            let level = graph.nearest(e, 2.0, |_, q| (q[1] - e[1]).abs() < 0.5);
            let any = graph.nearest(e, 4.0, |_, _| true);
            let walked = level.and_then(|s| walked_zone(&graph, &parts.floor.zone, s.face));
            let walked = walked.map_or("none".to_owned(), |z| format!("z{z} (p{})", parts.part[z]));
            println!(
                "  {}\tlevel {}\tany {}\twalks to {walked}",
                xyz(e),
                snap(level),
                snap(any)
            );
        }
    }
    println!("\nmoves:");
    show_moves(
        parts,
        parts
            .links
            .iter()
            .filter(|l| zones.contains(&l.from) || zones.contains(&l.to)),
    );
}

/// Prints each of `links`: its zones and parts, way, need and spots.
fn show_moves<'a>(parts: &Parts, links: impl Iterator<Item = &'a ZoneLink>) {
    for l in links {
        println!(
            "z{} (p{}) -> z{} (p{})\t{}\t{}\t{} to {}",
            l.from,
            parts.part[l.from],
            l.to,
            parts.part[l.to],
            l.via.word(),
            need(&BTreeSet::from([l.needs.clone()])),
            xyz(l.leave),
            xyz(l.land)
        );
    }
}

/// How far from a drawn spot its part may lie, in m: the drawing is a
/// guide to the parts, not to the metre (the maintainer, 2026-12-18).
const LOOSE: f32 = 3.0;

/// The part of a spot drawn at `at` whose drawn checks count in
/// `checks` ([`check_parts`]): the part under it, unless that holds none
/// of them and a part within [`LOOSE`] holds some, then the one of those
/// that holds the most.
fn spot_part(parts: &Parts, at: [f32; 3], checks: &[Vec<usize>]) -> Option<usize> {
    let under = parts.at(at);
    let held = |p: &usize| checks.iter().filter(|c| c.contains(p)).count();
    if under.is_none_or(|p| held(&p) > 0) {
        return under;
    }
    let near: BTreeSet<usize> = (parts.near(at, LOOSE).into_iter())
        .map(|z| parts.part[z])
        .collect();
    (near.iter())
        .filter(|p| held(p) > 0)
        .max_by_key(|p| held(p))
        .copied()
        .or(under)
}

/// The parts a check standing at `at` counts in: its own, and each part
/// a way into a gate's doorway in its own leaves. The maintainer may draw
/// an item under a rock, or in a room behind a cracked wall, in the part
/// round the gate, the gate's need its own.
fn check_parts(parts: &Parts, at: [f32; 3]) -> Vec<usize> {
    let Some(own) = parts.zone(at).map(|z| parts.part[z]) else {
        return vec![];
    };
    let door = |z: usize| parts.part[z] == own && parts.floor.zones[z].doorway.is_some();
    let mut out: Vec<usize> = (parts.links.iter())
        .filter(|l| door(l.to))
        .map(|l| parts.part[l.from])
        .chain([own])
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Prints which part each drawn part's spot and checks fall in, then each
/// drawn link beside what the parts give.
fn score(romfs: &Romfs, map: &str, parts: &Parts, drawn: &Drawn) -> Result<()> {
    let placed = placed_at(romfs, map)?;
    let check_part = |hash: u64| {
        placed
            .get(&hash)
            .map_or(vec![], |&at| check_parts(parts, at))
    };
    let ours: BTreeMap<&str, Option<usize>> = (drawn.spots.iter())
        .map(|(key, &at)| {
            let checks: Vec<Vec<usize>> = (drawn.checks.iter())
                .filter(|c| c.part == *key)
                .map(|c| check_part(c.hash))
                .collect();
            (key.as_str(), spot_part(parts, at, &checks))
        })
        .collect();
    let part = |p: Option<usize>| p.map_or("none".to_owned(), |p| format!("p{p}"));
    println!("\ndrawn parts:");
    for (key, p) in &ours {
        let at = drawn.spots[*key];
        let moved = match parts.at(at) {
            dot if dot != *p => format!("\t(its dot in {})", part(dot)),
            _ => String::new(),
        };
        println!("{key}\t{}\t{}{moved}", part(*p), xyz(at));
    }
    let own_part = |hash: u64| {
        let at = placed.get(&hash)?;
        parts.zone(*at).map(|z| parts.part[z])
    };
    let (mut right, mut wrong) = (0, vec![]);
    for c in &drawn.checks {
        let got = check_part(c.hash);
        let want = ours.get(c.part.as_str()).copied().flatten();
        match want.is_some_and(|w| got.contains(&w)) {
            true => right += 1,
            false => {
                let cost = want
                    .zip(own_part(c.hash))
                    .and_then(|(w, own)| parts.path_need(w, own));
                wrong.push((c, got, cost.unwrap_or_else(|| "none".to_owned())));
            }
        }
    }
    println!(
        "\nchecks: {right} of {} in their drawn part",
        drawn.checks.len()
    );
    for (c, got, cost) in wrong {
        let got: Vec<String> = got.iter().map(|&p| part(Some(p))).collect();
        let got = match got.is_empty() {
            true => "none".to_owned(),
            false => got.join(" or "),
        };
        println!(
            "  {}\tdrawn {}\tin {got}\t{} | from there, {cost}",
            c.hash, c.part, c.needs
        );
    }
    // Her parts as nodes and her links as ways, so her side is a path
    // too: a direct link she drew may cost more than a way round.
    let keys: Vec<&str> = ours.keys().copied().collect();
    let node = |k: &str| keys.iter().position(|&x| x == k);
    let mut hers: BTreeMap<(usize, usize), BTreeSet<Needs>> = BTreeMap::new();
    for l in &drawn.links {
        if let (Some(a), Some(b)) = (node(&l.from), node(&l.to)) {
            hers.entry((a, b)).or_default().extend(ways_of(&l.needs));
        }
    }
    let (mut same, mut total) = (0, 0);
    println!("\nlinks: drawn (as a path) | ours");
    for l in &drawn.links {
        let (a, b) = (ours.get(l.from.as_str()), ours.get(l.to.as_str()));
        let (Some(&Some(a)), Some(&Some(b))) = (a, b) else {
            println!("{} -> {}\t{} | (a part has no spot)", l.from, l.to, l.needs);
            continue;
        };
        total += 1;
        let want = (node(&l.from).zip(node(&l.to)))
            .and_then(|(x, y)| reach_need(&hers, x, y))
            .unwrap_or_else(|| "none".to_owned());
        let got = match a == b {
            true => "one part".to_owned(),
            false => parts.path_need(a, b).unwrap_or_else(|| "none".to_owned()),
        };
        // Two drawn parts joined both ways by moves that need nothing
        // are one part here: the same as her `always`.
        if got == want || (got == "one part" && want == "always") {
            same += 1;
        }
        let guess = if l.guess { " (guess)" } else { "" };
        let path = match want == l.needs {
            true => String::new(),
            false => format!(" ({want})"),
        };
        println!(
            "{} -> {}\t{} {}{guess}{path} | {got}",
            l.from, l.to, l.via, l.needs
        );
    }
    println!("{same} of {total} links the same");
    Ok(())
}
