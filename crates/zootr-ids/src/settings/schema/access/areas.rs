//! The access.areas' toggles: what a new game starts with open or done. What each
//! one edits is `access.areas`'.

use crate::settings::{
    self, AdultJabu, DoorOfTime, GerudoFortress, OpenForest, Place, Role, Setting, SettingDef,
    place, schema,
};

use super::ACCESS_GROUP;

pub(crate) const AREA_PLACE: Place = place::rows(
    Role::Rules,
    ACCESS_GROUP,
    "Area Access",
    "What stands open from the start, and at which age",
);

/// Each area's toggle, in the order the panel shows them.
pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        schema::base(
            settings::choice(
                Setting::OpenForest,
                AREA_PLACE,
                "Open Forest",
                "Who still blocks child Link in Kokiri Forest. Closed: the Kokiri at the exit until the Great Deku Tree is done, and Mido in front of the tree until Link has a sword and a shield, as in the game. Exit Only: the exit is clear and Mido still blocks. Open: neither blocks",
                OpenForest::label,
            ),
            OpenForest::Closed,
        )
        .all_at(OpenForest::Open),
        settings::toggle(
            Setting::OpenForestAdult,
            AREA_PLACE,
            "Open Forest (Adult)",
            "Adult Mido stops blocking the way through the Lost Woods, so adult Link gets past him without Saria's Song",
        ),
        settings::toggle(
            Setting::MetZelda,
            AREA_PLACE,
            "Met Zelda",
            "Link starts having met Zelda, with her letter in hand, and Talon and Malon back at Lon Lon Ranch. Her letter's check holds the letter. Impa's check comes at the start (Zelda's Lullaby, unless Songs are shuffled), and Malon's does too when NPC gifts are shuffled. Zelda's Letter and the Weird Egg have been removed from the pool",
        ),
        settings::toggle(
            Setting::KakarikoGate,
            AREA_PLACE,
            "Kakariko Gate Open",
            "The Kakariko gate guard has already seen Zelda's letter, so the Death Mountain trail is open from the start",
        ),
        settings::toggle(
            Setting::KakarikoGateLetter,
            AREA_PLACE,
            "Kakariko Gate Opens With the Letter",
            "The Kakariko gate and the Happy Mask Shop open as soon as Link has Zelda's Letter, wherever he got it, without showing it to the guard",
        ),
        ruto(settings::toggle(
            Setting::KingZoraMoved,
            AREA_PLACE,
            "King Zora Moved",
            "King Zora has read Ruto's letter and stands aside for child Link, as he does once he's shown it. Ruto's Letter becomes an empty bottle, shuffled from its spot at the bottom of the lake",
        )),
        ruto(settings::toggle(
            Setting::JabuOpen,
            AREA_PLACE,
            "Jabu-Jabu Open",
            "Jabu-Jabu's mouth is open, so child Link walks in without giving him a fish",
        )),
        settings::toggle(
            Setting::RutoInJabu,
            AREA_PLACE,
            "Ruto in Jabu-Jabu",
            "Ruto has already met Link and fallen through the first room's floor, so she waits below it. King Zora has moved and Jabu-Jabu's mouth is open",
        ),
        schema::base(
            settings::choice(
                Setting::AdultJabuJabu,
                AREA_PLACE,
                "Adult Jabu-Jabu",
                "Jabu-Jabu waits in the frozen fountain for adult Link too, from the start or once the Water sage is done. Adult Link walks in when his mouth is open (the Jabu-Jabu open preset), but only child Link's Boomerang beats the tentacles and Barinade. With dungeon entrances shuffled, his door leads wherever it leads for child Link",
                AdultJabu::label,
            ),
            AdultJabu::Off,
        )
        .all_at(AdultJabu::Always),
        settings::toggle(
            Setting::OpenWaterfall,
            AREA_PLACE,
            "Zora's River Waterfall Open",
            "The waterfall at the end of Zora's River already stands split, so Link reaches Zora's Domain without Zelda's Lullaby",
        ),
        settings::toggle(
            Setting::AdultDekuTree,
            AREA_PLACE,
            "Adult Deku Tree",
            "The debris in front of the Deku Tree's mouth is gone, so adult Link walks in and out",
        ),
        settings::toggle(
            Setting::LakeRefilled,
            AREA_PLACE,
            "Lake Hylia Refilled",
            "Adult Link finds Lake Hylia full, without beating Morpha. Zora's Domain and the tunnel to it stay frozen until he does, unless Zora's Domain Thawed is on",
        ),
        settings::toggle(
            Setting::ZorasDomainThawed,
            AREA_PLACE,
            "Zora's Domain Thawed",
            "Adult Link finds Zora's Domain, its river and its fountain thawed, without beating Morpha. King Zora isn't frozen and the shop is open. Lake Hylia stays drained until Morpha falls, unless Lake Hylia Refilled is on",
        ),
        settings::toggle(
            Setting::EarlyFireArrows,
            AREA_PLACE,
            "Early Fire Arrows",
            "It doesn't rain on adult Link's Lake Hylia, and an arrow at the rising sun brings the Fire Arrows check without beating Morpha. Link still needs a way to the small island it lands on",
        ),
        schema::base(
            settings::choice(
                Setting::DoorOfTime,
                AREA_PLACE,
                "Door of Time",
                "How the Door of Time opens, so Link can grow up. Closed: Zelda rides out over the drawbridge once Link has met her and done what Child Story Needs asks, and the gifts she throws in the moat open it once he also has the Song of Time. He never has to play it. Song: the Song of Time alone opens it, on either ocarina, with no stones. Open: it stands open from the start. With Song or Open, Zelda and Impa stay until he's met them, and he skips Rauru, whose gift comes at the start. In a randomizer Sheik never blocks the pedestal, so he can put the sword back any time",
                DoorOfTime::label,
            ),
            DoorOfTime::Closed,
        )
        .all_at(DoorOfTime::Open),
        schema::base(
            settings::choice(
                Setting::GerudoFortress,
                AREA_PLACE,
                "Gerudo Fortress",
                "How the four carpenters in the Gerudo Fortress start. With Normal, all four are jailed, as in the game. With Fast, only the one in the 1 Torch Jail, off the fortress floor, is: the other three cells start open, their carpenters at the valley camp, and freeing the last earns the membership card. With Freed, every cell starts open and the valley bridge is up. Link starts with the membership card and the guards let him by, unless NPC gifts are shuffled: then the card can be anywhere, and the guards watch until he finds it. A cell that starts open has no thief, so her check and her key leave the pool. The cell pots stay checks",
                GerudoFortress::label,
            ),
            GerudoFortress::Normal,
        )
        .all_at(GerudoFortress::Freed),
        // Opens the way, as its section says, and is on with every shuffle.
        SettingDef {
            shuffles: true,
            ..settings::toggle(
                Setting::DungeonShortcuts,
                AREA_PLACE,
                "Dungeon Shortcuts Open",
                "The ways to each boss that a dungeon opens as it's played are open from the start, in the Deku Tree, Dodongo's Cavern and the Forest, Fire, Shadow and Spirit Temples. Boss doors stay locked",
            )
        },
    ]
}

/// Ruto in Jabu-Jabu turns these on too.
fn ruto(def: SettingDef) -> SettingDef {
    SettingDef {
        parent: Some(Setting::RutoInJabu),
        ..def
    }
}
