//! The Checks and Breakables panels: which places, people and things Link
//! breaks give a check.

use super::*;

/// The checks: which places and people give one.
pub(super) fn check_defs() -> Vec<SettingDef> {
    vec![
        choice(
            Setting::IceTraps,
            place::CHECKS,
            "Ice Traps",
            "Swaps junk (rupees, ammo, recovery hearts) for ice traps. Each looks like an item logic needs until Link gets it, then says FOOL! and freezes him",
            IceTraps::label,
        ),
        unless(
            IceTraps::Off,
            choice(
                Setting::IceTrapNames,
                place::CHECKS,
                "Ice Trap Names",
                "What a disguised trap is called on a shop's shelf and in a scrub's offer. Similar swaps one word for a look-alike from the game's own text (Hoot for Hook); Misspelled changes one vowel; Identical keeps its disguise's name; Revealed says Ice Trap",
                IceTrapNames::label,
            ),
        ),
        toggle(
            Setting::Chests,
            place::CHECKS,
            "Chests",
            "Each chest is a check, Dampe's race and the Treasure Chest Game's prize included. Off, a chest holds what it always does and the other checks shuffle among themselves, though a starting item's chest holds the Starting Item Filler",
        ),
        toggle(
            Setting::NpcGifts,
            place::CHECKS,
            "NPC Gifts",
            "What people hand over becomes a check: their gifts, minigame prizes, the House of Skulltula's rewards and the Great Fairies' upgrades. The frogs of Zora's River have a setting of their own",
        ),
        requires(
            Setting::NpcGifts,
            toggle(
                Setting::HundredTokenReward,
                place::CHECKS,
                "100-Token Reward",
                "With NPC gifts on, the House of Skulltula's reward for all 100 tokens is a check too. Off, it pays its Gold Rupee as always, and logic never sends Link for all 100",
            ),
        ),
        toggle(
            Setting::Songs,
            place::CHECKS,
            "Songs",
            "Twelve songs become checks, given without the lesson: Zelda's Lullaby, Epona's Song, Saria's Song, the Sun's Song, the Song of Time, the Song of Storms and Sheik's six. The Scarecrow's Song stays where it is",
        ),
        base(
            choice(
                Setting::Frogs,
                place::CHECKS,
                "Frogs",
                "What the frogs of Zora's River give becomes a check. Heart Pieces: the one for the Song of Storms and the one for winning their own game, which they offer after all six songs. All Seven: those two, and one each for Zelda's Lullaby, Saria's Song, Epona's Song, the Sun's Song and the Song of Time, which still pay their rupees too",
                Frogs::label,
            ),
            Frogs::Off,
        ),
        toggle(
            Setting::Freestanding,
            place::CHECKS,
            "Freestanding Heart Pieces",
            "The fourteen heart pieces lying out in the world are checks. One that holds something else shows it, spinning where the piece was",
        ),
        toggle(
            Setting::LooseItems,
            place::CHECKS,
            "Loose Items",
            "Every rupee and Recovery Heart lying loose in the world is a check, and so are the Deku Nut, Seed and Stick on Lake Hylia's bed. Each is taken once, as in the game. One that holds something else shows it where the rupee or heart was",
        ),
        toggle(
            Setting::ButterflyFairies,
            place::CHECKS,
            "Butterfly Fairies",
            "Each butterfly that turns into a fairy is a check. Hold out a Deku Stick near it, as you do now, and it turns into what it holds instead of a fairy",
        ),
        toggle(
            Setting::Fairies,
            place::CHECKS,
            "Fairies",
            "Each fairy is a check: the loose ones, those at fairy fountains, and those a song calls from a Gossip Stone, a song spot or a bean sprout. It wears the item it holds, and Link gets it by touching it",
        ),
        toggle(
            Setting::Cows,
            place::CHECKS,
            "Cows",
            "Each of the eight cows gives a check once, for Epona's Song. After that it gives milk, which still needs a bottle",
        ),
        toggle(
            Setting::Signs,
            place::CHECKS,
            "Signs",
            "Each sign Link can read gives a check the first time he reads it, like the signposts all over Kokiri Forest. Cutting a sign doesn't take its check away. Goron City's cut-the-right-signs puzzle stays as it is",
        ),
        toggle(
            Setting::Fishsanity,
            place::CHECKS,
            "Fishsanity",
            "Each of the fishing pond's 19 fish is a check at each age, 38 in all: the first time Link lands that fish, kept or let go. After that it bites as before, and the size prizes stay as they are",
        ),
        toggle(
            Setting::TradeChain,
            place::CHECKS,
            "Adult Trade Quest",
            "Each trade on the way to Biggoron's sword becomes a check, from Anju's Pocket Egg to Biggoron's Claim Check, and the ten trade items join the pool. Showing an item to the one who wants it gives that check, whatever order Link finds them in. Grog or Fado waits at the stump by which item Link holds. The Pocket Cucco still hatches from the egg",
        ),
        toggle(
            Setting::MasterSwordShuffle,
            place::CHECKS,
            "Master Sword",
            "The pedestal holds an item from the pool, and the Master Sword can turn up anywhere. Pulling or returning the sword still travels through time without it. Adult Link without it has no sword",
        ),
        toggle(
            Setting::RunningRace,
            place::CHECKS,
            "Running Man's Race",
            "The running man's prize for Link's first win becomes a check. Later wins still pay a Red Rupee. Logic expects it only with Gerudo Fortress Freed, since he offers the race once the valley bridge is fixed",
        ),
        toggle(
            Setting::MergeAges,
            place::CHECKS,
            "Merge Child and Adult Checks",
            "A pot, rock, sign and the like that stands in the same spot for child and adult Link is one check, not two. Either age can get it, and then it's done for both. Off, each age's is a check of its own",
        ),
        toggle(
            Setting::GoldSkulltulas,
            place::CHECKS,
            "Gold Skulltulas",
            "Each of the 100 Gold Skulltulas drops a check when killed. A token for each goes in the pool, so the House of Skulltula still counts them. Logic wants the Boomerang or Hookshot for every one",
        ),
    ]
}

/// The things Link breaks or cuts that give a check once.
pub(super) fn breakable_defs() -> Vec<SettingDef> {
    vec![
        toggle(
            Setting::Pots,
            place::BREAKABLES,
            "Pots",
            "Each pot is a check, flying pots included. One placed with no drop of its own brings a Recovery Heart, a Deku Stick and the like to the pool. Its item stays until Link picks it up. After that the pot drops what it always did",
        ),
        toggle(
            Setting::Crates,
            place::BREAKABLES,
            "Crates",
            "Each wooden crate is a check. Link breaks a big one by rolling into it",
        ),
        toggle(
            Setting::Rocks,
            place::BREAKABLES,
            "Rocks",
            "Each small rock is a check. Link lifts and throws one to break it",
        ),
        toggle(
            Setting::Grass,
            place::BREAKABLES,
            "Grass",
            "Each grass shrub Link can cut or lift is a check, like those outside Saria's house",
        ),
        toggle(
            Setting::Bushes,
            place::BREAKABLES,
            "Bushes",
            "Each fern and leafy plant Link can cut is a check, like those all over Kokiri Forest. A Deku Stick doesn't cut one",
        ),
        toggle(
            Setting::Trees,
            place::BREAKABLES,
            "Trees",
            "Each tree that shakes something loose when Link rolls into it is a check, like the one by Kakariko's entrance. Trees hiding a Gold Skulltula stay as they are",
        ),
        toggle(
            Setting::Hives,
            place::BREAKABLES,
            "Beehives",
            "Each of Kakariko's beehives is a check. Anything thrown or shot but a slingshot seed knocks one down",
        ),
    ]
}
