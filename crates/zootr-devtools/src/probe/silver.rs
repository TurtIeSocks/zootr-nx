//! `probe silver`: the silver rupee puzzles' spots as `[[check]]` entries
//! that name them, to paste into their place's `checks.toml`.

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use zootr_edits::silver::{MAPS, PUZZLES, linked, spot_hash, static_banc};
use zootr_game::checks::{TRANSLATE, actors, hash_of, load_banc, vec3};
use zootr_logic::check_names::prefixes;
use zootr_logic::entrances::shared_area;

/// Prints each puzzle's five spots, by their check's hash (the copy's, not
/// the rupee's), numbered west to east, then south to north.
pub(super) fn names(romfs: &Romfs) -> Result<()> {
    for (map, ..) in &MAPS {
        let area = zootr_ids::areas::area(&shared_area(map))?;
        let prefix = prefixes(area).with_context(|| format!("no prefix for {area}"))?[0];
        let doc = load_banc(romfs, &static_banc(map))?;
        let list = actors(&doc.root)?;
        let at = |hash: u64| {
            let actor = list.iter().find(|a| hash_of(a) == Some(hash));
            actor
                .and_then(|a| vec3(a, TRANSLATE))
                .context("a rupee isn't placed")
        };
        let linked = linked(list)?;
        println!("\n# {area}");
        for (i, puzzle) in PUZZLES.iter().enumerate() {
            let mut spots = (linked.iter().filter(|(nn, ..)| *nn == i + 1))
                .map(|&(.., hash)| Ok((at(hash)?, hash)))
                .collect::<Result<Vec<_>>>()?;
            if spots.is_empty() {
                continue;
            }
            // West to east is x rising, south to north z falling.
            spots.sort_by(|(a, _), (b, _)| a[0].total_cmp(&b[0]).then(b[2].total_cmp(&a[2])));
            println!("\n# {} (silver:{})", puzzle.name, puzzle.slug);
            for (n, ([x, y, z], hash)) in (1..).zip(spots) {
                let name = format!("{prefix} {} Silver Rupee {n}", puzzle.name);
                println!("# rupee {hash} at {x:.1} {y:.1} {z:.1}");
                println!("[[check]]\nhash = {}\nname = {name:?}", spot_hash(hash));
            }
        }
    }
    Ok(())
}
