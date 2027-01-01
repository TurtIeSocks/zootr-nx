//! The items Pro lets logic do without, each with a toggle for every place
//! that asks it. The one list of them: a new place is a row here.

use oot_api::{Ability, Area};

use super::{Place, Setting, schema};
use crate::typed::words;

words! {
    /// Where a trick spares its item: a folder of the logic data, or a part
    /// of one the game keeps on another place's map.
    TrickScope {
        /// On Hyrule Field's map.
        LakeHylia = "lake-hylia";
        /// On the Market's map.
        TreasureChestGame = "treasure-chest-game";
    } and {
        Area(Area);
    }
}

impl From<Area> for TrickScope {
    fn from(area: Area) -> Self {
        Self::Area(area)
    }
}

/// An item logic can do without.
#[derive(Debug, PartialEq)]
pub struct TrickItem {
    /// What a rule asks it by.
    pub word: &'static str,
    /// The toggle that turns on every place's.
    pub everywhere: Setting,
    pub section: Place,
    pub(super) label: &'static str,
    pub(super) about: &'static str,
    rows: &'static [Row],
}

/// One place that asks an item, and its toggle.
#[derive(Debug, PartialEq)]
struct Row {
    scope: TrickScope,
    id: &'static str,
    label: &'static str,
    about: &'static str,
}

/// An item and its rows: `id` is its own toggle's. Each place is its scope,
/// the end of its id, its name and what the item is asked for there.
macro_rules! item {
    (
        word: $word:expr, everywhere: $everywhere:expr, section: $section:expr,
        id: $id:literal, label: $label:literal, about: $about:literal,
        places: $($scope:expr, $end:literal, $place:literal, $asked:literal;)+
    ) => {
        TrickItem {
            word: $word.word(),
            everywhere: $everywhere,
            section: $section,
            label: $label,
            about: $about,
            rows: &[$(Row {
                scope: $scope,
                id: concat!($id, "-", $end),
                label: concat!($label, ": ", $place),
                about: $asked,
            }),+],
        }
    };
}

/// Every item, in the order their sections show.
pub const ITEMS: &[TrickItem] = &[
    item! {
        word: Ability::Lens,
        everywhere: Setting::TrickNoLens,
        section: schema::LENS_OF_TRUTH_PLACE,
        id: "trick-no-lens",
        label: "No Lens of Truth",
        about: "Turns on every place below. Logic expects Link to find what the Lens of Truth shows without it, wherever it is asked",
        places:
            TrickScope::Area(Area::ShadowTemple), "shadow-temple", "Shadow Temple",
                "Its fake walls and hidden doors, invisible platforms, chests and hook targets, the stone block hidden in a wall, the unseen scythe and spikes, the Floormaster maze, and Bongo Bongo's eye";
            TrickScope::Area(Area::BottomOfTheWell), "bottom-of-the-well", "Bottom of the Well",
                "Its fake walls, the unseen floor over its pits, the invisible chest and the hidden pit by Dead Hand";
            TrickScope::Area(Area::GerudoTrainingGround), "gerudo-training-ground", "Gerudo Training Ground",
                "Its two invisible chests, the Wolfos room's false wall and hidden eye switch (the way to the Heavy Block room), and the unseen platform to the maze's ceiling chest";
            TrickScope::Area(Area::InsideGanonsCastle), "inside-ganons-castle", "Ganon's Castle",
                "The false wall to the pots and fairy fountain under the bridge, the Shadow Trial's glass floor, and the Light Trial's unseen enemies, chest and false wall";
            TrickScope::Area(Area::SpiritTemple), "spirit-temple", "Spirit Temple",
                "The two invisible chests in its 3F hallway";
            TrickScope::Area(Area::GerudoValley), "gerudo-valley", "Gerudo Valley",
                "The invisible chest in the grotto under the Song of Storms, and the pot past it";
            TrickScope::Area(Area::HauntedWasteland), "haunted-wasteland", "Haunted Wasteland",
                "Crossing the sand without the Phantom Guide";
            TrickScope::Area(Area::ZoraFountain), "zora-fountain", "Zora's Fountain",
                "The unseen Skulltulas in the cave behind the three silver rocks";
            TrickScope::TreasureChestGame, "treasure-chest-game", "Treasure Chest Game",
                "Guessing the key's chest in each of its five rooms: 1 run in 32 wins";
    },
    item! {
        word: Ability::GoronTunic,
        everywhere: Setting::TrickNoGoronTunic,
        section: schema::GORON_TUNIC_PLACE,
        id: "trick-no-goron-tunic",
        label: "No Goron Tunic",
        about: "Turns on every place below. Logic expects Link through hot places on the heat timer without the Goron Tunic, wherever it is asked",
        places:
            TrickScope::Area(Area::FireTemple), "fire-temple", "Fire Temple",
                "Its hot rooms on the heat timer, Volvagia's room included";
            TrickScope::Area(Area::GerudoTrainingGround), "gerudo-training-ground", "Gerudo Training Ground",
                "The eye statue room and the lava room, and so the ways through them";
            TrickScope::Area(Area::InsideGanonsCastle), "inside-ganons-castle", "Ganon's Castle",
                "The Fire Trial";
            TrickScope::Area(Area::DeathMountainCrater), "death-mountain-crater", "Death Mountain Crater",
                "The crater's floor and all that is reached from it: the Bolero pad, Sheik, the rocks, rupees and bean sprout by the Fire Temple's door, the rupee ring, the bean ride up the volcano and the walk to the door";
    },
    item! {
        word: Ability::ZoraTunic,
        everywhere: Setting::TrickNoZoraTunic,
        section: schema::ZORA_TUNIC_PLACE,
        id: "trick-no-zora-tunic",
        label: "No Zora Tunic",
        about: "Turns on every place below. Logic expects Link through underwater places on the drowning timer without the Zora Tunic, wherever it is asked",
        places:
            TrickScope::Area(Area::WaterTemple), "water-temple", "Water Temple",
                "The whole temple: every check inside asks the tunic";
            TrickScope::Area(Area::ZoraFountain), "zora-fountain", "Zora's Fountain",
                "The lakebed: its heart piece, its rupees and what its Octoroks drop";
            TrickScope::LakeHylia, "lake-hylia", "Lake Hylia",
                "The dive to the Water Temple's door, and the rupees by it once Lake Refilled is on";
            TrickScope::Area(Area::ForestTemple), "forest-temple", "Forest Temple",
                "The well while it is full: its chest and pots";
            TrickScope::Area(Area::GerudoTrainingGround), "gerudo-training-ground", "Gerudo Training Ground",
                "The underwater room: its chest and silver rupees";
    },
];

/// An item's toggle for one place, by the item's row in [`ITEMS`] and the
/// place's in the item's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrickAt(usize, usize);

/// How many places [`ITEMS`] lists.
const PLACES: usize = {
    let (mut sum, mut item) = (0, 0);
    while item < ITEMS.len() {
        sum += ITEMS[item].rows.len();
        item += 1;
    }
    sum
};

impl TrickAt {
    /// Each item's places in turn, as their sections show them.
    pub const ALL: [Self; PLACES] = {
        let mut all = [Self(0, 0); PLACES];
        let (mut n, mut item) = (0, 0);
        while item < ITEMS.len() {
            let mut row = 0;
            while row < ITEMS[item].rows.len() {
                all[n] = Self(item, row);
                n += 1;
                row += 1;
            }
            item += 1;
        }
        all
    };

    const fn row(self) -> &'static Row {
        &self.item().rows[self.1]
    }

    /// The item it spares.
    pub const fn item(self) -> &'static TrickItem {
        &ITEMS[self.0]
    }

    /// The place it spares it in.
    pub const fn scope(self) -> TrickScope {
        self.row().scope
    }

    pub const fn setting(self) -> Setting {
        Setting::TrickAt(self)
    }

    /// Its setting's id.
    pub const fn word(self) -> &'static str {
        self.row().id
    }

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|at| at.word() == word)
    }

    /// Its full label, which names the item too.
    pub fn label(self) -> &'static str {
        self.row().label
    }

    /// What the item is asked for there.
    pub fn about(self) -> &'static str {
        self.row().about
    }
}

impl TrickItem {
    /// The item a rule asks by `word`.
    pub fn from_word(word: &str) -> Option<&'static Self> {
        ITEMS.iter().find(|item| item.word == word)
    }

    /// Each place's toggle, in the order its section shows them.
    pub fn places(&'static self) -> impl Iterator<Item = TrickAt> {
        TrickAt::ALL.into_iter().filter(move |at| at.item() == self)
    }

    /// Its toggle for `scope`, if that place has one.
    pub fn at(&'static self, scope: TrickScope) -> Option<TrickAt> {
        self.places().find(|at| at.scope() == scope)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::json;

    use super::*;
    use crate::settings::{Settings, SettingsVersion, def, upgrade, words_on};

    #[test]
    fn each_id_is_its_items_and_its_places() {
        let mut ids = BTreeSet::new();
        for item in ITEMS {
            for at in item.places() {
                let id = format!("{}-{}", item.everywhere, at.scope());
                assert_eq!(at.word(), id);
                assert_eq!(Setting::from_word(&id), Some(at.setting()));
                assert!(ids.insert(id), "{at:?} is listed twice");
            }
        }
        assert_eq!(ids.len(), TrickAt::ALL.len());
    }

    #[test]
    fn a_scope_goes_to_its_toggle_and_back() {
        for item in ITEMS {
            assert_eq!(TrickItem::from_word(item.word), Some(item));
            for at in item.places() {
                assert_eq!(item.at(at.scope()), Some(at));
                assert_eq!(at.item(), item);
            }
            assert_eq!(item.at(Area::DekuTree.into()), None);
        }
        assert_eq!(TrickItem::from_word("fake-item"), None);
    }

    #[test]
    fn a_place_is_a_toggle_its_item_turns_on() {
        for at in TrickAt::ALL {
            let (item, d) = (at.item(), def(at.setting()));
            assert_eq!(d.parent, Some(item.everywhere), "{}", d.id);
            assert_eq!(d.section, item.section.section, "{}", d.id);
            let place = d.label.strip_prefix(def(item.everywhere).label);
            let place = place.and_then(|rest| rest.strip_prefix(": "));
            assert!(place.is_some_and(|p| !p.is_empty()), "{}", d.label);
        }
    }

    #[test]
    fn an_items_own_toggle_still_means_every_place() {
        for item in ITEMS {
            let saved = json!({ item.everywhere.word(): true });
            let mut settings: Settings = serde_json::from_value(saved.clone()).unwrap();
            upgrade(&mut settings, SettingsVersion::CURRENT);
            assert_eq!(serde_json::to_value(&settings).unwrap(), saved);
            let on = words_on(&settings);
            assert!(on.has(item.everywhere));
            for at in TrickAt::ALL {
                assert_eq!(on.has(at.setting()), at.item() == item, "{at:?}");
            }
        }
    }

    #[test]
    fn one_place_turns_on_nothing_else() {
        for at in TrickAt::ALL {
            let on = words_on(&Settings::new().with(at.setting(), true));
            assert!(!on.has(at.item().everywhere));
            for other in TrickAt::ALL {
                assert_eq!(on.has(other.setting()), other == at, "{other:?}");
            }
        }
    }
}
