//! What a map's placements link to. The lights on a barred door count the
//! enemies the door links, and bar it until none is left. A scene finds
//! those it calls the same way, and one of a pair its partner.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{Byml, BymlMap};

use crate::checks::{self, hash_of};

pub(crate) const LINKS: &str = "Links";
pub(crate) const DST: &str = "Dst";
pub(crate) const SRC: &str = "Src";

/// The placement `link` names at its end `key`.
pub(crate) fn end(link: &Byml, key: &str) -> Option<u64> {
    link.as_map().ok()?.get(key)?.as_int().ok()
}

/// Link each twin in `twins`, by its enemy's hash, wherever `root`, a map's
/// doc, links its enemy, and have its own links start at it. Only one of the
/// two ever stands, so what counts them counts one.
pub fn share(root: &mut Byml, twins: &HashMap<u64, u64>) -> Result<()> {
    if twins.is_empty() {
        return Ok(());
    }
    let own: Vec<u64> = twins.values().copied().collect();
    for actor in checks::actors_mut(root)? {
        let hash = hash_of(actor);
        let Some(Byml::Array(links)) = actor.as_mut_map()?.get_mut(LINKS) else {
            continue;
        };
        if let Some(hash) = hash.filter(|h| own.contains(h)) {
            for link in links.iter_mut() {
                link.as_mut_map()?.insert(SRC.into(), Byml::U64(hash));
            }
        }
        let to_twin = |link: &Byml| {
            let twin = twins.get(&end(link, DST)?)?;
            let mut link: BymlMap = link.as_map().ok()?.clone();
            link.insert(DST.into(), Byml::U64(*twin));
            Some(Byml::Map(link))
        };
        let more: Vec<Byml> = links.iter().filter_map(to_twin).collect();
        links.extend(more);
    }
    Ok(())
}
