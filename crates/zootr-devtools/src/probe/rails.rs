//! A map's rails: the paths moving floors and walkers follow.

use anyhow::{Result, ensure};
use ounce_romfs::Romfs;

use zootr_game::checks::xyz;

/// Each rail of `map` (or only `hash`): its hash, whether it closes, and
/// its points in order.
pub fn rails(romfs: &Romfs, map: &str, hash: Option<u64>) -> Result<()> {
    let mut found = false;
    for rel in super::map_files(romfs, map)? {
        for (h, rail) in zootr_game::rails::rails_of(romfs, &rel)? {
            if hash.is_some() && h != hash {
                continue;
            }
            found = true;
            let points: Vec<String> = rail.points.iter().copied().map(xyz).collect();
            println!(
                "{rel} {} closed={} [{}]",
                h.map_or("-".into(), |h| h.to_string()),
                rail.closed,
                points.join(" ; ")
            );
        }
    }
    if !found {
        ensure!(
            hash.is_none(),
            "{map} has no rail {}",
            hash.unwrap_or_default()
        );
        eprintln!("{map} has no rails");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_or_rail_that_matches_nothing_is_refused() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        assert!(rails(&romfs, "FakeMap", None).is_err());
        let map = zootr_game::known::map::INSIDE_THE_DEKU_TREE.get();
        assert!(rails(&romfs, map, Some(1)).is_err());
        assert!(rails(&romfs, map, None).is_ok());
    }
}
