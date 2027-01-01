//! The Item Hints section: who says where an item is.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::HINTS_GROUP;

pub(crate) const ITEM_HINTS_PLACE: Place = place::rows(
    Role::Shuffles,
    HINTS_GROUP,
    "Item Hints",
    "Who says where an item is",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::DampesDiary,
            ITEM_HINTS_PLACE,
            "Dampe's Diary Hint",
            "The page of the gravekeeper's diary that describes his keepsake names where this seed's Hookshot is, in every age. Off, the page reads as in the game",
        ),
        settings::toggle(
            Setting::AltarHint,
            ITEM_HINTS_PLACE,
            "Altar Hint",
            "The altar in the Temple of Time names where this seed's Spiritual Stones and Song of Time are for child Link, and its medallions for adult Link, a page for each after its own words. Off, it reads as in the game",
        ),
        settings::toggle(
            Setting::SheikLightArrowsHint,
            ITEM_HINTS_PLACE,
            "Sheik's Light Arrows Hint",
            "Sheik stands in the entrance hall of Ganon's Castle and names where this seed's Light Arrows are. With Sheik's soul shuffled, only once it's found. Off, or with nowhere to name, nobody is there, as in the game",
        ),
        settings::toggle(
            Setting::OcarinaOfTimeHint,
            ITEM_HINTS_PLACE,
            "Ocarina of Time Hint",
            "Zelda names where this seed's Ocarina of Time is when Link asks her about it in the castle courtyard. Once she has fled, the wounded soldier in the Market does. Off, both speak as in the game",
        ),
        settings::toggle(
            Setting::MidoHint,
            ITEM_HINTS_PLACE,
            "Mido's Kokiri Sword Hint",
            "Mido names where this seed's Kokiri Sword is each time child Link talks to him. Off, he speaks as in the game",
        ),
        settings::toggle(
            Setting::BiggoronHint,
            ITEM_HINTS_PLACE,
            "Biggoron Hint",
            "Biggoron's handover at the summit names where this seed's Biggoron Sword is. Off, he hands it over as in the game",
        ),
        settings::requires(
            Setting::Songs,
            settings::toggle(
                Setting::StoneBirdHint,
                ITEM_HINTS_PLACE,
                "Stone Bird Hint",
                "The stone bird over Hyrule Castle's gate tells the hour, then names where this seed's Sun's Song is. Off, it only tells the hour, as in the game",
            ),
        ),
        settings::toggle(
            Setting::BossDoorHints,
            ITEM_HINTS_PLACE,
            "Boss Door Hints",
            "A chained boss door Link has no key for can be checked. It names the boss key that opens it, then where this seed's waits, or the key ring it's on. A key in its own chest has no place named. Ganon's Castle's says so when a goal gives its key. Off, the doors say nothing, as in the game",
        ),
    ]
}
