//! The points Link arrives at, listed by map.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::Romfs;

use crate::placement::vec3;

/// The list. `AoC1/` holds a second, for a Master Quest add-on: this one's
/// maps and points with twelve dungeons more. No seed changes that one.
pub const FILE: &str = "Banc/BancBasedResource/StartPos.byml.zs";
/// An arrival point's keys for where Link stands and which way he faces.
pub const TRANS: &str = "Trans";
pub const ROT: &str = "Rot";

/// Where one puts Link, and how he's turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    pub at: [f32; 3],
    pub rotate: [f32; 3],
}

/// Every arrival point, by map, then by name.
pub fn arrivals(romfs: &Romfs) -> Result<BTreeMap<String, BTreeMap<String, Arrival>>> {
    let doc = BymlDoc::parse(&romfs.read(FILE)?).with_context(|| format!("parsing {FILE}"))?;
    arrivals_from(&doc.root)
}

/// [`arrivals`], for the list `root`.
pub fn arrivals_from(root: &Byml) -> Result<BTreeMap<String, BTreeMap<String, Arrival>>> {
    let mut maps = BTreeMap::new();
    for (map, points) in root.as_map()? {
        let mut by_name = BTreeMap::new();
        for (name, point) in points.as_map()? {
            let at = vec3(point, TRANS).with_context(|| format!("{map}/{name} has no place"))?;
            let rotate = vec3(point, ROT).unwrap_or_default();
            by_name.insert(name.to_string(), Arrival { at, rotate });
        }
        maps.insert(map.to_string(), by_name);
    }
    Ok(maps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_read_under_its_map_and_one_with_no_place_is_an_error() {
        let spot = |v: [f32; 3]| Byml::Array(v.map(Byml::Float).to_vec());
        let list = |point: Byml| {
            let points = Byml::from_iter([("Door", point)]);
            Byml::from_iter([("FakeHill", points)])
        };
        let read = arrivals_from(&list(Byml::from_iter([(TRANS, spot([1.0, 2.0, 3.0]))])));
        let want = Arrival {
            at: [1.0, 2.0, 3.0],
            rotate: [0.0; 3],
        };
        assert_eq!(read.unwrap()["FakeHill"]["Door"], want);
        let error = arrivals_from(&list(Byml::from_iter([(ROT, spot([0.0; 3]))])));
        assert!(error.unwrap_err().to_string().contains("FakeHill/Door"));
    }
}
