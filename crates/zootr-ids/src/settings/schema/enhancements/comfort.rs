//! The Comfort section: fewer stops, pop-ups and waits.

use crate::settings::{ChestSize, Place, Role, Setting, SettingDef, place, schema};

use super::ENHANCEMENTS_GROUP;

pub(crate) const COMFORT_PLACE: Place = place::rows(
    Role::Extras,
    ENHANCEMENTS_GROUP,
    "Comfort",
    "Fewer stops, pop-ups and waits",
);

/// Each comfort, in the order the panel shows them.
pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        schema::toggle(
            Setting::SkipCutscenes,
            COMFORT_PLACE,
            "Skip Cutscenes",
            "Skips every cutscene that only plays, from the opening movie to each area's first look, and Kaepora Gaebora's talks. His rides still take Link where he offers. One that gives an item, sets a flag or moves Link still plays, and so does one that tells a hint that's on",
        ),
        schema::toggle(
            Setting::Menus,
            COMFORT_PLACE,
            "Menus Open",
            "Menu pages skip their guide pop-up the first time they fill, and the challenge tapestry is open from the start, without the reveal it plays the first time it opens",
        ),
        schema::toggle(
            Setting::NoTutorials,
            COMFORT_PLACE,
            "No Tutorials",
            "Every guide screen counts as already shown, so none pops up the first time, such as the Echo Gem's in the House of Skulltula. The Great Fairy's guide still shows",
        ),
        schema::always(schema::toggle(
            Setting::NoPickupTexts,
            COMFORT_PLACE,
            "No Pickup Texts",
            "Recovery hearts, fairies, rupees, magic jars, arrows and Deku seeds count as picked up before, so the first one doesn't stop Link with its get text. Always on in a randomizer, where junk opens no window from a chest, a gift, a shop or a sign either",
        )),
        schema::base(
            schema::choice(
                Setting::ChestSize,
                COMFORT_PLACE,
                "Chest Size",
                "All small makes every big chest a small one, which opens without the big chest's long animation. Matches contents makes a chest big when it holds an item the seed needs, the boss key chest when it holds a boss key, and small otherwise. What a chest holds doesn't change",
                ChestSize::label,
            ),
            ChestSize::Vanilla,
        )
        .all_at(ChestSize::Matches),
        schema::toggle(
            Setting::ChestLooks,
            COMFORT_PLACE,
            "Chest Looks Match Contents",
            "A chest's metal turns gold when it holds an item the seed needs, or its dungeon's color when it holds a key. A chest holding a Gold Skulltula token is stained dark with a skull, and one holding a heart is tinted rose with a heart. A Spiritual Stone or a medallion lies in a big chest of pearl and gold. A soul's chest is midnight blue and silver with a spirit on it, and a boss's soul has the grandest one. Anything else looks as it always does. Works with every Chest Size",
        ),
        schema::toggle(
            Setting::QuietNavi,
            COMFORT_PLACE,
            "Quiet Navi",
            "Navi never stops Link to talk on her own: the Lost Woods warning, dungeon and quest tips, reminders, and her lines on arriving somewhere and on reading a sign or note. Hints you ask her for, what she says while Link talks to someone, and the menus she asks (a bed's) still work",
        ),
        schema::toggle(
            Setting::OneTapSongs,
            COMFORT_PLACE,
            "One-Tap Songs",
            "With the ocarina out and the songbook open (hold ZL), Y on a song plays it, as if Link had entered its notes. A still plays its preview",
        ),
        schema::toggle(
            Setting::HookshotSelect,
            COMFORT_PLACE,
            "Hookshot Select",
            "Holding both the Hookshot and the Longshot, Link picks which one to fire: A on its pause menu slot, then left or right, or its own entry in Quick Swap. For testing what the Hookshot alone reaches",
        ),
        schema::toggle(
            Setting::KeepProgress,
            COMFORT_PLACE,
            "Continue Keeps Progress",
            "After a Game Over, Try Again puts Link back in the area with everything he has found. Off, it loads the last save, and anything since is lost",
        ),
        schema::toggle(
            Setting::KeyColors,
            COMFORT_PLACE,
            "Keys in Dungeon Colors",
            "Each dungeon's keys have a color of their own. Shuffled keys always do",
        ),
        schema::toggle(
            Setting::MenuCycling,
            COMFORT_PLACE,
            "Pick Masks and Trade Items",
            "Holding several masks or trade items, Link picks which one to use: A on their pause menu slot, then left or right, or Quick Swap. Always on in a randomizer, where he can hold several at once",
        ),
        schema::toggle(
            Setting::RandomizerTab,
            COMFORT_PLACE,
            "Randomizer Tab",
            "A tab in the − menu that tracks the checks of each area",
        ),
        schema::always(schema::toggle(
            Setting::ReturnToStart,
            COMFORT_PLACE,
            "Return to Start",
            "Warp (N64), on the pause menu's System page, takes Link back to where he starts, or to the entrance of the dungeon he's in. A card tells a new game about it. Always on in a randomizer, where he can get stuck",
        )),
    ]
}
