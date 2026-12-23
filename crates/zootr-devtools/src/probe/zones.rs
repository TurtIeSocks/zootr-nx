//! `zootr probe zones`: a map's floor zones (derive from rooms, step 3),
//! counted by room and surface, then each small one.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_derive::map::zones::{Surface, zones};
use zootr_game::checks::xyz;

/// Prints how many zones each room holds of each surface and their area,
/// then every zone under the small size, where it lies.
pub(super) fn zones_of(romfs: &Romfs, game: &Path, map: &str) -> Result<()> {
    let zones = zones(romfs, game, map)?;
    let room = |r: Option<u32>| r.map_or("-".to_owned(), |r| r.to_string());
    let mut counts: BTreeMap<(Option<u32>, Surface), (usize, f32)> = BTreeMap::new();
    for z in &zones {
        let c = counts.entry((z.room, z.surface)).or_default();
        c.0 += 1;
        c.1 += z.area;
    }
    println!("{map}: {} zones", zones.len());
    println!("room\tsurface\tzones\tm2");
    for ((r, s), (n, area)) in &counts {
        println!("{}\t{}\t{n}\t{area:.1}", room(*r), s.name());
    }
    let small: Vec<_> = zones.iter().filter(|z| z.small).collect();
    println!("\n{} small (under 1 m2):", small.len());
    for z in small {
        println!(
            "  room {}\t{}\t{:.2} m2\tat {}",
            room(z.room),
            z.surface.name(),
            z.area,
            xyz(z.label)
        );
    }
    Ok(())
}
