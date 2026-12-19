//! `zootr probe zones`: a map's floor zones (derive from rooms, step 3),
//! counted by room and surface, then each small one.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::checks::xyz;
use crate::map::zones::{Surface, Zone, ask, zones};

/// Writes `zones` to `out`, one a line: its index, surface, lowest and
/// highest height and rings (`x,z;x,z|x,z;...`), then `more`'s columns.
pub(super) fn write_tsv(
    out: &Path,
    zones: &[Zone],
    more: impl Fn(usize, &Zone) -> String,
) -> Result<()> {
    let ring = |r: &Vec<[f32; 2]>| {
        let points: Vec<String> = r.iter().map(|[x, z]| format!("{x:.2},{z:.2}")).collect();
        points.join(";")
    };
    let lines: Vec<String> = (zones.iter().enumerate())
        .map(|(i, z)| {
            let rings: Vec<String> = z.rings.iter().map(ring).collect();
            let more = match more(i, z) {
                m if m.is_empty() => m,
                m => format!("\t{m}"),
            };
            format!(
                "{i}\t{}\t{:.2}\t{:.2}\t{}{more}",
                z.surface.name(),
                z.heights[0],
                z.heights[1],
                rings.join("|")
            )
        })
        .collect();
    std::fs::write(out, lines.join("\n") + "\n")?;
    Ok(())
}

/// Prints how many zones each room holds of each surface and their area,
/// then every zone under the small size, where it lies. With `tsv`, also
/// writes every zone's outline there.
pub(super) fn zones_of(romfs: &Romfs, game: &Path, map: &str, tsv: Option<&Path>) -> Result<()> {
    let zones = zones(romfs, game, map)?;
    if let Some(out) = tsv {
        write_tsv(out, &zones, |_, _| String::new())?;
    }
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

/// Prints what the zone builder reads at the point `at` (`X,Y,Z`).
pub(super) fn ask_at(romfs: &Romfs, game: &Path, map: &str, at: &str) -> Result<()> {
    let p: Vec<f32> = at.split(',').map(str::parse).collect::<Result<_, _>>()?;
    let [x, y, z] = p[..] else {
        anyhow::bail!("--at takes X,Y,Z");
    };
    let asked = ask(romfs, game, map, [x, y, z])?;
    let art = match asked.art {
        None => "none on this map",
        Some(true) => "painted",
        Some(false) => "bare",
    };
    println!("{map} at {at}");
    println!(
        "art\t{art}\nroom plan\t{}\nlens hole\t{}",
        asked.planned, asked.hole
    );
    let surface = asked.surface.map_or("none: no zone", Surface::name);
    let surface = match asked.art == Some(false) && !asked.planned {
        true => format!("{surface} (bare: only the clean slate's floor keeps it)"),
        false => surface.to_owned(),
    };
    println!("surface\t{surface}");
    Ok(())
}
