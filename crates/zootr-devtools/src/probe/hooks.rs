//! `zootr probe hooks`: a map's hookshot targets (derive from rooms, step
//! 6), each with the zone its pull lands in and the zones each weapon
//! reaches it from.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::or_dash;
use zootr_derive::map::hooks::hooks;
use zootr_derive::map::zones::Zone;
use zootr_game::known::MapName;

/// Prints each target: its name, hash and aim point, where it lands, then
/// each weapon's zones, each as its index, room and surface.
pub(super) fn hooks_of(romfs: &Romfs, game: &Path, map: &MapName) -> Result<()> {
    let (hooks, zones) = hooks(romfs, game, map)?;
    let zone = |z: usize| {
        let Zone { room, surface, .. } = &zones[z];
        format!("z{z} (room {}, {})", or_dash(*room), surface.name())
    };
    println!(
        "{map}: {} hookshot targets, {} zones",
        hooks.len(),
        zones.len()
    );
    for h in &hooks {
        let [x, y, z] = h.at.map(|v| v.round());
        let hash = h.hash.as_deref().unwrap_or("-");
        println!("\n{} {hash} at ({x}, {y}, {z})", h.name);
        println!("  lands: {}", h.lands.map_or("nowhere".to_owned(), zone));
        for r in &h.reach {
            let from: Vec<String> = r.zones.iter().map(|&z| zone(z)).collect();
            println!("  {} ({:.1} m): {}", r.weapon, r.range, from.join(", "));
        }
    }
    Ok(())
}
