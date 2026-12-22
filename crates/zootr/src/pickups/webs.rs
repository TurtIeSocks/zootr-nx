//! A Gold Skulltula's web goes once its drop is taken. The game's module
//! deletes the web when its Skulltula reads dead, but one standing until
//! picked ([`crate::picked`]) is kept away by its Presence from the next
//! load on, and reads as nothing at all: its web came back with nothing on
//! it, as if the Skulltula had failed to show.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::groups::{REFERENCES, reference};
use super::nodes::PATH;
use crate::checks::{self, GYAML, hash_of, str_field};
use crate::known::{actor, field};
use crate::picked;

/// Takes each web in `root`, a map's doc, out once the Skulltula of
/// `skulltulas` on it is picked. How many it found.
pub fn clear(root: &mut Byml, skulltulas: &HashSet<u64>) -> Result<usize> {
    let of = by_web(root, skulltulas)?;
    for actor in checks::actors_mut(root)? {
        if let Some(skulltula) = hash_of(actor).and_then(|h| of.get(&h)) {
            // A module's group names it, so eagerly.
            checks::gate_eager(actor, &picked::got(*skulltula), true)
                .with_context(|| format!("Skulltula {skulltula}'s web"))?;
        }
    }
    Ok(of.len())
}

/// The Skulltula on each web, by the web's hash: the two one module runs,
/// so one `AiGroup` names both by paths through the same modules.
fn by_web(root: &Byml, skulltulas: &HashSet<u64>) -> Result<HashMap<u64, u64>> {
    let webs: HashSet<u64> = (checks::actors(root)?.iter())
        .filter(|a| str_field(a, GYAML) == Some(actor::LAND_SKULLTULA_GOLD_SPIDER_WEB_A_01.get()))
        .filter_map(hash_of)
        .collect();
    let mut of = HashMap::new();
    let Some(Byml::Array(groups)) = root.as_map()?.get(field::AI_GROUPS.get()) else {
        return Ok(of);
    };
    for group in groups {
        let Some(Byml::Array(refs)) = group.as_map()?.get(REFERENCES) else {
            continue;
        };
        let named = |hashes: &HashSet<u64>| -> Vec<(&str, u64)> {
            let own = |r| reference(r).filter(|h| hashes.contains(h));
            (refs.iter())
                .filter_map(|r| Some((module(r)?, own(r)?)))
                .collect()
        };
        for (at, skulltula) in named(skulltulas) {
            let on = named(&webs).into_iter().filter(|(web, _)| *web == at);
            of.extend(on.map(|(_, web)| (web, skulltula)));
        }
    }
    Ok(of)
}

/// The path of the module that runs reference `r`'s actor, empty for the
/// group's own.
fn module(r: &Byml) -> Option<&str> {
    let path = r.as_map().ok()?.get(PATH)?.as_string().ok()?;
    Some(path.rsplit_once('/').map_or("", |(module, _)| module))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    /// Every web in the maps, 91, is some Gold Skulltula's: the 90 a module
    /// makes, less the 7 in trees and 4 in crates. A few stand on both ages'
    /// maps, each with a web of its own.
    #[test]
    fn each_web_goes_with_its_skulltula() {
        let Some(romfs) = dev_dump() else { return };
        let checks = super::super::SKULLTULAS.checks(&romfs).unwrap();
        let skulltulas: HashSet<u64> = checks.iter().map(|c| c.hash).collect();
        let files: HashSet<&str> = checks.iter().map(|c| c.file.as_str()).collect();
        let (mut found, mut on) = (0, HashSet::new());
        for file in files {
            let mut root = checks::load_banc(&romfs, file).unwrap().root;
            let of = by_web(&root, &skulltulas).unwrap();
            on.extend(of.values().copied());
            found += clear(&mut root, &skulltulas).unwrap();
            for actor in checks::actors(&root).unwrap() {
                let Some(skulltula) = hash_of(actor).and_then(|h| of.get(&h)) else {
                    continue;
                };
                let presence = actor.as_map().unwrap()["Presence"].as_map().unwrap();
                let read = |key: &str| presence[key].as_bool().unwrap();
                let flag = presence[field::FLAG_NAME.get()].as_string().unwrap();
                assert_eq!(flag.as_str(), picked::got(*skulltula));
                assert!(read(field::IS_NEGATION.get()));
                assert!(!read(field::IS_CHECK_LAZY.get()));
            }
        }
        assert_eq!((found, on.len()), (91, 79));
    }
}
