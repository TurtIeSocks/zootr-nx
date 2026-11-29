//! The ways from one map into another, where they stand, so an area's
//! map can offer its neighbours.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::art::drawn;

/// How near two trigger boxes of one way out stand to be one entrance,
/// in m: a wide entrance is several boxes side by side.
const ONE_ENTRANCE: f32 = 40.0;

/// A way out of a map into another, where it stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Link {
    /// The map it stands in, and the map it leads to.
    pub map: String,
    pub to: String,
    /// x, y (up), z in m: the middle of its trigger boxes.
    pub at: [f32; 3],
}

/// Every way out of a map into another, an entrance's boxes once.
pub fn links(romfs: &Romfs) -> Result<Vec<Link>> {
    let mut boxes: BTreeMap<(String, String), Vec<[f32; 3]>> = BTreeMap::new();
    for (exit, at) in crate::world::placed_exits(romfs)? {
        let (map, to) = (drawn(&exit.from), drawn(&exit.to));
        if map != to {
            boxes.entry((map.into(), to.into())).or_default().push(at);
        }
    }
    Ok(boxes
        .into_iter()
        .flat_map(|((map, to), at)| {
            entrances(&at).into_iter().map(move |at| Link {
                map: map.clone(),
                to: to.clone(),
                at,
            })
        })
        .collect())
}

/// `boxes` gathered into entrances, each the middle of the boxes within
/// [`ONE_ENTRANCE`] of its first, in their order.
fn entrances(boxes: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let mut groups: Vec<Vec<[f32; 3]>> = Vec::new();
    for &b in boxes {
        let near = |g: &Vec<[f32; 3]>| {
            let f = g[0];
            (f[0] - b[0]).hypot(f[2] - b[2]) < ONE_ENTRANCE
        };
        match groups.iter_mut().find(|g| near(g)) {
            Some(g) => g.push(b),
            None => groups.push(vec![b]),
        }
    }
    groups
        .into_iter()
        .map(|g| {
            let n = g.len() as f32;
            let sum = g
                .iter()
                .fold([0.0; 3], |s, b| [s[0] + b[0], s[1] + b[1], s[2] + b[2]]);
            sum.map(|c| c / n)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entrances_boxes_are_one_and_another_entrance_its_own() {
        let boxes = [[0.0, 0.0, 0.0], [10.0, 2.0, 0.0], [500.0, 0.0, 0.0]];
        assert_eq!(entrances(&boxes), [[5.0, 1.0, 0.0], [500.0, 0.0, 0.0]]);
    }

    #[test]
    fn kokiri_forest_leads_to_the_field_and_the_woods() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::map;
        let links = links(&romfs).unwrap();
        let to = |m: &str| {
            let mut v: Vec<&str> = (links.iter())
                .filter(|l| l.map == m)
                .map(|l| l.to.as_str())
                .collect();
            v.dedup();
            v
        };
        let kf = to(&**map::KOKIRI_FOREST_CHILD);
        assert!(kf.contains(&&**map::HYRULE_FIELD_CHILD), "{kf:?}");
        assert!(kf.contains(&&**map::LOST_WOOD_CHILD), "{kf:?}");
    }
}
