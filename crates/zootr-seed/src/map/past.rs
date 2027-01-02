//! Checks in rooms past their area picture's edge (the Temple of Time, the
//! Great Fairies' fountains, the castle's courtyard): each draws on its
//! room's plan (room plans spec), and the room's badge stands on the
//! picture where the navmesh walk from the check toward the picture's
//! middle first comes a pin's radius inside it. A Great Fairy's fountain
//! inside its picture is one too, its badge at the fountain's door.
//! `zootr logic derive
//! --map-pins` walks them in `zootr-derive`, which holds the navmesh, and
//! writes [`FILE`]; the map reads it built in.

use std::sync::OnceLock;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::pins::Pin;
use crate::known::MapName;

/// Where derive writes the walked pins: this checkout's copy of the file
/// the map reads.
pub const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/map/past.derived.toml");
const TEXT: &str = include_str!("past.derived.toml");

/// A picture's width over a pin's radius on it, as the app draws a whole
/// picture of the game's own art (`pin-size.ts`, `PIN_SHARE.art`). A room
/// plan's checks take the bigger share beside it.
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
    pub map: MapName,
    /// Its room's number among its map's: checks whose rooms share floor
    /// share one ([`room_id`]).
    pub room: u32,
    pub from: [f32; 3],
    /// Where its room's badge draws: the walk's first point a pin's radius
    /// inside the picture.
    pub at: [f32; 3],
}

/// The name of `map`'s room `n` past its picture's edge: its room plan's
/// area, which its pins name.
pub fn room_id(map: &MapName, n: u32) -> String {
    format!("{map}#past-{n}")
}

/// A map as the rule files' place word (`market-child`), so the file
/// holds no game name.
mod place {
    use serde::{Deserialize, Deserializer, Serializer, de::Error, ser};

    use crate::known::MapName;
    use crate::vocab::{self, Place};

    pub fn serialize<S: Serializer>(map: &MapName, s: S) -> Result<S::Ok, S::Error> {
        let place = Place::from_name(map);
        let place = place.ok_or_else(|| ser::Error::custom(format!("no place word for {map}")))?;
        s.serialize_str(place.word())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<MapName, D::Error> {
        let map = vocab::node(&String::deserialize(d)?).map_err(D::Error::custom)?;
        Ok(MapName::of(&map))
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

/// The room past `map`'s picture whose check stands nearest `at`: for what
/// stands past it and is no check.
pub fn nearest(map: &MapName, at: [f32; 3]) -> Result<Option<String>> {
    let far = |p: &Past| (0..3).map(|i| (p.from[i] - at[i]).powi(2)).sum::<f32>();
    let here = past()?.iter().filter(|p| p.map == *map);
    let near = here.min_by(|a, b| far(a).total_cmp(&far(b)));
    Ok(near.map(|p| room_id(map, p.room)))
}

/// Each of `pins` that `past` walked from where it stands, put in its
/// room's plan, where it stands. A pin whose check has moved since is in
/// no room.
pub fn roomed(pins: &mut [Pin], past: &[Past]) {
    for pin in pins {
        let walked = (past.iter()).find(|p| {
            p.hash == pin.hash
                && p.map == pin.map
                && (0..3).all(|i| (p.from[i] - pin.at[i]).abs() < SAME_POSE)
        });
        if let Some(p) = walked {
            pin.room = Some(room_id(&p.map, p.room));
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
            room: None,
            stands_in: None,
        }
    }

    #[test]
    fn a_walked_check_draws_on_its_room_s_plan_where_it_stands() {
        let past = [Past {
            name: "FakeFountain Reward".into(),
            hash: 1,
            map: MapName::of("FakeFountain_Adult"),
            room: 2,
            from: [60.0, 0.0, 100.0],
            at: [20.0, 0.0, 50.0],
        }];
        let mut pins = [
            pin(1, "FakeFountain_Adult", [60.0, 0.0, 100.0]),
            pin(1, "FakeFountain_Child", [60.0, 0.0, 100.0]),
            pin(2, "FakeFountain_Adult", [60.0, 0.0, 100.0]),
        ];
        roomed(&mut pins, &past);
        let rooms: Vec<Option<&str>> = pins.iter().map(|p| p.room.as_deref()).collect();
        assert_eq!(rooms, [Some("FakeFountain_Adult#past-2"), None, None]);
        assert!(pins.iter().all(|p| p.at == [60.0, 0.0, 100.0]));
        // A check moved since its walk is in no room.
        let mut since = [pin(1, "FakeFountain_Adult", [61.0, 0.0, 100.0])];
        roomed(&mut since, &past);
        assert_eq!(since[0].room, None);
    }

    #[test]
    fn the_built_in_file_reads() {
        past().unwrap();
    }
}
