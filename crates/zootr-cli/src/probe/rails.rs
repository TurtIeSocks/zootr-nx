//! A map's rails: the paths moving floors and walkers follow.

use anyhow::Result;
use ounce_formats::Romfs;

use crate::checks::{banc_files, xyz};
use crate::warp::map_of;

/// Each rail of `map` (or only `hash`): its hash, whether it closes, and
/// its points in order.
pub fn rails(romfs: &Romfs, map: &str, hash: Option<u64>) -> Result<()> {
    for rel in banc_files(romfs)?.iter().filter(|rel| map_of(rel) == map) {
        for (h, rail) in crate::rails::rails_of(romfs, rel)? {
            if hash.is_some() && h != hash {
                continue;
            }
            let points: Vec<String> = rail.points.iter().copied().map(xyz).collect();
            println!(
                "{rel} {} closed={} [{}]",
                h.map_or("-".into(), |h| h.to_string()),
                rail.closed,
                points.join(" ; ")
            );
        }
    }
    Ok(())
}
