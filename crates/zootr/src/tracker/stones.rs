//! The gossip stones on the Checks tab and the map: where each stands, and
//! its hint once the player has read it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::generate::{Report, Spot, StoneHint};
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
    /// The item there, by name.
    pub item: String,
    /// The hinted spot, for whether Link holds its item yet. Never shown.
    #[serde(with = "crate::generate::u64_text::maybe")]
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub hash: Option<u64>,
}

impl From<&StoneHint> for StoneRead {
    fn from(hint: &StoneHint) -> Self {
        StoneRead {
            area: hint.area_name.clone(),
            item: hint.item_name.clone(),
            hash: hint.hash,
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

/// The seed's stones in `report`'s order, those in `read` with their hint.
pub fn stones(
    report: &Report,
    read: &BTreeSet<String>,
    stands: &BTreeMap<String, String>,
) -> Vec<Stone> {
    (report.stones.iter())
        .map(|s| {
            let read = read.contains(&s.name);
            Stone {
                name: s.name.clone(),
                map: stands.get(&s.name).cloned().unwrap_or_default(),
                read,
                hint: read.then(|| s.into()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stone(name: &str) -> StoneHint {
        StoneHint {
            name: name.into(),
            area: "FakeField".into(),
            area_name: "Fake Field".into(),
            item: "Item_FakeHook".into(),
            item_name: "Fake Hook".into(),
            hash: Some(3),
        }
    }

    fn pin(name: &str, area: &str) -> StonePin {
        StonePin {
            name: name.into(),
            map: format!("{area}_Child"),
            area: area.into(),
            at: [0.0; 3],
            floor: None,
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
        let stones = stones(&report, &read, &stands);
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
