//! `zootr probe joined`: a map's floor zones joined by Link's moves into
//! parts (the clean slate), the links between them by need, and how they
//! score against a folder's drawn files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::checks::xyz;
use crate::known::actor;
use crate::logic::benchmark::minimal;
use crate::logic::nothing::Set;
use crate::map::zone_links::{Drawn, Parts, ZoneLink, need, parts, placed_at, walked_zone};
use crate::map::zones::Zone;
use crate::nav::graph::{Cross, Snap};
use crate::nav::picture::{Picture, Rgb};
use crate::probe::meets::{self, Meets, Verdict, opens, path};
use crate::probe::water::print_route;
use crate::probe::zones::write_tsv;
use crate::warp::{Placement, placements_in};
use crate::world::Era;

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
    pub moves: Option<&'a Path>,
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
        moves,
    } = shown;
    let parts = parts(romfs, game, map, child)?;
    let drawn = drawn.map(|dir| Drawn::read(romfs, map, dir)).transpose()?;
    if let Some(out) = png {
        draw(&parts, drawn.as_ref(), near, out)?;
    }
    if let Some(out) = tsv {
        let placed = &parts.floor.level.placed;
        let named = |d: u64| placed.iter().find(|p| p.hash == Some(d));
        write_tsv(out, &parts.floor.zones, |z, zone| {
            let doorway = zone.doorway.map_or("-".to_owned(), |d| {
                let name = named(d).map_or("?", |p| p.name.as_str());
                format!("{d} {name}")
            });
            format!("{}\t{}\t{doorway}", parts.part[z], zone.bare)
        })?;
    }
    if let Some(out) = moves {
        // No part numbers: they change from build to build, zones don't.
        let line = |l: &ZoneLink| {
            let need = need(&BTreeSet::from([l.needs.clone()]));
            let (via, leave, land) = (l.via.word(), xyz(l.leave), xyz(l.land));
            format!("{}\t{}\t{via}\t{need}\t{leave}\t{land}\n", l.from, l.to)
        };
        std::fs::write(out, parts.links.iter().map(line).collect::<String>())?;
    }
    if let Some(p) = part {
        let crosses = |l: &&ZoneLink| (parts.part[l.from] == p) != (parts.part[l.to] == p);
        show_moves(&parts, parts.links.iter().filter(crosses));
        println!("\ninside:");
        let inside = |l: &&ZoneLink| parts.part[l.from] == p && parts.part[l.to] == p;
        show_moves(&parts, parts.links.iter().filter(inside));
        return Ok(());
    }
    if let (Some(to), Some(from)) = (near, from) {
        // The moves between the two spots' zones, then the walk the nav
        // graph plans, which fails where only the moves get there.
        match parts.zone(from).zip(parts.zone(to)) {
            Some((a, b)) => match parts.route(a, b) {
                Some(moves) => show_moves(&parts, moves.into_iter()),
                None => println!("no moves from z{a} to z{b}"),
            },
            None => println!("an end stands on no zone"),
        }
        println!();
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
    for (flag, takes) in &parts.states {
        let words = |t: &BTreeSet<String>| Vec::from_iter(t.iter().cloned()).join(" and ");
        let ways: Vec<String> = takes.iter().map(words).collect();
        println!("state {flag}: {}", ways.join(" | "));
    }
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
    match &drawn {
        Some(drawn) => score(romfs, map, &parts, drawn)?,
        None => blind(romfs, map, &parts)?,
    }
    Ok(())
}

/// With no drawing to score against: the map's ways in, then each check
/// [`crate::checks::all`] lists on it with its part and what the way
/// there takes from each way in, alike ways in told once.
fn blind(romfs: &Romfs, map: &str, parts: &Parts) -> Result<()> {
    let placed = placements_in(romfs, map)?;
    let start = |p: &&Placement| p.name == actor::START_POS.get();
    let mut arrived: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for p in placed.iter().filter(start) {
        let label = p.label.as_deref().unwrap_or("?");
        let part = parts.zone(p.pose.at).map(|z| parts.part[z]);
        match part.filter(|_| parts.starts.iter().any(|&z| Some(parts.part[z]) == part)) {
            Some(part) => arrived.entry(part).or_default().push(label),
            None => println!("no way in\t{label}\t{}", xyz(p.pose.at)),
        }
    }
    println!("\nways in:");
    for (part, labels) in &arrived {
        println!("p{part}\t{}", labels.join(", "));
    }
    let era = match parts.floor.level.child {
        true => Era::Child,
        false => Era::Adult,
    };
    let ways = Meets::new(era)?.between(parts);
    let at: BTreeMap<u64, [f32; 3]> = (placed.iter())
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect();
    println!("\nchecks: holder, item, where, its part, then what each way in takes");
    // A check in each of a map's copies is one check here.
    let mut told = BTreeSet::new();
    for c in crate::checks::all(romfs)? {
        let Some(&spot) = at.get(&c.hash).filter(|_| told.insert(c.hash)) else {
            continue;
        };
        let own = parts.zone(spot).map(|z| parts.part[z]);
        let mut takes: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for &from in arrived.keys() {
            let cost = match own {
                Some(own) if own == from => meets::text(&[Set::default()]),
                Some(own) => meets::text(&path(&ways, from, own)),
                None => "none".to_owned(),
            };
            takes.entry(cost).or_default().push(format!("p{from}"));
        }
        let takes: Vec<String> = (takes.iter())
            .map(|(cost, from)| format!("{cost} ({})", from.join(" ")))
            .collect();
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            c.hash,
            c.holder,
            c.item,
            xyz(spot),
            own.map_or("none".to_owned(), |p| format!("p{p}")),
            takes.join(" | "),
        );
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
    let span = |v: Vec<f32>| {
        let (low, high) = (
            v.iter().copied().fold(f32::MAX, f32::min),
            v.iter().copied().fold(f32::MIN, f32::max),
        );
        format!("{low:.2} to {high:.2}")
    };
    let level = &parts.floor.level;
    println!("\nlens holes and fake walls within 10 m:");
    for (kind, fakes) in [("hole", &level.holes), ("fake wall", &level.fake_walls)] {
        for w in (fakes.iter()).filter(|w| w.corners.iter().any(|c| flat([c[0], 0.0, c[1]]) < 10.0))
        {
            println!(
                "{kind} {}\tx {}\tz {}\ty {:.2}",
                w.hash.map_or("-".to_owned(), |h| h.to_string()),
                span(w.corners.iter().map(|c| c[0]).collect()),
                span(w.corners.iter().map(|c| c[1]).collect()),
                w.surface
            );
        }
    }
    println!("\nsolids within 3 m:");
    for s in (level.solids.iter()).filter(|s| s.touches([at[0], at[2]], 3.0)) {
        let (xs, zs) = (s.ring.iter().map(|p| p[0]), s.ring.iter().map(|p| p[1]));
        println!(
            "{} {}\tx {}\tz {}\ty {:.2} to {:.2}",
            s.hash.map_or("-".to_owned(), |h| h.to_string()),
            s.name,
            span(xs.collect()),
            span(zs.collect()),
            s.low,
            s.high
        );
    }
    // The graph's own links there, before any zone: a door's, a seam's.
    println!("\nthe graph's links within 3 m:");
    for (from, arcs) in graph.arcs.iter().enumerate() {
        for arc in arcs {
            let Cross::Link {
                via,
                from: a,
                to: b,
            } = arc.cross
            else {
                continue;
            };
            if flat(a) < 3.0 || flat(b) < 3.0 {
                let (f, t) = (zone(from), zone(arc.to));
                println!(
                    "f{from} {f} -> f{} {t}\t{via:?}\t{} to {}",
                    arc.to,
                    xyz(a),
                    xyz(b)
                );
            }
        }
    }
    // Each level jump there, what refuses it and whether floor carries
    // him over it (a walk), to the centimetre.
    println!("\nlevel jumps within 3 m:");
    let jump = crate::nav::limits::limits().level_jump_of(parts.floor.level.child);
    let cm = |p: [f32; 3]| format!("{:.2},{:.2},{:.2}", p[0], p[1], p[2]);
    for h in graph.gaps_to(jump) {
        if flat(h.leave) < 3.0 || flat(h.land) < 3.0 {
            let risen = graph.risen(h.leave, h.land);
            let walled = graph.jump_walled(h.leave, h.land);
            let stepped = graph.stepped(h.leave, h.land);
            let (f, t) = (zone(h.from), zone(h.to));
            let (a, b) = (cm(h.leave), cm(h.land));
            println!(
                "f{} {f} -> f{} {t}\trisen {risen}\twalled {walled}\tstepped {stepped}\t{a} to {b}",
                h.from, h.to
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
    let era = if parts.floor.level.child {
        Era::Child
    } else {
        Era::Adult
    };
    let meets = Meets::new(era)?;
    let ways = meets.between(parts);
    let own_part = |hash: u64| {
        let at = placed.get(&hash)?;
        parts.zone(*at).map(|z| parts.part[z])
    };
    let (mut right, mut wrong) = (0, vec![]);
    // A check in a part of its own counts when the way there from her
    // part takes the items her need does (the Fire Keese chest past the
    // room's holes: the Lens).
    let mut reached = 0;
    for c in &drawn.checks {
        let got = check_part(c.hash);
        let want = ours.get(c.part.as_str()).copied().flatten();
        if want.is_some_and(|w| got.contains(&w)) {
            right += 1;
            continue;
        }
        let way = (want.zip(own_part(c.hash))).map(|(w, own)| path(&ways, w, own));
        if way
            .as_ref()
            .is_some_and(|w| Verdict::of(&minimal(meets.of(&c.needs)), w) == Verdict::Same)
        {
            reached += 1;
            continue;
        }
        let cost = way.map_or("none".to_owned(), |w| meets::text(&w));
        wrong.push((c, got, cost));
    }
    println!(
        "\nchecks: {right} of {} in their drawn part, {reached} more reached from it with her need",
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
    let mut hers: BTreeMap<(usize, usize), Vec<Set>> = BTreeMap::new();
    for l in &drawn.links {
        if let (Some(a), Some(b)) = (node(&l.from), node(&l.to)) {
            hers.entry((a, b)).or_default().extend(meets.of(&l.needs));
        }
    }
    for sets in hers.values_mut() {
        *sets = minimal(std::mem::take(sets));
    }
    // Her ways back out are guesses she hopes derive gives: kept apart.
    let mut tally: BTreeMap<(bool, Verdict), usize> = BTreeMap::new();
    println!("\nlinks: drawn (as a path) | ours, by the items each takes");
    for l in &drawn.links {
        let (a, b) = (ours.get(l.from.as_str()), ours.get(l.to.as_str()));
        let (Some(&Some(a)), Some(&Some(b))) = (a, b) else {
            println!("{} -> {}\t{} | (a part has no spot)", l.from, l.to, l.needs);
            continue;
        };
        let want = (node(&l.from).zip(node(&l.to))).map_or(vec![], |(x, y)| path(&hers, x, y));
        let got = match a == b {
            true => vec![Set::default()],
            false => path(&ways, a, b),
        };
        let verdict = Verdict::of(&want, &got);
        *tally.entry((l.guess, verdict)).or_default() += 1;
        let guess = if l.guess { " (guess)" } else { "" };
        let one = if a == b { " (one part)" } else { "" };
        println!(
            "{} {} -> {}\t{} {}{guess}\n    hers {} | ours {}{one}",
            verdict.word(),
            l.from,
            l.to,
            l.via,
            l.needs,
            meets::text(&want),
            meets::text(&got),
        );
    }
    for guess in [false, true] {
        let counts: Vec<String> = (tally.iter())
            .filter(|((g, _), _)| *g == guess)
            .map(|((_, v), n)| format!("{n} {}", v.word()))
            .collect();
        let kind = if guess { "guessed" } else { "drawn" };
        println!("{kind} links: {}", counts.join(", "));
    }
    // What a seed's logic reads: each drawn part from each way in, by
    // her links and by ours, whatever a way back out says on its own.
    let arrived: BTreeSet<usize> = parts.starts.iter().map(|&z| parts.part[z]).collect();
    let spotted = || ours.iter().filter_map(|(k, p)| Some((*k, (*p)?)));
    let mut tally: BTreeMap<Verdict, usize> = BTreeMap::new();
    println!("\nfrom each way in: hers | ours");
    for (from, start) in spotted().filter(|(_, p)| arrived.contains(p)) {
        for (to, p) in spotted().filter(|(_, p)| *p != start) {
            let (Some(x), Some(y)) = (node(from), node(to)) else {
                continue;
            };
            let (want, got) = (path(&hers, x, y), path(&ways, start, p));
            let her_way = |have: &Set| opens(&hers, x, y, have);
            let our_way = |have: &Set| opens(&ways, start, p, have);
            let verdict = Verdict::along(&want, &got, [&her_way, &our_way]);
            *tally.entry(verdict).or_default() += 1;
            println!(
                "{} {from} to {to}\n    hers {} | ours {}",
                verdict.word(),
                meets::text(&want),
                meets::text(&got),
            );
        }
    }
    let counts: Vec<String> = (tally.iter())
        .map(|(v, n)| format!("{n} {}", v.word()))
        .collect();
    println!("from each way in: {}", counts.join(", "));
    Ok(())
}
