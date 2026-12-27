//! A map's ground: its floors at a spot, or what it's made of.

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_derive::map::ground::{Floor, Ground};
use zootr_derive::nav::mesh::Wall;
use zootr_derive::nav::terrain;
use zootr_derive::nav::water::float;
use zootr_game::known::MapName;
use zootr_game::world::Presence;

/// Prints the floors at each spot in `at`, the highest first, with how deep
/// each lies in water. With no spot, how many pieces and triangles the map's
/// ground is.
pub fn ground(romfs: &Romfs, map: &MapName, at: &[[f32; 2]]) -> Result<()> {
    let ground = Ground::of(romfs, map)?;
    if at.is_empty() {
        let (land, pieces): (Vec<&Wall>, Vec<&Wall>) =
            (ground.solid.iter()).partition(|w| w.name.ends_with(terrain::SUFFIX));
        println!("{}", counted("terrain", &land));
        println!("{}", counted("pieces", &pieces));
        println!(
            "{}",
            counted("invisible walls", &ground.unseen.iter().collect::<Vec<_>>())
        );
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

/// How many of `walls` there are, their triangles, and how many of them a
/// flag shows.
fn counted(what: &str, walls: &[&Wall]) -> String {
    let triangles: usize = walls.iter().map(|w| w.triangles.len()).sum();
    let flagged = walls.iter().filter(|w| w.presence.is_some()).count();
    format!(
        "{what}: {}, {triangles} triangles, {flagged} shown by a flag",
        walls.len()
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
