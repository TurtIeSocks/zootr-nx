//! The World section: which places and things in the world give a check.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::SHUFFLES_GROUP;

pub(crate) const WORLD_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "World",
    "Which places and things in the world give a check",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::Chests,
            WORLD_PLACE,
            "Chests",
            "Each chest is a check, Dampe's race and the Treasure Chest Game's prize included. Off, a chest holds what it always does and the other checks shuffle among themselves, though a starting item's chest holds the Starting Item Filler",
        ),
        settings::toggle(
            Setting::Freestanding,
            WORLD_PLACE,
            "Freestanding Heart Pieces",
            "The fourteen heart pieces lying out in the world are checks. One that holds something else shows it, spinning where the piece was",
        ),
        settings::toggle(
            Setting::LooseItems,
            WORLD_PLACE,
            "Loose Items",
            "Every rupee and Recovery Heart lying loose in the world is a check, and so are the Deku Nut, Seed and Stick on Lake Hylia's bed. Each is taken once, as in the game. One that holds something else shows it where the rupee or heart was",
        ),
        settings::toggle(
            Setting::ButterflyFairies,
            WORLD_PLACE,
            "Butterfly Fairies",
            "Each butterfly that turns into a fairy is a check. Hold out a Deku Stick near it, as you do now, and it turns into what it holds instead of a fairy",
        ),
        settings::toggle(
            Setting::Fairies,
            WORLD_PLACE,
            "Fairies",
            "Each fairy is a check: the loose ones, those at fairy fountains, and those a song calls from a Gossip Stone, a song spot or a bean sprout. It wears the item it holds, and Link gets it by touching it",
        ),
        settings::toggle(
            Setting::Cows,
            WORLD_PLACE,
            "Cows",
            "Each of the eight cows gives a check once, for Epona's Song. After that it gives milk, which still needs a bottle",
        ),
        settings::toggle(
            Setting::Signs,
            WORLD_PLACE,
            "Signs",
            "Each sign, plaque and stone tablet Link can read gives a check the first time he reads it, like the signposts all over Kokiri Forest and the plaques in the Shadow Temple. Cutting a sign doesn't take its check away. Goron City's cut-the-right-signs puzzle and the royal family's headstone stay as they are",
        ),
        settings::toggle(
            Setting::Fishsanity,
            WORLD_PLACE,
            "Fishsanity",
            "Each of the fishing pond's 19 fish is a check at each age, 38 in all: the first time Link lands that fish, kept or let go. After that it bites as before, and the size prizes stay as they are",
        ),
        settings::toggle(
            Setting::MasterSwordShuffle,
            WORLD_PLACE,
            "Master Sword",
            "The pedestal holds an item from the pool, and the Master Sword can turn up anywhere. Pulling or returning the sword still travels through time without it. Adult Link without it has no sword",
        ),
        settings::toggle(
            Setting::GoldSkulltulas,
            WORLD_PLACE,
            "Gold Skulltulas",
            "Each of the 100 Gold Skulltulas drops a check when killed. A token for each goes in the pool, so the House of Skulltula still counts them. Logic wants the Boomerang or Hookshot for every one",
        ),
        settings::toggle(
            Setting::MergeAges,
            WORLD_PLACE,
            "Merge Child and Adult Checks",
            "A pot, rock, sign and the like that stands in the same spot for child and adult Link is one check, not two. Either age can get it, and then it's done for both. Off, each age's is a check of its own",
        ),
    ]
}
