//! A map's rails, the paths moving floors and walkers follow, and the
//! placements that ride them.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;

use crate::banc::load_banc;
use crate::maps::docs_of;
use crate::placement::{GYAML, TRANSLATE, actors, dst, hash_of, str_field, vec3};

/// One rail: its points in order, and whether it closes into a loop.
#[derive(Clone, Debug, PartialEq)]
pub struct Rail {
    pub closed: bool,
    pub points: Vec<[f32; 3]>,
    /// Each point's Bézier controls, where it has them: the one on the
    /// way in from the point before (`Control0`) and the one on the way
    /// out to the next (`Control1`). Empty, or `None`, for a point the
    /// rail runs straight through.
    pub controls: Vec<[Option<[f32; 3]>; 2]>,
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

/// [`rails_of`], for the map `root`.
pub fn rails_from(root: &Byml) -> Result<Vec<(Option<u64>, Rail)>> {
    let Some(Byml::Array(rails)) = root.as_map()?.get("Rails") else {
        return Ok(vec![]);
    };
    rails.iter().map(|r| Ok((hash_of(r), rail(r)?))).collect()
}

fn rail(rail: &Byml) -> Result<Rail> {
    let map = rail.as_map()?;
    let closed = map.flag("IsClosed").unwrap_or(false);
    let (mut points, mut controls) = (vec![], vec![]);
    if let Some(Byml::Array(all)) = map.get("Points") {
        for p in all {
            let Some(at) = vec3(p, TRANSLATE) else {
                continue;
            };
            points.push(at);
            controls.push([vec3(p, "Control0"), vec3(p, "Control1")]);
        }
    }
    Ok(Rail {
        closed,
        points,
        controls,
    })
}

/// Every rail of `map`, by hash, and each placement there that names one.
pub fn rails_in(romfs: &Romfs, map: &str) -> Result<(HashMap<u64, Rail>, Vec<Rider>)> {
    let (mut rails, mut riders) = (HashMap::new(), vec![]);
    for doc in docs_of(romfs, map)? {
        let doc = doc?;
        for (hash, r) in rails_from(&doc.root)? {
            rails.extend(hash.map(|h| (h, r)));
        }
        for a in actors(&doc.root)? {
            let Some(Byml::Array(named)) = a.as_map()?.get("Rails") else {
                continue;
            };
            let dst: Vec<u64> = (named.iter()).filter_map(dst).collect();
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

    #[test]
    fn a_rail_keeps_its_points_in_order_and_passes_one_with_no_place() {
        let spot = |v: [f32; 3]| Byml::Array(v.map(Byml::Float).to_vec());
        let bent = [("Control1", spot([1.0; 3])), (TRANSLATE, spot([2.0; 3]))];
        let points = vec![
            Byml::from_iter([(TRANSLATE, spot([0.0; 3]))]),
            Byml::Map(Default::default()),
            Byml::from_iter(bent),
        ];
        let rail = Byml::from_iter([("Hash", Byml::U64(5)), ("Points", Byml::Array(points))]);
        let root = Byml::from_iter([("Rails", Byml::Array(vec![rail]))]);
        let read = Rail {
            closed: false,
            points: vec![[0.0; 3], [2.0; 3]],
            controls: vec![[None, None], [None, Some([1.0; 3])]],
        };
        assert_eq!(rails_from(&root).unwrap(), [(Some(5), read)]);
        assert!(
            rails_from(&Byml::Map(Default::default()))
                .unwrap()
                .is_empty()
        );
    }
}
