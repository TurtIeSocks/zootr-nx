//! A map's rails, the paths moving floors and walkers follow, and the
//! placements that ride them.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{Byml, Romfs};

use crate::checks::{GYAML, actors, banc_files, hash_of, load_banc, str_field, vec3};
use crate::warp::map_of;

/// One rail: its points in order, and whether it closes into a loop.
#[derive(Clone, Debug, PartialEq)]
pub struct Rail {
    pub closed: bool,
    pub points: Vec<[f32; 3]>,
}

/// A placement that names a rail: what follows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Rider {
    pub hash: u64,
    pub name: String,
    pub rails: Vec<u64>,
}

/// Each rail of `rel`, a Banc file, with its hash when it has one.
pub fn rails_of(romfs: &Romfs, rel: &str) -> Result<Vec<(Option<u64>, Rail)>> {
    rails_from(&load_banc(romfs, rel)?.root)
}

pub(crate) fn rails_from(root: &Byml) -> Result<Vec<(Option<u64>, Rail)>> {
    let Some(Byml::Array(rails)) = root.as_map()?.get("Rails") else {
        return Ok(vec![]);
    };
    rails.iter().map(|r| Ok((hash_of(r), rail(r)?))).collect()
}

fn rail(rail: &Byml) -> Result<Rail> {
    let map = rail.as_map()?;
    let closed = (map.get("IsClosed").and_then(|b| b.as_bool().ok())).unwrap_or(false);
    let points = match map.get("Points") {
        Some(Byml::Array(points)) => points.iter().filter_map(|p| vec3(p, "Translate")).collect(),
        _ => vec![],
    };
    Ok(Rail { closed, points })
}

/// Every rail of `map`, by hash, and each placement there that names one.
pub fn rails_in(romfs: &Romfs, map: &str) -> Result<(HashMap<u64, Rail>, Vec<Rider>)> {
    let (mut rails, mut riders) = (HashMap::new(), vec![]);
    for rel in banc_files(romfs)?.iter().filter(|rel| map_of(rel) == map) {
        let doc = load_banc(romfs, rel)?;
        for (hash, r) in rails_from(&doc.root)? {
            rails.extend(hash.map(|h| (h, r)));
        }
        for a in actors(&doc.root)? {
            let Some(Byml::Array(named)) = a.as_map()?.get("Rails") else {
                continue;
            };
            let dst: Vec<u64> = (named.iter())
                .filter_map(|r| r.as_map().ok()?.get("Dst")?.as_int::<u64>().ok())
                .collect();
            if let (Some(hash), false) = (hash_of(a), dst.is_empty()) {
                let name = str_field(a, GYAML).unwrap_or_default().to_owned();
                riders.push(Rider {
                    hash,
                    name,
                    rails: dst,
                });
            }
        }
    }
    Ok((rails, riders))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::map;

    /// The Shadow Temple's Huge Pit lift rides a rail from the corridor at
    /// 73.2 m down to the hall at 63.1 m.
    #[test]
    fn a_lift_names_the_rail_it_rides() {
        let Some(romfs) = dev_dump() else { return };
        let (rails, riders) = rails_in(&romfs, map::SHADOW_TEMPLE).unwrap();
        let lift = (riders.iter().find(|r| r.hash == 13764789644293427132)).unwrap();
        let ys: Vec<f32> = rails[&lift.rails[0]].points.iter().map(|p| p[1]).collect();
        assert!(
            matches!(ys[..], [a, b] if (a - 73.2).abs() < 0.1 && (b - 63.1).abs() < 0.1),
            "{ys:?}"
        );
    }
}
