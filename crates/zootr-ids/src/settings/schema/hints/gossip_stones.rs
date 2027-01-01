//! The Gossip Stones section: what gossip stones tell Link.

use crate::settings::{
    self, DungeonEntrances, HintClarity, HintDistribution, Place, Requires, Role, Setting,
    SettingDef, StoneHints, place,
};

use super::HINTS_GROUP;

pub(crate) const GOSSIP_STONES_PLACE: Place = place::rows(
    Role::Shuffles,
    HINTS_GROUP,
    "Gossip Stones",
    "What gossip stones tell Link",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::choice(
            Setting::Hints,
            GOSSIP_STONES_PLACE,
            "Gossip Stone Hints",
            "What each gossip stone tells Link when he reads it. With a pick other than Off, its line names where an item Link needs is, with no first-read talk and no closing rumor. Off, the stones read as in the game: the Mask of Truth, then small talk",
            StoneHints::label,
        )
        .all_at(StoneHints::Always),
        settings::unless(
            StoneHints::Off,
            settings::choice(
                Setting::HintDistribution,
                GOSSIP_STONES_PLACE,
                "Hint Distribution",
                "Which items the gossip stones name. Everything draws from every shuffled check, junk included. Needed draws from the checks holding an item some rule asks for. Way of the Hero draws only from the items Link must find to win, the earliest first. No two stones say the same thing until the hints run out",
                HintDistribution::label,
            ),
        ),
        settings::unless(
            StoneHints::Off,
            settings::choice(
                Setting::HintClarity,
                GOSSIP_STONES_PLACE,
                "Hint Clarity",
                "How closely a gossip stone says where an item is. With Area, \"They say that Kokiri Forest hides the item\". With Check, it names the check too, as the tracker does: \"They say that Midos Top Right Chest in Kokiri Forest hides the item\"",
                HintClarity::label,
            ),
        ),
        // The distribution waits on the stones speaking, so this does too.
        settings::unless(
            HintDistribution::TheWay,
            settings::number(
                Setting::BarrenHints,
                GOSSIP_STONES_PLACE,
                "Barren Hints",
                "How many gossip stones name an area where nothing Link needs is hidden, taken out of the 40 stones. Each stone says \"They say that Kokiri Forest hides nothing you need\" and no area is named twice. An area counts as barren when none of its checks is on the Way of the Hero. Fewer areas than the count leave their stones naming items. 0 leaves every stone naming an item",
                (0, 10, 1),
                0,
            ),
        ),
        settings::and_unless(
            HintDistribution::TheWay,
            settings::any_of(
                &[
                    Requires::not(DungeonEntrances::Off),
                    Requires::on(Setting::ShuffleOverworldEntrances),
                ],
                settings::number(
                    Setting::EntranceHints,
                    GOSSIP_STONES_PLACE,
                    "Entrance Hints",
                    "How many gossip stones say where a shuffled entrance leads, taken out of the 40 stones. Each stone says \"They say the way from Kokiri Forest to the Lost Woods now leads to Lake Hylia\", and no entrance is named twice. A way and its way back share one stone, unless entrances are decoupled. Two entrances between the same two areas are never named, nor one moved to another door of the area it led to. 0 leaves every stone naming something else",
                    (0, 10, 1),
                    0,
                ),
            ),
        ),
    ]
}
