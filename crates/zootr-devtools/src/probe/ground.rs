//! A map's ground: its floors at a spot, or what it's made of.

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_derive::map::ground::{Floor, Ground, Kind, Mesh};
use zootr_derive::nav::water::float;
use zootr_game::known::MapName;
use zootr_game::world::Presence;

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
