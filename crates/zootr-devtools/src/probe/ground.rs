//! A map's ground: its floors at a spot, or what it's made of.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_formats::par_map;
use ounce_formats::vec3::bounds;
use ounce_romfs::Romfs;
use zootr_derive::map::ground::{Floor, Ground, Indoors, Kind, Mesh, Skins};
use zootr_derive::nav::water::float;
use zootr_game::known::MapName;
use zootr_game::placed::Map;
use zootr_game::world::{Presence, shown};

/// Prints the floors at each spot in `at`, the highest first, with how deep
/// each lies in water. With no spot, how many pieces and triangles the map's
/// ground is.
pub fn ground(romfs: &Romfs, map: &MapName, at: &[[f32; 2]]) -> Result<()> {
    let ground = Ground::of(romfs, map, None)?;
    if at.is_empty() {
        for (what, kind) in [
            ("terrain", Kind::Terrain),
            ("pieces", Kind::Placed),
            ("invisible walls", Kind::Unseen),
        ] {
            println!("{}", counted(what, kind, &ground.mesh));
        }
        println!("waters: {}", ground.waters.len());
        flagged(&ground);
        indoors(romfs, map, &ground)?;
        skins(romfs, map, &ground)?;
    }
    for &[x, z] in at {
        println!("{x}, {z}:");
        let floors = ground.floors(x, z);
        if floors.is_empty() {
            println!("  no floor");
        }
        for f in &floors {
            println!("  {}", said(f));
        }
    }
    Ok(())
}

/// Prints how much of the ground has a model to look like, and what those
/// hold.
fn skins(romfs: &Romfs, map: &MapName, ground: &Ground) -> Result<()> {
    let skins = Skins::of(romfs, map, None, ground)?;
    let mut bare: BTreeMap<&str, usize> = BTreeMap::new();
    for (p, skin) in ground.mesh.pieces.iter().zip(&skins.pieces) {
        if p.kind != Kind::Unseen && skin.is_none() {
            *bare.entry(&p.name).or_default() += p.triangles.len();
        }
    }
    println!(
        "models: {} triangles, {} pictures, and none for {} names Link sees",
        skins.corners.len(),
        skins.paints.iter().max().map_or(0, |last| last + 1),
        bare.len(),
    );
    bare.iter()
        .for_each(|(name, triangles)| println!("  {name}: {triangles} triangles"));
    Ok(())
}

/// How near a floor a thing stands on it, in m.
const ON: f32 = 0.5;

/// Prints how much of a dungeon's ground is in its rooms, and the things
/// placed on the rest.
fn indoors(romfs: &Romfs, map: &MapName, ground: &Ground) -> Result<()> {
    let Some(rooms) = Indoors::of(romfs, &Map::open(romfs, map)?)? else {
        return Ok(());
    };
    let mesh = &ground.mesh;
    let all = mesh.corners.len();
    let kept: Vec<bool> = par_map(&(0..all).collect::<Vec<_>>(), |&i| {
        rooms.keeps(&mesh.triangle(i))
    });
    println!(
        "in its rooms: {} of {all} triangles",
        kept.iter().filter(|k| **k).count()
    );
    let (mut stood, mut lost) = (0, vec![]);
    for p in Map::open(romfs, map)?.placements() {
        let [x, y, z] = p.pose.at;
        let mut under = (mesh.column(x, z).into_iter())
            .filter(|(h, _, by)| by.ridable && (h - y).abs() < ON)
            .peekable();
        if under.peek().is_some() {
            stood += 1;
            if !under.any(|(_, i, _)| kept[i]) {
                lost.push(format!("  {} at {x:.0}, {y:.1}, {z:.0}", p.name));
            }
        }
    }
    println!("things that lose their floor: {} of {stood}", lost.len());
    lost.sort();
    lost.iter().for_each(|l| println!("{l}"));
    Ok(())
}

/// Prints what each flag shows: its pieces of ground and its waters, each
/// from how low to how high it goes and where its middle is. Then the waters
/// that are always there.
fn flagged(ground: &Ground) {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in &ground.mesh.pieces {
        if p.presence.is_some() {
            let points = (p.triangles.clone()).flat_map(|i| ground.mesh.triangle(i));
            by.entry(shown(p.presence.as_ref()))
                .or_default()
                .push(format!("{} {}", p.name, lying(points)));
        }
    }
    for w in &ground.waters {
        let points = w.triangles.iter().flatten().copied();
        let line = format!("water {} {}, {:.1} m deep", w.name, lying(points), w.deep);
        by.entry(shown(w.presence.as_ref())).or_default().push(line);
    }
    for (flag, things) in by {
        println!("{flag}:");
        for thing in things {
            println!("  {thing}");
        }
    }
}

/// Where `points` lie: how high, and their middle.
fn lying(points: impl Iterator<Item = [f32; 3]>) -> String {
    let (lo, hi) = bounds(points);
    let middle = |k: usize| f32::midpoint(lo[k], hi[k]);
    format!(
        "{:.1} to {:.1} m at {:.0}, {:.0} ({:.0} by {:.0})",
        lo[1],
        hi[1],
        middle(0),
        middle(2),
        hi[0] - lo[0],
        hi[2] - lo[2]
    )
}

/// How many pieces of `kind` there are, their triangles, and how many of
/// them a flag shows.
fn counted(what: &str, kind: Kind, mesh: &Mesh) -> String {
    let all = || mesh.pieces.iter().filter(|p| p.kind == kind);
    let triangles: usize = all().map(|p| p.triangles.len()).sum();
    let flagged = all().filter(|p| p.presence.is_some()).count();
    format!(
        "{what}: {}, {triangles} triangles, {flagged} shown by a flag",
        all().count()
    )
}

/// A floor as a line: its height, slope, mesh and flag, then each water
/// over it and who swims there.
fn said(f: &Floor) -> String {
    let mut line = format!(
        "{:.1} m, {:.0} degrees, {}{}",
        f.y,
        f.slope,
        f.mesh,
        given(&f.presence)
    );
    for w in &f.waters {
        let who = match (w.deep >= float(true), w.deep >= float(false)) {
            (_, true) => "both swim",
            (true, false) => "a child swims",
            (false, false) => "both wade",
        };
        line += &format!("; {:.1} m of water ({who}){}", w.deep, given(&w.presence));
    }
    line
}

/// The flag something is shown by, none for what's always there.
fn given(presence: &Option<Presence>) -> String {
    presence
        .as_ref()
        .map_or(String::new(), |p| format!(" if {p}"))
}
