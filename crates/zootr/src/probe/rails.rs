//! A map's rails: the paths moving floors and walkers follow.

use anyhow::Result;
use ounce_formats::{Byml, Romfs};

use crate::checks::{banc_files, hash_of, load_banc, vec3, xyz};
use crate::warp::map_of;

/// Each rail of `map` (or only `hash`): its hash, whether it closes, and
/// its points in order.
pub fn rails(romfs: &Romfs, map: &str, hash: Option<u64>) -> Result<()> {
    for rel in banc_files(romfs)?.iter().filter(|rel| map_of(rel) == map) {
        let doc = load_banc(romfs, rel)?;
        let Some(Byml::Array(rails)) = doc.root.as_map()?.get("Rails") else {
            continue;
        };
        for rail in rails
            .iter()
            .filter(|r| hash.is_none() || hash_of(r) == hash)
        {
            let map = rail.as_map()?;
            let closed = map
                .get("IsClosed")
                .and_then(|b| b.as_bool().ok())
                .unwrap_or(false);
            let points: Vec<String> = match map.get("Points") {
                Some(Byml::Array(points)) => points
                    .iter()
                    .filter_map(|p| vec3(p, "Translate"))
                    .map(xyz)
                    .collect(),
                _ => vec![],
            };
            let keys: Vec<&str> = map.keys().map(|k| k.as_str()).collect();
            println!(
                "{rel} {} closed={closed} [{}] keys={keys:?}",
                hash_of(rail).map_or("-".into(), |h| h.to_string()),
                points.join(" ; ")
            );
        }
    }
    Ok(())
}
