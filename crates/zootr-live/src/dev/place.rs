//! Teleport destinations: the places a scene exit arrives at, which
//! ones are known, and where an age switch lands.

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use anyhow::{Context, Result};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::Serialize;

use zootr_game::known::actor;
use zootr_game::placed::{ADULT, CHILD, Placement};
use zootr_game::{placed, world};

/// A map and an arrival point in it, written `MAP/SPOT`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Place {
    pub map: String,
    pub spot: String,
}

impl Place {
    pub fn parse(text: &str) -> Result<Self> {
        let (map, spot) = text
            .split_once('/')
            .filter(|(m, s)| !m.is_empty() && !s.is_empty())
            .with_context(|| format!("{text} isn't MAP/SPOT"))?;
        Ok(Self {
            map: map.into(),
            spot: spot.into(),
        })
    }

    /// Whether the map is the child one, the adult one, or either. An
    /// alternative map is its own map's age.
    pub(crate) fn child(&self) -> Option<bool> {
        zootr_game::placed::era(zootr_game::world::plain_map(&self.map))
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}/{}", self.map, self.spot)
    }
}

/// Every place a scene exit arrives at, both ages.
pub fn places(romfs: &Romfs) -> Result<BTreeSet<Place>> {
    Ok(world::exits(romfs)?
        .into_iter()
        .filter(|e| !e.to_start.is_empty())
        .map(|e| Place {
            map: e.to,
            spot: e.to_start,
        })
        .collect())
}

/// A map spot no scene exit arrives at, and the spots of the maps named
/// like its map.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UnknownPlace {
    pub place: String,
    pub close: Vec<String>,
}

impl fmt::Display for UnknownPlace {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let place = &self.place;
        match self.close.is_empty() {
            true => write!(
                f,
                "{place} isn't an arrival point. `zootr probe places` lists them"
            ),
            false => write!(
                f,
                "{place} isn't an arrival point. Close: {}",
                self.close.join(", ")
            ),
        }
    }
}

impl std::error::Error for UnknownPlace {}

/// Refuses `place` unless a scene exit arrives there, as [`UnknownPlace`]. The
/// game crashes on a map it doesn't have, and an unknown spot leaves a
/// black screen.
pub fn known(place: &Place, places: &BTreeSet<Place>) -> Result<()> {
    if places.contains(place) {
        return Ok(());
    }
    let close = (places.iter())
        .filter(|p| p.map.starts_with(&place.map) || place.map.starts_with(&p.map))
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    Err(UnknownPlace {
        place: place.to_string(),
        close,
    }
    .into())
}

/// How the game itself takes Link to a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Exit,
    /// An event alone, as into the Iron Knuckle's arena. Nothing there bears
    /// the arrival's name, so nothing could start it.
    Event,
}

/// The way the game takes Link to `place`, refused when there's none
/// ([`known`]).
pub fn way_to(romfs: &Romfs, place: &Place) -> Result<Way> {
    let refused = match known(place, &places(romfs)?) {
        Ok(()) => return Ok(Way::Exit),
        Err(refused) => refused,
    };
    match world::destinations(romfs)?.contains(&place.to_string()) {
        true => Ok(Way::Event),
        false => Err(refused),
    }
}

/// Where each arrival point in `map` is, by its spot's name.
pub fn spots(romfs: &Romfs, map: &str) -> Result<HashMap<String, [f32; 3]>> {
    Ok(spots_of(&placed::placements_in(romfs, map)?))
}

/// [`spots`] among a map's placements, already read.
pub(super) fn spots_of(placed: &[Placement]) -> HashMap<String, [f32; 3]> {
    (placed.iter())
        .filter(|p| p.name == **actor::START_POS)
        .filter_map(|p| Some((p.label.clone()?, p.pose.at)))
        .collect()
}

/// The other age's version of `map`, when it has one. An alternative map has
/// its plain one's.
pub fn twin(map: &str, child: bool) -> Option<String> {
    let (from, to) = if child {
        (CHILD, ADULT)
    } else {
        (ADULT, CHILD)
    };
    (world::plain_map(map).strip_suffix(from)).map(|base| format!("{base}{to}"))
}

/// Where switching age from `map` lands: the arrival point of its [`twin`]
/// nearest `link`, by where [`spots`] puts each. `None` without a twin,
/// or when `places` lists no arrival point in it: Link swaps where he
/// stands then. Both ages' maps share their coordinates.
pub fn other_age(
    map: &str,
    child: bool,
    places: &BTreeSet<Place>,
    link: [f32; 3],
    spots: &HashMap<String, [f32; 3]>,
) -> Option<Place> {
    let away = |p: &Place| {
        spots
            .get(&p.spot)
            .map_or(f32::INFINITY, |&at| dist(at, link))
    };
    twin(map, child)
        .and_then(|twin| {
            (places.iter().filter(|p| p.map == twin)).min_by(|a, b| away(a).total_cmp(&away(b)))
        })
        .cloned()
}

/// `arrivals` by where `spots` puts each, the nearest `at` first. One
/// `spots` has no place for goes last.
pub fn nearest_first<'a>(
    arrivals: impl IntoIterator<Item = &'a Place>,
    spots: &HashMap<String, [f32; 3]>,
    at: [f32; 3],
) -> Vec<&'a Place> {
    let away = |a: &Place| {
        (spots.get(&a.spot)).map_or(f32::INFINITY, |s| {
            (0..3).map(|i| (s[i] - at[i]).powi(2)).sum::<f32>()
        })
    };
    let mut sorted: Vec<&Place> = arrivals.into_iter().collect();
    sorted.sort_by(|a, b| away(a).total_cmp(&away(b)));
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::game::dev_dump;
    use zootr_game::known::{field, map};

    fn place(text: &str) -> Place {
        Place::parse(text).unwrap()
    }

    #[test]
    fn a_place_is_map_slash_spot() {
        needs_names!();
        let p = place(&format!(
            "{}/{}",
            map::KAKARIKO_VILLAGE_CHILD,
            field::KAKARIKO_WELL_SIDE
        ));
        assert_eq!(
            p.to_string(),
            format!(
                "{}/{}",
                map::KAKARIKO_VILLAGE_CHILD,
                field::KAKARIKO_WELL_SIDE
            )
        );
        assert_eq!(p.child(), Some(true));
        assert_eq!(
            place(&format!("{}/Entrance", map::WATER_TEMPLE)).child(),
            None
        );
        for bad in ["Kakariko", "/Spot", "Map/"] {
            assert!(Place::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_alternative_map_is_its_own_maps_age() {
        assert_eq!(
            place("FakeField_Adult_Alternative/FakeGate").child(),
            Some(false)
        );
        assert_eq!(
            place("FakeField_Child_Alternative/FakeGate").child(),
            Some(true)
        );
        assert_eq!(place("FakeKeep_Alternative/FakeDoor").child(), None);
    }

    #[test]
    fn a_teleport_goes_only_where_an_exit_arrives() {
        needs_names!();
        let places = BTreeSet::from([
            place(&format!(
                "{}/{}",
                map::KOKIRI_FOREST_CHILD,
                field::FRONT_DEKU_TREE
            )),
            place(&format!(
                "{}/{}",
                map::KOKIRI_FOREST_CHILD,
                field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD
            )),
            place(&format!("{}/Entrance", map::WATER_TEMPLE)),
        ]);
        assert!(known(&place(&format!("{}/Entrance", map::WATER_TEMPLE)), &places).is_ok());
        let err = known(
            &place(&format!(
                "{}/{}",
                map::KOKIRI_FOREST,
                field::FRONT_DEKU_TREE
            )),
            &places,
        )
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            format!(
                "{}/{} isn't an arrival point. Close: \
             {}/{}, {}/{}",
                map::KOKIRI_FOREST,
                field::FRONT_DEKU_TREE,
                map::KOKIRI_FOREST_CHILD,
                field::FRONT_DEKU_TREE,
                map::KOKIRI_FOREST_CHILD,
                field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD
            )
        );
        let err = known(&place("Nowhere/Spot"), &places).unwrap_err();
        assert!(err.to_string().contains("probe places"), "{err}");
    }

    #[test]
    fn a_teleport_goes_where_an_event_takes_him_too() {
        let Some(romfs) = dev_dump() else { return };
        let arena = map::IRON_KNUCKLE_WHITE_STAGE;
        let place = |spot: &str| place(&format!("{arena}/{spot}"));
        // No exit arrives there: an event takes him in.
        assert!(!places(&romfs).unwrap().contains(&place(arena)));
        assert_eq!(way_to(&romfs, &place(arena)).unwrap(), Way::Event);
        assert!(way_to(&romfs, &place("Nowhere")).is_err());
    }

    #[test]
    fn switching_age_lands_on_the_twin_nearest_spot_and_nowhere_without_one() {
        needs_names!();
        let places = BTreeSet::from([
            place(&format!(
                "{}/{}",
                map::KAKARIKO_VILLAGE_ADULT,
                field::KAKARIKO_WELL_SIDE
            )),
            place(&format!(
                "{}/{}",
                map::KAKARIKO_VILLAGE_ADULT,
                field::KAKARIKO_VILLAGE_ENTRANCE
            )),
            place(&format!("{}/Entrance", map::WATER_TEMPLE)),
        ]);
        // The well side is the nearer spot, whatever order the set keeps.
        let spots = HashMap::from([
            (field::KAKARIKO_WELL_SIDE.to_string(), [1.0, 0.0, 0.0]),
            (
                field::KAKARIKO_VILLAGE_ENTRANCE.to_string(),
                [50.0, 0.0, 0.0],
            ),
        ]);
        assert_eq!(
            other_age(map::KAKARIKO_VILLAGE_CHILD, true, &places, [0.0; 3], &spots),
            Some(place(&format!(
                "{}/{}",
                map::KAKARIKO_VILLAGE_ADULT,
                field::KAKARIKO_WELL_SIDE
            )))
        );
        // An alternative map has its plain one's twin.
        let child = twin("FakeField_Adult_Alternative", false);
        assert_eq!(child.as_deref(), Some("FakeField_Child"));
        assert_eq!(twin("FakeKeep_Alternative", false), None);
        let none = HashMap::new();
        // A twin with no arrival point listed, and a map with no twin.
        let lone = |map, child| other_age(map, child, &places, [0.0; 3], &none);
        assert_eq!(lone(map::KAKARIKO_VILLAGE_ADULT, false), None);
        assert_eq!(lone(map::WATER_TEMPLE, false), None);
    }

    #[test]
    fn switching_age_lands_at_the_arrival_point_nearest_link() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let places = places(&romfs).unwrap();
        let spots = spots(&romfs, map::KOKIRI_FOREST_ADULT).unwrap();
        let lost_woods = spots[&**field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD];
        let near = [lost_woods[0] + 3.0, lost_woods[1], lost_woods[2] - 2.0];
        let to = other_age(map::KOKIRI_FOREST_CHILD, true, &places, near, &spots).unwrap();
        assert_eq!(to.map, map::KOKIRI_FOREST_ADULT.get());
        assert_eq!(to.spot, **field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD);
    }

    /// The arrival points the child's Hyrule Field's exits land on stand on
    /// its stitched mesh. Two stand within 3 m but not 1 m: the one in the
    /// river, a metre over its bed, and the market's, on the drawbridge the
    /// mesh leaves out.
    #[test]
    fn the_child_fields_arrivals_stand_on_its_mesh() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new(zootr_game::game::DEV_DUMP);
        let map = zootr_game::known::map::HYRULE_FIELD_CHILD.get();
        let level = zootr_derive::nav::Level::of(&romfs, game, map).unwrap();
        let graph = level.graph();
        let spots = super::spots(&romfs, map).unwrap();
        let places = super::places(&romfs).unwrap();
        let arrivals: Vec<&String> = (places.iter())
            .filter(|p| p.map == map)
            .map(|p| &p.spot)
            .collect();
        let off: Vec<&&String> = (arrivals.iter())
            .filter(|s| level.mesh.footing(spots[s.as_str()], 1.0).is_none())
            .collect();
        let near = |a: &&String| graph.nearest_floor(spots[a.as_str()], 3.0, |_| true);
        let far: Vec<&&String> = arrivals.iter().filter(|a| near(a).is_none()).collect();
        assert!(arrivals.len() >= 9, "{arrivals:?}");
        assert!(far.is_empty(), "over 3 m from the mesh: {far:?}");
        assert!(off.len() <= 2, "over 1 m from a face: {off:?}");
    }

    #[test]
    fn arrivals_sort_nearest_first_and_unplaced_last() {
        let place = |spot: &str| Place {
            map: "FakeField_Child".into(),
            spot: spot.into(),
        };
        let child = [place("FakeGate"), place("FakeBridge")];
        let mut spots = HashMap::from([
            ("FakeGate".to_string(), [0.0, 0.0, 0.0]),
            ("FakeBridge".to_string(), [100.0, 0.0, 0.0]),
        ]);
        let sorted = nearest_first(&child, &spots, [80.0, 0.0, 0.0]);
        assert_eq!(sorted, [&place("FakeBridge"), &place("FakeGate")]);
        spots.remove("FakeBridge");
        let sorted = nearest_first(&child, &spots, [80.0, 0.0, 0.0]);
        assert_eq!(sorted[1], &place("FakeBridge"));
    }
}
