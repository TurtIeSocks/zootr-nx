//! The Reward Hints section: who says what a reward is before Link earns it.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::HINTS_GROUP;

pub(crate) const REWARD_HINTS_PLACE: Place = place::rows(
    Role::Shuffles,
    HINTS_GROUP,
    "Reward Hints",
    "Who says what a reward is before Link earns it",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::TenTokenHint,
            REWARD_HINTS_PLACE,
            "10 Token Reward Hint",
            "The cursed son freed at 10 tokens names what this seed's 10 token reward is. Off, he reads as in the game",
        ),
        settings::toggle(
            Setting::TwentyTokenHint,
            REWARD_HINTS_PLACE,
            "20 Token Reward Hint",
            "The cursed son freed at 20 tokens names what this seed's 20 token reward is. Off, he reads as in the game",
        ),
        settings::toggle(
            Setting::ThirtyTokenHint,
            REWARD_HINTS_PLACE,
            "30 Token Reward Hint",
            "The cursed son freed at 30 tokens names what this seed's 30 token reward is. Off, he reads as in the game",
        ),
        settings::toggle(
            Setting::FortyTokenHint,
            REWARD_HINTS_PLACE,
            "40 Token Reward Hint",
            "The cursed son freed at 40 tokens names what this seed's 40 token reward is. Off, he reads as in the game",
        ),
        settings::toggle(
            Setting::FiftyTokenHint,
            REWARD_HINTS_PLACE,
            "50 Token Reward Hint",
            "The cursed son freed at 50 tokens names what this seed's 50 token reward is. Off, he reads as in the game",
        ),
        settings::toggle(
            Setting::HundredTokenHint,
            REWARD_HINTS_PLACE,
            "100 Token Reward Hint",
            "The rich man's last handover names what this seed's 100 token reward is. Off, it reads as in the game",
        ),
        settings::requires(
            Setting::NpcGifts,
            settings::toggle(
                Setting::MaskShopHint,
                REWARD_HINTS_PLACE,
                "Mask Shop Hint",
                "The sign in the Happy Mask Shop names what this seed's two Deku Theater rewards are, the Skull Mask's and the Mask of Truth's. Off, it reads as in the game",
            ),
        ),
    ]
}
