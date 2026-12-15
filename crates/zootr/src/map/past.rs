//! Checks in rooms past their area picture's edge (the Temple of Time, the
//! Great Fairies' fountains, the castle's courtyard): each pins where the
//! navmesh walk from it toward the picture's middle first comes a pin's
//! radius inside the picture. `zootr logic derive --map-pins` walks them in
//! `zootr-live`, which holds the navmesh, and writes [`FILE`]; the map
//! reads it built in.

use std::sync::OnceLock;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::pins::Pin;

/// Where derive writes the walked pins: this checkout's copy of the file
/// the map reads.
pub const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/map/past.derived.toml");
const TEXT: &str = include_str!("past.derived.toml");

/// A picture's width over a pin's radius on it, as the app draws a whole
/// picture (`map-svg.tsx`, `box[2] / 110`).
pub const PIN_RADII: f32 = 110.0;

/// How near a check's pose stands to the one walked from for the walk to
/// still be its, in m.
const SAME_POSE: f32 = 0.01;

/// One check's pin, walked onto its picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Past {
    /// The check's name, for whoever reads the file.
    pub name: String,
    #[serde(with = "crate::generate::u64_text")]
    pub hash: u64,
    /// The map placing it, drawn, and where it stands there: x, y (up), z
    /// in m. The file writes the map as the rule files' place word.
    #[serde(with = "place")]
    pub map: String,
    pub from: [f32; 3],
    /// Where its pin draws: the walk's first point a pin's radius inside
    /// the picture.
    pub at: [f32; 3],
}

/// A map as the rule files' place word (`market-child`), so the file
/// holds no game name.
mod place {
    use serde::{Deserialize, Deserializer, Serializer, de::Error, ser};

    use crate::rules::vocab;

    pub fn serialize<S: Serializer>(map: &str, s: S) -> Result<S::Ok, S::Error> {
        let word = vocab::place_word(map);
        s.serialize_str(word.ok_or_else(|| ser::Error::custom(format!("no place word for {map}")))?)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
        vocab::node(&String::deserialize(d)?).map_err(D::Error::custom)
    }
}

/// The file: its pins.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PastFile {
    #[serde(default)]
    pub pin: Vec<Past>,
}

/// The walked pins built in, read once.
pub fn past() -> Result<&'static [Past]> {
    static PAST: OnceLock<Vec<Past>> = OnceLock::new();
    if let Some(p) = PAST.get() {
        return Ok(p);
    }
    let read: PastFile = toml::from_str(TEXT).context("reading past.derived.toml")?;
    Ok(PAST.get_or_init(|| read.pin))
}

/// Each of `pins` that `past` walked from where it stands, moved to where
/// the walk put it. A pin whose check has moved since keeps its spot.
pub fn moved(pins: &mut [Pin], past: &[Past]) {
    for pin in pins {
        let walked = (past.iter()).find(|p| {
            p.hash == pin.hash
                && p.map == pin.map
                && (0..3).all(|i| (p.from[i] - pin.at[i]).abs() < SAME_POSE)
        });
        if let Some(p) = walked {
            pin.at = p.at;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(hash: u64, map: &str, at: [f32; 3]) -> Pin {
        Pin {
            hash,
            also: Vec::new(),
            map: map.into(),
            at,
            floor: None,
            grotto: None,
        }
    }

    #[test]
    fn a_walked_check_pins_where_its_walk_came_onto_the_picture() {
        let past = [Past {
            name: "FakeFountain Reward".into(),
            hash: 1,
            map: "FakeFountain_Adult".into(),
            from: [60.0, 0.0, 100.0],
            at: [20.0, 0.0, 50.0],
        }];
        let mut pins = [
            pin(1, "FakeFountain_Adult", [60.0, 0.0, 100.0]),
            pin(1, "FakeFountain_Child", [60.0, 0.0, 100.0]),
            pin(2, "FakeFountain_Adult", [60.0, 0.0, 100.0]),
        ];
        moved(&mut pins, &past);
        let at: Vec<[f32; 3]> = pins.iter().map(|p| p.at).collect();
        assert_eq!(
            at,
            [[20.0, 0.0, 50.0], [60.0, 0.0, 100.0], [60.0, 0.0, 100.0]]
        );
        // A check moved since its walk keeps where it stands.
        let mut since = [pin(1, "FakeFountain_Adult", [61.0, 0.0, 100.0])];
        moved(&mut since, &past);
        assert_eq!(since[0].at, [61.0, 0.0, 100.0]);
    }

    #[test]
    fn the_built_in_file_reads() {
        past().unwrap();
    }
}
