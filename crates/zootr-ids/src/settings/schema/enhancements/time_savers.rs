//! The Time Savers section: shorter minigames, waits and collections.

use crate::settings::{self, BIG_POES, CUCCOS, Place, Role, Setting, SettingDef, place};

use super::ENHANCEMENTS_GROUP;

pub(crate) const TIME_SAVERS_PLACE: Place = place::rows(
    Role::Extras,
    ENHANCEMENTS_GROUP,
    "Time Savers",
    "Shorter minigames, waits and collections",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::MaskQuestDone,
            TIME_SAVERS_PLACE,
            "Mask Quest Done",
            "Link has sold every mask for the Happy Mask Shop, and starts with all eight to keep",
        ),
        settings::toggle(
            Setting::FastFishing,
            TIME_SAVERS_PLACE,
            "Fast Fishing",
            "At the fishing pond, a hooked fish tires at once and never gets loose, so it reels straight in",
        ),
        settings::toggle(
            Setting::FishingAnySize,
            TIME_SAVERS_PLACE,
            "Any Fish Wins",
            "Any fish you keep wins the prize",
        ),
        settings::toggle(
            Setting::DampeFirstDig,
            TIME_SAVERS_PLACE,
            "Dampe's First Dig",
            "The first paid dig finds the prize. No extra fee",
        ),
        settings::number(
            Setting::AnjuCuccoCount,
            TIME_SAVERS_PLACE,
            "Anju's Cucco Count",
            "How many of her seven cuccos Anju needs in the pen before she gives her check. At 7, she wants them all, as in the game",
            (1, CUCCOS, 1),
            CUCCOS,
        )
        .all_to(1),
        settings::toggle(
            Setting::BowlingAllPrizes,
            TIME_SAVERS_PLACE,
            "All Bowling Prizes on One Win",
            "The first win gives all three prizes",
        ),
        settings::toggle(
            Setting::MemoryGameOneRound,
            TIME_SAVERS_PLACE,
            "One Round of Skull Kid's Game",
            "Repeat one round of notes for the prize",
        ),
        settings::toggle(
            Setting::FastTheater,
            TIME_SAVERS_PLACE,
            "Fast Deku Theater",
            "Standing on the stage in the Skull Mask or the Mask of Truth gives its check at once",
        ),
        settings::toggle(
            Setting::FastSongs,
            TIME_SAVERS_PLACE,
            "Fast Songs",
            "A song Link plays takes effect as soon as its last note is in, with no replay",
        ),
        settings::number(
            Setting::BigPoeCount,
            TIME_SAVERS_PLACE,
            "Big Poe Count",
            "How many Big Poes the Poe collector buys before he gives his last check. At 10, his first comes with the fifth and his last with the tenth, as in the game. At 5 or fewer, both come at once",
            (1, BIG_POES, 1),
            BIG_POES,
        )
        .all_to(1),
        settings::toggle(
            Setting::ChestGameSureWin,
            TIME_SAVERS_PLACE,
            "Sure Win at the Treasure Chest Game",
            "Every room's chests both hold the key",
        ),
        settings::toggle(
            Setting::TalonOneCucco,
            TIME_SAVERS_PLACE,
            "One Super Cucco",
            "Talon's game ends at the first super cucco found",
        ),
        settings::toggle(
            Setting::SkipEponaRace,
            TIME_SAVERS_PLACE,
            "Skip Epona's Race",
            "Epona is already won from Ingo, so Link rides her once he has Epona's Song. Malon still teaches her song",
        ),
        settings::toggle(
            Setting::BiggoronNoClock,
            TIME_SAVERS_PLACE,
            "Biggoron Keeps No Clock",
            "His sword is ready as soon as Link brings the Claim Check, and the mushroom, frog and eye drops never spoil",
        ),
        settings::toggle(
            Setting::OwlAlwaysFlies,
            TIME_SAVERS_PLACE,
            "Kaepora Always Flies",
            "Kaepora Gaebora on Death Mountain's summit offers his flight down to Kakariko whatever Link holds. Off, he offers it only once Link has Din's Fire",
        ),
    ]
}
