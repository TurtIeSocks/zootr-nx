//! The World section: which places and things in the world give a check.

use crate::settings::{FAIRIES, Place, Role, Setting, SettingDef, place, schema};

use super::SHUFFLES_GROUP;

pub(crate) const WORLD_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "World",
    "Which places and things in the world give a check",
);

/// Where each of [`FAIRIES`] is, in the same order: its label, and the words
/// that say where they are.
const FAIRY_KINDS: [(&str, &str); FAIRIES.len()] = [
    (
        "Loose Fairies",
        "lying loose in the world: the 14 at the Desert Colossus's oasis and the 16 in the Graveyard",
    ),
    (
        "Fairy Fountain Fairies",
        "of the fairy fountains, each back with every load",
    ),
    (
        "Gossip Stone Fairies",
        "a song calls up from a Gossip Stone",
    ),
    (
        "Bean Sprout Fairies",
        "Song of Storms calls up at a planted bean sprout",
    ),
    (
        "Song Spot Fairies",
        "the Sun's Song and Song of Storms call up at their own spots",
    ),
];

/// A toggle for each kind of fairy, each dealing its own on its own.
fn fairy_defs() -> impl Iterator<Item = SettingDef> {
    (FAIRIES.into_iter()).zip(FAIRY_KINDS).map(|(id, (label, about))| {
        let description = format!(
            "Each fairy {about} is a check. It wears the item it holds, and Link gets it by touching it"
        );
        schema::toggle(id, WORLD_PLACE, label, description.leak())
    })
}

pub(super) fn defs() -> Vec<SettingDef> {
    let mut defs = vec![
        schema::toggle(
            Setting::Chests,
            WORLD_PLACE,
            "Chests",
            "Each chest is a check, Dampe's race and the Treasure Chest Game's prize included. Off, a chest holds what it always does and the other checks shuffle among themselves, though a starting item's chest holds the Starting Item Filler",
        ),
        schema::toggle(
            Setting::Freestanding,
            WORLD_PLACE,
            "Freestanding Heart Pieces",
            "The fourteen heart pieces lying out in the world are checks. One that holds something else shows it, spinning where the piece was",
        ),
        schema::toggle(
            Setting::LooseItems,
            WORLD_PLACE,
            "Loose Items",
            "Every rupee and Recovery Heart lying loose in the world is a check, and so are the Deku Nut, Seed and Stick on Lake Hylia's bed. Each is taken once, as in the game. One that holds something else shows it where the rupee or heart was",
        ),
        schema::toggle(
            Setting::ButterflyFairies,
            WORLD_PLACE,
            "Butterfly Fairies",
            "Each butterfly that turns into a fairy is a check. Hold out a Deku Stick near it, as you do now, and it turns into what it holds instead of a fairy",
        ),
    ];
    defs.extend(fairy_defs());
    defs.extend([
        schema::toggle(
            Setting::Cows,
            WORLD_PLACE,
            "Cows",
            "Each of the eight cows gives a check once, for Epona's Song. After that it gives milk, which still needs a bottle",
        ),
        schema::toggle(
            Setting::Signs,
            WORLD_PLACE,
            "Signs",
            "Each sign, plaque and stone tablet Link can read gives a check the first time he reads it, like the signposts all over Kokiri Forest and the plaques in the Shadow Temple. Cutting a sign doesn't take its check away. Goron City's cut-the-right-signs puzzle and the royal family's headstone stay as they are",
        ),
        schema::toggle(
            Setting::Fishsanity,
            WORLD_PLACE,
            "Fishsanity",
            "Each of the fishing pond's 19 fish is a check at each age, 38 in all: the first time Link lands that fish, kept or let go. After that it bites as before, and the size prizes stay as they are",
        ),
        schema::toggle(
            Setting::MasterSwordShuffle,
            WORLD_PLACE,
            "Master Sword",
            "The pedestal holds an item from the pool, and the Master Sword can turn up anywhere. Pulling or returning the sword still travels through time without it. Adult Link without it has no sword",
        ),
        schema::toggle(
            Setting::GoldSkulltulas,
            WORLD_PLACE,
            "Gold Skulltulas",
            "Each of the 100 Gold Skulltulas drops a check when killed. A token for each goes in the pool, so the House of Skulltula still counts them. Logic wants the Boomerang or Hookshot for every one",
        ),
        schema::toggle(
            Setting::MergeAges,
            WORLD_PLACE,
            "Merge Child and Adult Checks",
            "A pot, rock, sign and the like that stands in the same spot for child and adult Link is one check, not two. Either age can get it, and then it's done for both. Off, each age's is a check of its own",
        ),
    ]);
    defs
}
