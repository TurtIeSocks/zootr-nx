//! A map's ladders and climb walls, as a route climbs them.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::checks::xyz;
use crate::nav::Level;

/// Prints each climb in `map`: its actor and placement, how high it rises
/// from its foot, and the floor at each end a route links, or why it has
/// no link. The floors are the clean slate's: the navmesh and the
/// collision floors. A link a wall stands over the top of says so, and
/// the clean slate drops it. Ends with how many are linked.
pub fn climbs(romfs: &Romfs, game: &Path, map: &str) -> Result<()> {
    let level = Level::of(romfs, game, map)?.with_floors(romfs, &[])?;
    let graph = level.graph();
    let mut linked = 0;
    for c in &level.climbs {
        let hash = c.hash.map_or("-".into(), |h| h.to_string());
        let rise = c.top[1] - c.foot[1];
        let ends = match graph.climb_ends(c) {
            Ok((foot, top)) => {
                linked += 1;
                let walled = match graph.climb_walled(foot.at, top.at) {
                    true => ", a wall over its top",
                    false => "",
                };
                format!(
                    "face {} at {} to face {} at {}{walled}",
                    foot.face,
                    xyz(foot.at),
                    top.face,
                    xyz(top.at)
                )
            }
            Err(why) => why.to_string(),
        };
        println!(
            "{} {hash} rises {rise:.1} from {}: {ends}",
            c.name,
            xyz(c.foot)
        );
    }
    println!("{linked} of {} linked", level.climbs.len());
    Ok(())
}
