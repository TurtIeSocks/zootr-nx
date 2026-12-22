//! The gossip stones on the Checks tab and the map: where each stands, and
//! its hint once read, in the game or by the player's click.

use std::collections::{BTreeMap, BTreeSet};

use ounce_formats::murmur3;
use serde::Serialize;

use super::Tracker;
use crate::generate::{Report, Spot, StoneHint};
use crate::hints::{area, read_flag};
use crate::map::pins::StonePin;
use crate::names::pretty;

/// One gossip stone of the installed seed.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Stone {
    pub name: String,
    /// Where it stands, by its maps' area names.
    pub map: String,
    pub read: bool,
    /// Read in the game: its Bool is set, which the app can't take back.
    pub game: bool,
    /// What it reads, once read. None until then, so an unread hint never
    /// reaches the page.
    pub hint: Option<StoneRead>,
}

/// What a read stone says.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StoneRead {
    /// The hinted area, by name.
    pub area: String,
    /// The Banc folder that area's checks are listed under
    /// ([`crate::hints::area::folder`]).
    pub folder: String,
    /// The check there, when the seed's hints name it, else empty.
    pub place: String,
    /// The item there, by name. Empty for an area with nothing Link needs.
    pub item: String,
    /// The hinted spot, for whether Link holds its item yet. Never shown.
    #[serde(with = "crate::generate::u64_text::maybe")]
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub hash: Option<u64>,
    /// The way an entrance hint tells of, which stands in `area`.
    pub way: Option<WayRead>,
}

/// A way a read stone tells of: where it led in the game and where it
/// leads in this seed, by name.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct WayRead {
    pub vanilla: String,
    pub to: String,
}

impl From<&StoneHint> for StoneRead {
    fn from(hint: &StoneHint) -> Self {
        StoneRead {
            area: hint.area_name.clone(),
            folder: area::folder(&hint.area).to_owned(),
            place: hint.place.clone(),
            item: hint.item_name.clone(),
            hash: hint.hash,
            way: (hint.way.as_ref()).map(|w| WayRead {
                vanilla: w.vanilla_name.clone(),
                to: w.to_name.clone(),
            }),
        }
    }
}

/// Where each stone of `pins` stands, by name: its maps' areas, named as
/// `spots` name them, joined.
pub fn stands(pins: &[StonePin], spots: &[Spot]) -> BTreeMap<String, String> {
    let named = |area: &str| {
        (spots.iter())
            .find(|s| s.area == area && !s.area_name.is_empty())
            .map_or_else(|| pretty(area), |s| s.area_name.clone())
    };
    let mut areas: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for pin in pins {
        let names = areas.entry(&pin.name).or_default();
        let name = named(&pin.area);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    (areas.into_iter())
        .map(|(stone, names)| (stone.to_owned(), names.join(", ")))
        .collect()
}

/// The seed's stones in `report`'s order, those in `read` (clicked) or
/// `game` (read in the game) with their hint.
pub fn stones(
    report: &Report,
    read: &BTreeSet<String>,
    game: &BTreeSet<String>,
    stands: &BTreeMap<String, String>,
) -> Vec<Stone> {
    (report.stones.iter())
        .map(|s| {
            let game = game.contains(&s.name);
            let read = game || read.contains(&s.name);
            Stone {
                name: s.name.clone(),
                map: stands.get(&s.name).cloned().unwrap_or_default(),
                read,
                game,
                hint: read.then(|| s.into()),
            }
        })
        .collect()
}

impl Tracker {
    /// Watches each of `stones`' read Bools ([`read_flag`]), which a seed
    /// made before them never sets.
    pub fn with_stones(mut self, stones: &[StoneHint]) -> Self {
        self.stones = (stones.iter())
            .map(|s| (s.name.clone(), murmur3(read_flag(&s.name).as_bytes())))
            .collect();
        self
    }

    /// The stones read in the game.
    pub fn read_in_game(&self) -> &BTreeSet<String> {
        &self.read
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::GameData;
    use crate::savefile::Change;
    use crate::tracker::{Flag, in_save};
    use ounce_formats::{BOOL, Save};

    /// The hash of the Bool stone `name`'s read sets.
    fn read_bool(name: &str) -> u32 {
        murmur3(read_flag(name).as_bytes())
    }

    fn watching() -> Tracker {
        Tracker::default().with_stones(&[stone("FakeStone_01"), stone("FakeStone_02")])
    }

    #[test]
    fn a_stone_read_in_the_game_flips_once() {
        let mut t = watching();
        let set = Change::new(
            &GameData::default(),
            read_bool("FakeStone_02"),
            BOOL,
            "false -> true",
        );
        let flips = t.change(&set);
        assert_eq!(flips.stones, ["FakeStone_02"]);
        assert!(flips.checked.is_empty());
        assert!(t.change(&set).stones.is_empty());
        assert_eq!(
            t.read_in_game(),
            &BTreeSet::from(["FakeStone_02".to_string()])
        );
    }

    #[test]
    fn a_live_attach_adds_stones_and_never_takes_one_back() {
        let save = Save::parse(Save::fixture(&[(0, 0), (read_bool("FakeStone_01"), 1)])).unwrap();
        let mut t = watching();
        t.load(in_save(&save));
        // A title screen: nothing set yet.
        assert!(t.attach(|_| false, false).stones.is_empty());
        let second = Flag::Bool(read_bool("FakeStone_02"));
        assert_eq!(t.attach(|f| f == second, false).stones, ["FakeStone_02"]);
        assert_eq!(t.read_in_game().len(), 2);
    }

    #[test]
    fn a_save_loads_the_stones_read_in_it() {
        let save = Save::parse(Save::fixture(&[(0, 0), (read_bool("FakeStone_01"), 1)])).unwrap();
        let mut t = watching();
        assert_eq!(t.load(in_save(&save)).stones, ["FakeStone_01"]);
        assert_eq!(
            t.read_in_game(),
            &BTreeSet::from(["FakeStone_01".to_string()])
        );
    }

    #[test]
    fn a_stone_the_game_read_is_read_without_a_click() {
        let report = Report {
            stones: vec![stone("FakeStone_01"), stone("FakeStone_02")],
            ..crate::history::tests::report(7)
        };
        let game = BTreeSet::from(["FakeStone_01".to_string()]);
        let stones = stones(&report, &BTreeSet::new(), &game, &BTreeMap::new());
        assert!(stones[0].read && stones[0].game);
        assert_eq!(stones[0].hint.as_ref().unwrap().item, "Fake Hook");
        assert!(!stones[1].read && !stones[1].game);
        let clicked = BTreeSet::from(["FakeStone_02".to_string()]);
        let stones = super::stones(&report, &clicked, &game, &BTreeMap::new());
        assert!(stones[1].read && !stones[1].game, "clicked only");
    }

    fn stone(name: &str) -> StoneHint {
        StoneHint {
            kind: crate::hints::Kind::Item,
            name: name.into(),
            area: "FakeField".into(),
            area_name: "Fake Field".into(),
            place: String::new(),
            item: "Item_FakeHook".into(),
            item_name: "Fake Hook".into(),
            hash: Some(3),
            way: None,
        }
    }

    #[test]
    fn a_hint_names_the_folder_its_area_is_listed_under() {
        let lake = StoneHint {
            area: "LakeHylia".into(),
            ..stone("FakeStone_01")
        };
        assert_eq!(StoneRead::from(&lake).folder, "HyruleField");
        assert_eq!(StoneRead::from(&stone("FakeStone_01")).folder, "FakeField");
    }

    fn pin(name: &str, area: &str) -> StonePin {
        StonePin {
            name: name.into(),
            map: format!("{area}_Child"),
            area: area.into(),
            at: [0.0; 3],
            floor: None,
            room: None,
        }
    }

    #[test]
    fn an_unread_stone_keeps_its_hint_back() {
        let report = Report {
            stones: vec![stone("FakeStone_01"), stone("FakeStone_02")],
            ..crate::history::tests::report(7)
        };
        let read = BTreeSet::from(["FakeStone_02".to_string()]);
        let stands = BTreeMap::from([("FakeStone_01".to_string(), "Fake Hill".to_string())]);
        let stones = stones(&report, &read, &BTreeSet::new(), &stands);
        assert_eq!(stones[0].map, "Fake Hill");
        assert!(!stones[0].read);
        assert_eq!(stones[0].hint, None);
        let json = serde_json::to_string(&stones[0]).unwrap();
        assert!(!json.contains("Fake Hook"), "{json}");
        assert!(stones[1].read);
        let hint = stones[1].hint.as_ref().unwrap();
        assert_eq!(
            (hint.area.as_str(), hint.item.as_str()),
            ("Fake Field", "Fake Hook")
        );
        assert_eq!(serde_json::to_value(hint).unwrap()["hash"], "3");
    }

    #[test]
    fn a_stone_stands_in_each_of_its_maps_areas() {
        let spot = Spot {
            area: "FakeHill".into(),
            area_name: "Fake Hill".into(),
            ..Default::default()
        };
        let pins = [
            pin("FakeStone_01", "FakeHill"),
            pin("FakeStone_01", "FakeHill"),
            pin("FakeStone_01", "FakeWoods"),
            pin("FakeStone_02", "FakeHill"),
        ];
        let stands = stands(&pins, &[spot]);
        assert_eq!(stands["FakeStone_01"], "Fake Hill, Fake Woods");
        assert_eq!(stands["FakeStone_02"], "Fake Hill");
    }
}
