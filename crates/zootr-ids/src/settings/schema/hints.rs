//! The hint settings: what the gossip stones and everyone else who talks say
//! of the seed.

use super::*;

/// The hints: how the stones pick theirs, and who else tells.
pub(super) fn hint_defs() -> Vec<SettingDef> {
    vec![
        choice(
            Setting::Hints,
            place::GOSSIP_STONES,
            "Gossip Stone Hints",
            "What each gossip stone tells Link when he reads it. With a pick other than Off, its line names where an item Link needs is, with no first-read talk and no closing rumor. Off, the stones read as in the game: the Mask of Truth, then small talk",
            StoneHints::label,
        ),
        unless(
            StoneHints::Off,
            choice(
                Setting::HintDistribution,
                place::GOSSIP_STONES,
                "Hint Distribution",
                "Which items the gossip stones name. Everything draws from every shuffled check, junk included. Needed draws from the checks holding an item some rule asks for. Way of the Hero draws only from the items Link must find to win, the earliest first. No two stones say the same thing until the hints run out",
                HintDistribution::label,
            ),
        ),
        unless(
            StoneHints::Off,
            choice(
                Setting::HintClarity,
                place::GOSSIP_STONES,
                "Hint Clarity",
                "How closely a gossip stone says where an item is. With Area, \"They say that Kokiri Forest hides the item\". With Check, it names the check too, as the tracker does: \"They say that Midos Top Right Chest in Kokiri Forest hides the item\"",
                HintClarity::label,
            ),
        ),
        // The distribution waits on the stones speaking, so this does too.
        unless(
            HintDistribution::TheWay,
            number(
                Setting::BarrenHints,
                place::GOSSIP_STONES,
                "Barren Hints",
                "How many gossip stones name an area where nothing Link needs is hidden, taken out of the 40 stones. Each stone says \"They say that Kokiri Forest hides nothing you need\" and no area is named twice. An area counts as barren when none of its checks is on the Way of the Hero. Fewer areas than the count leave their stones naming items. 0 leaves every stone naming an item",
                (0, 10, 1),
                0,
            ),
        ),
        and_unless(
            HintDistribution::TheWay,
            any_of(
                &[
                    Requires::not(DungeonEntrances::Off),
                    Requires::on(Setting::ShuffleOverworldEntrances),
                ],
                number(
                    Setting::EntranceHints,
                    place::GOSSIP_STONES,
                    "Entrance Hints",
                    "How many gossip stones say where a shuffled entrance leads, taken out of the 40 stones. Each stone says \"They say the way from Kokiri Forest to the Lost Woods now leads to Lake Hylia\", and no entrance is named twice. A way and its way back share one stone, unless entrances are decoupled. Two entrances between the same two areas are never named, nor one moved to another door of the area it led to. 0 leaves every stone naming something else",
                    (0, 10, 1),
                    0,
                ),
            ),
        ),
        toggle(
            Setting::TenTokenHint,
            place::REWARD_HINTS,
            "10 Token Reward Hint",
            "The cursed son freed at 10 tokens names what this seed's 10 token reward is. Off, he reads as in the game",
        ),
        toggle(
            Setting::TwentyTokenHint,
            place::REWARD_HINTS,
            "20 Token Reward Hint",
            "The cursed son freed at 20 tokens names what this seed's 20 token reward is. Off, he reads as in the game",
        ),
        toggle(
            Setting::ThirtyTokenHint,
            place::REWARD_HINTS,
            "30 Token Reward Hint",
            "The cursed son freed at 30 tokens names what this seed's 30 token reward is. Off, he reads as in the game",
        ),
        toggle(
            Setting::FortyTokenHint,
            place::REWARD_HINTS,
            "40 Token Reward Hint",
            "The cursed son freed at 40 tokens names what this seed's 40 token reward is. Off, he reads as in the game",
        ),
        toggle(
            Setting::FiftyTokenHint,
            place::REWARD_HINTS,
            "50 Token Reward Hint",
            "The cursed son freed at 50 tokens names what this seed's 50 token reward is. Off, he reads as in the game",
        ),
        toggle(
            Setting::HundredTokenHint,
            place::REWARD_HINTS,
            "100 Token Reward Hint",
            "The rich man's last handover names what this seed's 100 token reward is. Off, it reads as in the game",
        ),
        requires(
            Setting::NpcGifts,
            toggle(
                Setting::MaskShopHint,
                place::REWARD_HINTS,
                "Mask Shop Hint",
                "The sign in the Happy Mask Shop names what this seed's two Deku Theater rewards are, the Skull Mask's and the Mask of Truth's. Off, it reads as in the game",
            ),
        ),
        toggle(
            Setting::DampesDiary,
            place::ITEM_HINTS,
            "Dampe's Diary Hint",
            "The page of the gravekeeper's diary that describes his keepsake names where this seed's Hookshot is, in every age. Off, the page reads as in the game",
        ),
        any_of(
            &[Requires::is(DoorOfTime::Closed)],
            toggle(
                Setting::AltarHint,
                place::ITEM_HINTS,
                "Altar Legend Hint",
                "Each line of the Temple of Time legend names where this seed's medallion for that sage is. Sheik tells the legend in Link's first adult scene, which only a Closed Door of Time plays, so the hint needs that. Skip Cutscenes leaves the scene in while this is on. Off, the legend reads as in the game",
            ),
        ),
        toggle(
            Setting::ZeldaLightArrowsHint,
            place::ITEM_HINTS,
            "Zelda's Light Arrows Hint",
            "Zelda's offer in the Temple of Time names where this seed's Light Arrows are. Skip Cutscenes leaves the scene in while this is on. Off, she offers them as in the game",
        ),
        toggle(
            Setting::GanondorfHint,
            place::ITEM_HINTS,
            "Ganondorf Hint",
            "Ganondorf's last word in the Temple of Time names where this seed's Light Arrows are. Skip Cutscenes leaves the scene in while this is on. Off, he speaks as in the game",
        ),
        toggle(
            Setting::OcarinaOfTimeHint,
            place::ITEM_HINTS,
            "Ocarina of Time Hint",
            "Zelda's memory in the Temple of Time names where this seed's Ocarina of Time is. Skip Cutscenes leaves the scene in while this is on. Off, she speaks as in the game",
        ),
        toggle(
            Setting::MidoHint,
            place::ITEM_HINTS,
            "Mido's Kokiri Sword Hint",
            "Mido's block at the Deku Tree names where this seed's Kokiri Sword is. He says it once, the first time Link talks to him. Skip Cutscenes leaves the Great Deku Tree's meeting in while this is on, as Mido is past the line without it. Off, he blocks as in the game",
        ),
        toggle(
            Setting::BiggoronHint,
            place::ITEM_HINTS,
            "Biggoron Hint",
            "Biggoron's handover at the summit names where this seed's Biggoron Sword is. Off, he hands it over as in the game",
        ),
        requires(
            Setting::Songs,
            toggle(
                Setting::StoneBirdHint,
                place::ITEM_HINTS,
                "Stone Bird Hint",
                "The stone bird over Hyrule Castle's gate tells the hour, then names where this seed's Sun's Song is. Off, it only tells the hour, as in the game",
            ),
        ),
        toggle(
            Setting::BossDoorHints,
            place::ITEM_HINTS,
            "Boss Door Hints",
            "A chained boss door Link has no key for can be checked. It names the boss key that opens it, then where this seed's waits, or the key ring it's on. A key in its own chest has no place named. Ganon's Castle's says so when a goal gives its key. Off, the doors say nothing, as in the game",
        ),
    ]
}
