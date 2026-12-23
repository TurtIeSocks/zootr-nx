//! The export's names for places, items and locations, all ours.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use super::unique_free;
use crate::names;
use crate::seed::Seed;
use zootr_game::known::ItemName;
use zootr_game::world::Era;
use zootr_ids::settings::Setting;
use zootr_ids::vocab::Place;

/// Where the world starts Link: the opening, then his starting age's spawn.
pub(super) const OPENING: &str = "opening";

/// Names for the export: places, items and locations, all ours.
pub(crate) struct Namer {
    places: Vec<String>,
    progressive: bool,
    locations: BTreeMap<u64, String>,
}

impl Namer {
    pub(super) fn new(romfs: &Romfs, seeds: &[&Seed]) -> Result<Self> {
        let seed = seeds[0];
        let dealt: Vec<_> = seeds.iter().map(|s| &s.dealt).collect();
        let places = (seed.world.places.iter())
            .map(|(node, era)| place_name(node, *era))
            .chain([OPENING.to_owned()])
            .collect();
        Ok(Self {
            places,
            progressive: seed.dealt.new_game.on.has(Setting::ProgressiveItems),
            locations: names::locations(romfs, &unique_free(&dealt))?,
        })
    }

    pub fn place(&self, i: usize) -> String {
        self.places[i].clone()
    }

    /// The opening's place, past every logic place: where the gifts Link
    /// opens the game with are.
    pub(super) fn opening(&self) -> usize {
        self.places.len() - 1
    }

    /// Where a warp song leaves from: anywhere Link has been at that age.
    pub(super) fn hub(era: Era) -> String {
        format!("anywhere-{era}")
    }

    pub fn item(&self, actor: &ItemName) -> Result<&'static str> {
        self.item_in(actor, None)
    }

    /// Whether the base has progressive items on.
    pub fn progressive(&self) -> bool {
        self.progressive
    }

    /// `actor`'s name in `form` (progressive items on or off), the base's
    /// without one.
    pub fn item_in(&self, actor: &ItemName, form: Option<bool>) -> Result<&'static str> {
        names::item(actor, form.unwrap_or(self.progressive))
    }

    pub fn location(&self, hash: u64) -> Result<&str> {
        let name = self.locations.get(&hash).map(String::as_str);
        name.with_context(|| format!("no name for check {hash}"))
    }
}

/// A node's name: its place word, or else its name spelled in kebab case,
/// with the era where that lacks one at its end,
/// `kakariko-village-adult-alternative-adult`.
fn named(node: &str, era: Era) -> String {
    let word = (Place::from_name(node).map(|p| p.word().to_owned()))
        .unwrap_or_else(|| zootr_logic::logic::regions::spelled(node));
    if word.ends_with("-child") || word.ends_with("-adult") {
        word
    } else {
        format!("{word}-{era}")
    }
}

/// `name` with `part` put before its copy's era and kind, where its
/// `-adult` or `-child` starts.
fn before_copy(name: &str, part: &str) -> String {
    let at = (name.find("-adult").or_else(|| name.find("-child"))).unwrap_or(name.len());
    format!("{}{part}{}", &name[..at], &name[at..])
}

/// A place's name. An overworld region, `{node}#{region}`, is the region,
/// then its copy's era and kind, `gerudo-valley-fortress-side-adult`. A
/// live room's part, `{node}#NN` or `{node}#NNb`, is its map's name with
/// the room and part before the era, `goron-city-room-01-adult`, and a
/// part's copy at a water level, `{node}#NN~low`, the level after them,
/// `water-temple-room-08-water-low-adult`.
fn place_name(place: &str, era: Era) -> String {
    match zootr_logic::logic::regions::split(place) {
        Some((node, region)) => {
            let name = named(node, era);
            let copy = (name.find("-adult").or_else(|| name.find("-child")))
                .map_or(name.as_str(), |at| &name[at..]);
            format!("{region}{copy}")
        }
        None => match place.split_once('#') {
            Some((node, room)) => {
                let room = room.replace(zootr_logic::logic::LEVEL, "-water-");
                before_copy(&named(node, era), &format!("-room-{room}"))
            }
            None => named(place, era),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::map;

    #[test]
    fn a_live_rooms_part_is_named_after_its_map_room_and_part() {
        // The maps' names are read from the dump.
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let goron = map::GORON_CITY_ADULT.get();
        let name = |node: String, era| place_name(&node, era);
        assert_eq!(name(goron.into(), Era::Adult), "goron-city-adult");
        assert_eq!(
            name(format!("{goron}#01"), Era::Adult),
            "goron-city-room-01-adult"
        );
        assert_eq!(
            name(format!("{goron}#01b"), Era::Adult),
            "goron-city-room-01b-adult"
        );
        // A map with no place word goes by its name.
        let valley = map::GERUDO_VALLEY_CHILD.get();
        assert_eq!(name(valley.into(), Era::Child), "gerudo-valley-child");
        // A dungeon has no era in its word: the copy's goes last.
        let water = map::WATER_TEMPLE.get();
        assert_eq!(
            name(format!("{water}#08"), Era::Adult),
            "water-temple-room-08-adult"
        );
        // Each water level's copy of a part is a place of its own.
        let copies = [
            format!("{water}#08"),
            format!("{water}#08~low"),
            format!("{water}#08~middle"),
            format!("{water}#08b~low"),
        ];
        let names: std::collections::BTreeSet<String> =
            copies.into_iter().map(|c| name(c, Era::Adult)).collect();
        assert_eq!(names.len(), 4, "{names:?}");
        assert!(names.contains("water-temple-room-08-water-low-adult"));
        assert!(names.iter().all(|n| !n.contains(zootr_logic::logic::LEVEL)));
    }
}
