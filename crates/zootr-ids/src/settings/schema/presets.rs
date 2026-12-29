//! The presets' toggles: what a new game starts with open or done. What each
//! one edits is `presets`'.

use super::*;

/// Each preset's toggle, the sections as [`ORDER`] sorts them.
pub(super) fn preset_defs() -> Vec<SettingDef> {
    // Ruto in Jabu-Jabu turns these on too.
    let ruto = |def| SettingDef {
        parent: Some(Setting::RutoInJabu),
        ..def
    };
    vec![
        toggle(
            Setting::OpenForestAdult,
            place::AREA_ACCESS,
            "Open Forest (Adult)",
            "Adult Mido stops blocking the way through the Lost Woods, so adult Link gets past him without Saria's Song",
        ),
        toggle(
            Setting::KakarikoGate,
            place::AREA_ACCESS,
            "Kakariko Gate Open",
            "The Kakariko gate guard has already seen Zelda's letter, so the Death Mountain trail is open from the start",
        ),
        toggle(
            Setting::KakarikoGateLetter,
            place::AREA_ACCESS,
            "Kakariko Gate Opens With the Letter",
            "The Kakariko gate and the Happy Mask Shop open as soon as Link has Zelda's Letter, wherever he got it, without showing it to the guard",
        ),
        ruto(toggle(
            Setting::KingZoraMoved,
            place::AREA_ACCESS,
            "King Zora Moved",
            "King Zora has read Ruto's letter and stands aside for child Link, as he does once he's shown it. Ruto's Letter becomes an empty bottle, shuffled from its spot at the bottom of the lake",
        )),
        ruto(toggle(
            Setting::JabuOpen,
            place::AREA_ACCESS,
            "Jabu-Jabu Open",
            "Jabu-Jabu's mouth is open, so child Link walks in without giving him a fish",
        )),
        toggle(
            Setting::RutoInJabu,
            place::AREA_ACCESS,
            "Ruto in Jabu-Jabu",
            "Ruto has already met Link and fallen through the first room's floor, so she waits below it. King Zora has moved and Jabu-Jabu's mouth is open",
        ),
        toggle(
            Setting::OpenWaterfall,
            place::AREA_ACCESS,
            "Zora's River Waterfall Open",
            "The waterfall at the end of Zora's River already stands split, so Link reaches Zora's Domain without Zelda's Lullaby",
        ),
        toggle(
            Setting::AdultDekuTree,
            place::AREA_ACCESS,
            "Adult Deku Tree",
            "The debris in front of the Deku Tree's mouth is gone, so adult Link walks in and out",
        ),
        toggle(
            Setting::LakeRefilled,
            place::AREA_ACCESS,
            "Lake Hylia Refilled",
            "Adult Link finds Lake Hylia full, without beating Morpha. Zora's Domain and the tunnel to it stay frozen until he does, unless Zora's Domain Thawed is on",
        ),
        toggle(
            Setting::ZorasDomainThawed,
            place::AREA_ACCESS,
            "Zora's Domain Thawed",
            "Adult Link finds Zora's Domain, its river and its fountain thawed, without beating Morpha. King Zora isn't frozen and the shop is open. Lake Hylia stays drained until Morpha falls, unless Lake Hylia Refilled is on",
        ),
        toggle(
            Setting::EarlyFireArrows,
            place::AREA_ACCESS,
            "Early Fire Arrows",
            "It doesn't rain on adult Link's Lake Hylia, and an arrow at the rising sun brings the Fire Arrows check without beating Morpha. Link still needs a way to the small island it lands on",
        ),
        // Opens the way, as its section says, and is on with every shuffle.
        SettingDef {
            shuffles: true,
            ..toggle(
                Setting::DungeonShortcuts,
                place::AREA_ACCESS,
                "Dungeon Shortcuts Open",
                "The ways to each boss that a dungeon opens as it's played are open from the start, in the Deku Tree, Dodongo's Cavern and the Forest, Fire, Shadow and Spirit Temples. Boss doors stay locked",
            )
        },
        toggle(
            Setting::SkipCutscenes,
            place::COMFORT,
            "Skip Cutscenes",
            "Skips every cutscene that only plays, from the opening movie to each area's first look, and Kaepora Gaebora's talks. His rides still take Link where he offers. One that gives an item, sets a flag or moves Link still plays, and so does one that tells a hint that's on",
        ),
        toggle(
            Setting::Menus,
            place::COMFORT,
            "Menus Open",
            "Menu pages skip their guide pop-up the first time they fill, and the challenge tapestry is open from the start, without the reveal it plays the first time it opens",
        ),
        toggle(
            Setting::NoTutorials,
            place::COMFORT,
            "No Tutorials",
            "Every guide screen counts as already shown, so none pops up the first time, such as the Echo Gem's in the House of Skulltula. The Great Fairy's guide still shows",
        ),
        always(toggle(
            Setting::NoPickupTexts,
            place::COMFORT,
            "No Pickup Texts",
            "Recovery hearts, fairies, rupees, magic jars, arrows and Deku seeds count as picked up before, so the first one doesn't stop Link with its get text. Always on in a randomizer, where junk opens no window from a chest, a gift, a shop or a sign either",
        )),
        toggle(
            Setting::MaskQuestDone,
            place::TIME_SAVERS,
            "Mask Quest Done",
            "Link has sold every mask for the Happy Mask Shop, and starts with all eight to keep",
        ),
    ]
}
