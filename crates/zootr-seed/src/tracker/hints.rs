//! The hints on the Checks tab and the map, gossip stones' and tellers':
//! where each is told, and what it says once heard, in the game or by the
//! player's click.

use std::collections::{BTreeMap, BTreeSet};

use ounce_formats::murmur3;
use serde::Serialize;

use super::Tracker;
use crate::generate::{Report, Spot, StoneHint, Told};
use crate::hints::{area, read_flag};
use crate::map::pins::HintPin;
use crate::names::pretty;

/// What tells a hint.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum HintKind {
    /// A gossip stone.
    Stone,
    /// A teller of a dedicated hint ([`crate::hints::Teller`]).
    Special,
}

/// What a gossip stone is called.
const STONE: &str = "Gossip stone";

/// One thing in the installed seed that tells a hint.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct HintSource {
    pub kind: HintKind,
    pub name: String,
    /// What the player calls it.
    pub title: String,
    /// Where it stands, by its maps' area names.
    pub map: String,
    pub read: bool,
    /// Heard in the game: its Bool is set, which the app can't take back.
    pub game: bool,
    /// What it says, once read. None until then, so an unheard hint never
    /// reaches the page.
    pub says: Option<Vec<HintRead>>,
}

/// One thing a read hint says: a stone says one, an altar one an item.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct HintRead {
    /// The hinted area, by name.
    pub area: String,
    /// The Banc folder that area's checks are listed under
    /// ([`crate::hints::area::folder`]).
    pub folder: String,
    /// The check there, when the hint names it, else empty.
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

impl From<&StoneHint> for HintRead {
    fn from(hint: &StoneHint) -> Self {
        HintRead {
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

impl From<&Told> for HintRead {
    fn from(told: &Told) -> Self {
        HintRead {
            area: told.area_name.clone(),
            folder: area::folder(&told.area).to_owned(),
            place: told.place.clone(),
            item: told.item_name.clone(),
            hash: told.hash,
            way: None,
        }
    }
}

/// What hint `name` of `report` says, if the seed has it.
pub fn says(report: &Report, name: &str) -> Option<Vec<HintRead>> {
    let stone = || Some(vec![report.stones.iter().find(|s| s.name == name)?.into()]);
    let special = || {
        let hint = report.special.iter().find(|h| h.name == name)?;
        Some(hint.says.iter().map(HintRead::from).collect())
    };
    stone().or_else(special)
}

/// Each hint of `report`: its kind, name and title, the stones first.
fn sources(report: &Report) -> impl Iterator<Item = (HintKind, &str, &str)> {
    let stones = (report.stones.iter()).map(|s| (HintKind::Stone, s.name.as_str(), STONE));
    let special =
        (report.special.iter()).map(|h| (HintKind::Special, h.name.as_str(), h.title.as_str()));
    stones.chain(special)
}

/// Where each hint of `pins` is told, by name: its maps' areas, named as
/// `spots` name them, joined.
pub fn stands(pins: &[HintPin], spots: &[Spot]) -> BTreeMap<String, String> {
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
        .map(|(hint, names)| (hint.to_owned(), names.join(", ")))
        .collect()
}

/// The seed's hints in `report`'s order, the stones first, those in `read`
/// (clicked) or `game` (heard in the game) with what they say.
pub fn hints(
    report: &Report,
    read: &BTreeSet<String>,
    game: &BTreeSet<String>,
    stands: &BTreeMap<String, String>,
) -> Vec<HintSource> {
    sources(report)
        .map(|(kind, name, title)| {
            let game = game.contains(name);
            let read = game || read.contains(name);
            HintSource {
                kind,
                name: name.to_owned(),
                title: title.to_owned(),
                map: stands.get(name).cloned().unwrap_or_default(),
                read,
                game,
                says: read.then(|| says(report, name)).flatten(),
            }
        })
        .collect()
}

impl Tracker {
    /// Watches the read Bool ([`read_flag`]) of each hint in `report`, which
    /// a seed made before them never sets.
    pub fn with_hints(mut self, report: &Report) -> Self {
        self.told = sources(report)
            .map(|(_, name, _)| (name.to_owned(), murmur3(read_flag(name))))
            .collect();
        self
    }

    /// The hints heard in the game.
    pub fn read_in_game(&self) -> &BTreeSet<String> {
        &self.read
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::GameData;
    use crate::generate::SpecialHint;
    use crate::savefile::Change;
    use crate::tracker::{Flag, in_save};
    use ounce_formats::{BOOL, Save};

    /// The hash of the Bool stone `name`'s read sets.
    fn read_bool(name: &str) -> u32 {
        murmur3(read_flag(name))
    }

    /// A seed with two stones, and a teller naming two items.
    fn report() -> Report {
        let told = |item: &str, hash| Told {
            area: "FakeField".into(),
            area_name: "Fake Field".into(),
            place: "Fake Chest".into(),
            item: format!("Item_{item}"),
            item_name: item.into(),
            hash: Some(hash),
        };
        Report {
            stones: vec![stone("FakeStone_01"), stone("FakeStone_02")],
            special: vec![SpecialHint {
                name: "fake-altar".into(),
                title: "Fake altar".into(),
                says: vec![told("FakeRuby", 4), told("FakeEmerald", 5)],
            }],
            ..crate::generate::fixture::report(7)
        }
    }

    fn watching() -> Tracker {
        Tracker::default().with_hints(&report())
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
        assert_eq!(flips.read, ["FakeStone_02"]);
        assert!(flips.checked.is_empty());
        assert!(t.change(&set).read.is_empty());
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
        assert!(t.attach(|_| false, false).read.is_empty());
        let second = Flag::Bool(read_bool("FakeStone_02"));
        assert_eq!(t.attach(|f| f == second, false).read, ["FakeStone_02"]);
        assert_eq!(t.read_in_game().len(), 2);
    }

    #[test]
    fn a_save_loads_the_stones_read_in_it() {
        let save = Save::parse(Save::fixture(&[(0, 0), (read_bool("FakeStone_01"), 1)])).unwrap();
        let mut t = watching();
        assert_eq!(t.load(in_save(&save)).read, ["FakeStone_01"]);
        assert_eq!(
            t.read_in_game(),
            &BTreeSet::from(["FakeStone_01".to_string()])
        );
    }

    #[test]
    fn a_stone_the_game_read_is_read_without_a_click() {
        let report = report();
        let game = BTreeSet::from(["FakeStone_01".to_string()]);
        let hints = hints(&report, &BTreeSet::new(), &game, &BTreeMap::new());
        assert!(hints[0].read && hints[0].game);
        assert_eq!(hints[0].says.as_ref().unwrap()[0].item, "Fake Hook");
        assert!(!hints[1].read && !hints[1].game);
        let clicked = BTreeSet::from(["FakeStone_02".to_string()]);
        let hints = super::hints(&report, &clicked, &game, &BTreeMap::new());
        assert!(hints[1].read && !hints[1].game, "clicked only");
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
        assert_eq!(HintRead::from(&lake).folder, "HyruleField");
        assert_eq!(HintRead::from(&stone("FakeStone_01")).folder, "FakeField");
    }

    fn pin(name: &str, area: &str) -> HintPin {
        HintPin {
            name: name.into(),
            map: format!("{area}_Child"),
            area: area.into(),
            at: [0.0; 3],
            floor: None,
            room: None,
            stands_in: None,
        }
    }

    #[test]
    fn an_unread_stone_keeps_its_hint_back() {
        let report = report();
        let read = BTreeSet::from(["FakeStone_02".to_string()]);
        let stands = BTreeMap::from([("FakeStone_01".to_string(), "Fake Hill".to_string())]);
        let hints = hints(&report, &read, &BTreeSet::new(), &stands);
        assert_eq!(hints[0].map, "Fake Hill");
        assert!(!hints[0].read);
        assert_eq!(hints[0].says, None);
        let json = serde_json::to_string(&hints[0]).unwrap();
        assert!(!json.contains("Fake Hook"), "{json}");
        assert!(hints[1].read);
        let hint = &hints[1].says.as_ref().unwrap()[0];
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

    #[test]
    fn an_unheard_teller_keeps_every_item_back_until_heard() {
        let (none, report) = (BTreeSet::new(), report());
        let told =
            |game: &BTreeSet<String>| hints(&report, &none, game, &BTreeMap::new()).pop().unwrap();
        let unheard = told(&none);
        assert_eq!(unheard.kind, HintKind::Special);
        assert_eq!(unheard.title, "Fake altar");
        assert_eq!(unheard.says, None);
        let json = serde_json::to_string(&unheard).unwrap();
        assert!(!json.contains("Ruby") && !json.contains("Field"), "{json}");
        let mut t = watching();
        let flips = t.change(&Change::new(
            &GameData::default(),
            read_bool("fake-altar"),
            BOOL,
            "false -> true",
        ));
        assert_eq!(flips.read, ["fake-altar"]);
        let heard = told(t.read_in_game());
        assert!(heard.read && heard.game);
        let says = heard.says.unwrap();
        let items: Vec<&str> = says.iter().map(|s| s.item.as_str()).collect();
        assert_eq!(items, ["FakeRuby", "FakeEmerald"]);
        assert_eq!(says[0].place, "Fake Chest");
    }
}
