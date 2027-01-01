//! The Both Ages section: a toggle for each item only one Link can use. What
//! each one opens is `ageless`'s.

use crate::settings::{Place, Role, Setting, SettingDef, place, schema};

use super::LOGIC_GROUP;

pub const BOTH_AGES_PLACE: Place = place::rows(
    Role::Abilities,
    LOGIC_GROUP,
    "Both Ages",
    "Items either Link can use",
);

/// Every Both Ages toggle, in the order the app shows them. The Hylian
/// Shield and Blue Fire have none: the game lets both ages use them.
pub(super) fn defs() -> Vec<SettingDef> {
    let both = |id, label, about| schema::toggle(id, BOTH_AGES_PLACE, label, about);
    vec![
        both(
            Setting::BothAgesKokiriSword,
            "Kokiri Sword",
            "Adult Link can wield the Kokiri Sword",
        ),
        both(
            Setting::BothAgesMasterSword,
            "Master Sword",
            "Child Link can wield the Master Sword",
        ),
        both(
            Setting::BothAgesGiantsKnife,
            "Giant's Knife",
            "Child Link can wield the Giant's Knife, whole or broken",
        ),
        both(
            Setting::BothAgesBiggoronSword,
            "Biggoron's Sword",
            "Child Link can wield Biggoron's Sword",
        ),
        both(
            Setting::BothAgesDekuShield,
            "Deku Shield",
            "Adult Link can carry the Deku Shield",
        ),
        both(
            Setting::BothAgesMirrorShield,
            "Mirror Shield",
            "Child Link can carry the Mirror Shield. Only adult Link aims it at light",
        ),
        both(
            Setting::BothAgesBow,
            "Bow",
            "Child Link can shoot the Bow, with its fire, ice and light arrows",
        ),
        both(
            Setting::BothAgesSlingshot,
            "Slingshot",
            "Adult Link can shoot the Slingshot",
        ),
        both(
            Setting::BothAgesHammer,
            "Megaton Hammer",
            "Child Link can swing the Megaton Hammer",
        ),
        both(
            Setting::BothAgesHookshot,
            "Hookshot",
            "Child Link can fire the Hookshot",
        ),
        both(
            Setting::BothAgesLongshot,
            "Longshot",
            "Child Link can fire the Longshot",
        ),
        both(
            Setting::BothAgesBoomerang,
            "Boomerang",
            "Adult Link can throw the Boomerang",
        ),
        both(
            Setting::BothAgesDekuSticks,
            "Deku Sticks",
            "Adult Link can swing Deku Sticks",
        ),
        both(
            Setting::BothAgesIronBoots,
            "Iron Boots",
            "Child Link can wear the Iron Boots",
        ),
        both(
            Setting::BothAgesHoverBoots,
            "Hover Boots",
            "Child Link can wear the Hover Boots",
        ),
        both(
            Setting::BothAgesZoraTunic,
            "Zora Tunic",
            "Child Link can wear the Zora Tunic, his own tunic in its blue",
        ),
        both(
            Setting::BothAgesGoronTunic,
            "Goron Tunic",
            "Child Link can wear the Goron Tunic, his own tunic in its red",
        ),
        both(
            Setting::BothAgesSilverGauntlets,
            "Silver Gauntlets",
            "Child Link can wear the Silver Gauntlets, and lift and push what adult Link does",
        ),
        both(
            Setting::BothAgesGoldenGauntlets,
            "Golden Gauntlets",
            "Child Link can wear the Golden Gauntlets, and lift and push what adult Link does",
        ),
    ]
}
