//! A map's ladders and climb walls, as a route climbs them.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::or_dash;
use zootr_derive::nav::Level;
use zootr_game::checks::xyz;
use zootr_game::known::MapName;

/// Prints each climb in `map`: its actor and placement, how high it rises
/// from its foot, and the floor at each end a route links, or why it has
/// no link. Ends with how many are linked.
pub fn climbs(romfs: &Romfs, game: &Path, map: &MapName) -> Result<()> {
    let level = Level::of(romfs, game, map)?;
    let graph = level.graph();
    let mut linked = 0;
    for c in &level.climbs {
        let hash = or_dash(c.hash);
        let rise = c.top[1] - c.foot[1];
        let ends = match graph.climb_ends(c) {
            Ok((foot, top)) => {
                linked += 1;
                format!(
                    "face {} at {} to face {} at {}",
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
