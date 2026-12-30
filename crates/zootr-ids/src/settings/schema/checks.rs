//! The Shuffles panel's checks: which places, people and things Link breaks
//! give one.

use super::*;

/// What the House of Skulltula pays with each of [`TOKEN_REWARDS`] off. Only
/// the 100's says what logic makes of it, as it's off unless turned on.
const PAYS: [&str; TOKEN_REWARDS.len()] = [
    "Adult's Wallet as always",
    "Shard of Agony as always",
    "Giant's Wallet as always",
    "Bombchus as always",
    "Heart Piece as always",
    "Gold Rupee as always, and logic never sends Link for all 100",
];

/// A toggle for each of the House of Skulltula's rewards, all on but the
/// 100's.
fn token_reward_defs() -> impl Iterator<Item = SettingDef> {
    TOKEN_REWARDS.into_iter().zip(PAYS).map(|((tokens, id), pays)| {
        let every = tokens == 100;
        let asks = if every { "all " } else { "" };
        let label = format!("{tokens}-Token Reward");
        let description = format!(
            "With NPC gifts on, the House of Skulltula's reward for {asks}{tokens} tokens is a check too. Off, it pays its {pays}",
        );
        let def = SettingDef {
            kind: Kind::Toggle { default: !every },
            ..toggle(id, place::PEOPLE, label.leak(), description.leak())
        };
        requires(Setting::NpcGifts, def)
    })
}

/// The checks: which places and people give one.
pub(super) fn check_defs() -> Vec<SettingDef> {
    let mut defs = vec![
        toggle(
            Setting::Chests,
            place::WORLD,
            "Chests",
            "Each chest is a check, Dampe's race and the Treasure Chest Game's prize included. Off, a chest holds what it always does and the other checks shuffle among themselves, though a starting item's chest holds the Starting Item Filler",
        ),
        requires(
            Setting::Chests,
            toggle(
                Setting::BossRushChests,
                place::DREAM_WORLD,
                "Boss Rush Chests",
                "With chests on, the ten chests in the Boss Rush's rest room are checks too. Logic reaches the first eight through a bed once Zelda is met and Sheik has taught the Prelude, each after its rush's monument shows. Off, each holds its Gold Rupee as always",
            ),
        ),
        toggle(
            Setting::Freestanding,
            place::WORLD,
            "Freestanding Heart Pieces",
            "The fourteen heart pieces lying out in the world are checks. One that holds something else shows it, spinning where the piece was",
        ),
        toggle(
            Setting::LooseItems,
            place::WORLD,
            "Loose Items",
            "Every rupee and Recovery Heart lying loose in the world is a check, and so are the Deku Nut, Seed and Stick on Lake Hylia's bed. Each is taken once, as in the game. One that holds something else shows it where the rupee or heart was",
        ),
        toggle(
            Setting::ButterflyFairies,
            place::WORLD,
            "Butterfly Fairies",
            "Each butterfly that turns into a fairy is a check. Hold out a Deku Stick near it, as you do now, and it turns into what it holds instead of a fairy",
        ),
        toggle(
            Setting::EnemyDropsSmall,
            place::ENEMY_DROPS,
            "Enemy Drops: Small",
            "Baby Dodongos, Baris, Biris, Bubbles, Deku Babas, Guays, Keese, Leevers, Mad Scrubs, Octoroks, Parasitic Tentacles, Poes (but not Big Poes), Shaboms, Shell Blades, Skulltulas, Skullwalltulas, Spikes, Stingers, Tailpasarans and Tektites",
        ),
        toggle(
            Setting::EnemyDropsTough,
            place::ENEMY_DROPS,
            "Enemy Drops: Tough",
            "Anubises, Armos, Beamos, Dinolfos, Dodongos, Floormasters, Freezards, Gibdos, Iron Knuckles, Like Likes, Lizalfos, Moblins, Peahats, ReDeads, Stalfos, Torch Slugs, Wallmasters and Wolfos",
        ),
        toggle(
            Setting::EnemyDropsMiniBosses,
            place::ENEMY_DROPS,
            "Enemy Drops: Mini-Bosses",
            "Dark Link, Big Octo, the two Flare Dancers, the two Dead Hands and the four Poe Sisters",
        ),
        toggle(
            Setting::Fairies,
            place::WORLD,
            "Fairies",
            "Each fairy is a check: the loose ones, those at fairy fountains, and those a song calls from a Gossip Stone, a song spot or a bean sprout. It wears the item it holds, and Link gets it by touching it",
        ),
        toggle(
            Setting::Cows,
            place::WORLD,
            "Cows",
            "Each of the eight cows gives a check once, for Epona's Song. After that it gives milk, which still needs a bottle",
        ),
        toggle(
            Setting::Signs,
            place::WORLD,
            "Signs",
            "Each sign, plaque and stone tablet Link can read gives a check the first time he reads it, like the signposts all over Kokiri Forest and the plaques in the Shadow Temple. Cutting a sign doesn't take its check away. Goron City's cut-the-right-signs puzzle and the royal family's headstone stay as they are",
        ),
        toggle(
            Setting::Fishsanity,
            place::WORLD,
            "Fishsanity",
            "Each of the fishing pond's 19 fish is a check at each age, 38 in all: the first time Link lands that fish, kept or let go. After that it bites as before, and the size prizes stay as they are",
        ),
        toggle(
            Setting::MasterSwordShuffle,
            place::WORLD,
            "Master Sword",
            "The pedestal holds an item from the pool, and the Master Sword can turn up anywhere. Pulling or returning the sword still travels through time without it. Adult Link without it has no sword",
        ),
        toggle(
            Setting::GoldSkulltulas,
            place::WORLD,
            "Gold Skulltulas",
            "Each of the 100 Gold Skulltulas drops a check when killed. A token for each goes in the pool, so the House of Skulltula still counts them. Logic wants the Boomerang or Hookshot for every one",
        ),
        toggle(
            Setting::MergeAges,
            place::WORLD,
            "Merge Child and Adult Checks",
            "A pot, rock, sign and the like that stands in the same spot for child and adult Link is one check, not two. Either age can get it, and then it's done for both. Off, each age's is a check of its own",
        ),
        toggle(
            Setting::NpcGifts,
            place::PEOPLE,
            "NPC Gifts",
            "What people hand over becomes a check: their gifts, minigame prizes, the House of Skulltula's rewards and the Great Fairies' upgrades. The frogs of Zora's River have a setting of their own",
        ),
    ];
    defs.extend(token_reward_defs());
    defs.extend([
        toggle(
            Setting::Songs,
            place::PEOPLE,
            "Songs",
            "Twelve songs become checks, given without the lesson: Zelda's Lullaby, Epona's Song, Saria's Song, the Sun's Song, the Song of Time, the Song of Storms and Sheik's six. The Scarecrow's Song stays where it is",
        ),
        base(
            choice(
                Setting::Frogs,
                place::PEOPLE,
                "Frogs",
                "What the frogs of Zora's River give becomes a check. Heart Pieces: the one for the Song of Storms and the one for winning their own game, which they offer after all six songs. All Seven: those two, and one each for Zelda's Lullaby, Saria's Song, Epona's Song, the Sun's Song and the Song of Time, which still pay their rupees too",
                Frogs::label,
            ),
            Frogs::Off,
        ),
        toggle(
            Setting::TradeChain,
            place::PEOPLE,
            "Adult Trade Quest",
            "Each trade on the way to Biggoron's sword becomes a check, from Anju's Pocket Egg to Biggoron's Claim Check, and the ten trade items join the pool. Showing an item to the one who wants it gives that check, whatever order Link finds them in. Grog or Fado waits at the stump by which item Link holds. The Pocket Cucco still hatches from the egg",
        ),
        toggle(
            Setting::RunningRace,
            place::PEOPLE,
            "Running Man's Race",
            "The running man's prize for Link's first win becomes a check. Later wins still pay a Red Rupee. Logic expects it only with Gerudo Fortress Freed, since he offers the race once the valley bridge is fixed",
        ),
        toggle(
            Setting::Beggar,
            place::PEOPLE,
            "Beggar",
            "The first bottled bug, fish or Blue Fire Link sells the Beggar, in the Market or Kakariko, also gives a check. Off, he only pays, as in the game",
        ),
        toggle(
            Setting::FishermansHat,
            place::PEOPLE,
            "Fisherman's Hat",
            "Handing the fishing pond owner back the hat Link snagged gives a check. Off, he only thanks Link, as in the game",
        ),
        base(
            choice(
                Setting::Dogs,
                place::DOGS,
                "Dogs",
                "Where the game's 12 dogs are: Richard and the Market's 11 strays. With Within Market, each has a new spot in its streets, for child Link at night, as in the game. With Anywhere, each is somewhere in the overworld, a house, a shop or a grotto, for either Link, day and night. Greeted there, Richard runs home: from then on he is in the Market at night, for Link to bring to his owner",
                Dogs::label,
            ),
            Dogs::Vanilla,
        ),
        any_of(
            &[Requires::is(Dogs::Anywhere)],
            toggle(
                Setting::DogsInDungeons,
                place::DOGS,
                "Dogs in Dungeons",
                "With Dogs set to Anywhere, they can be in dungeons too. No dog is in a boss's room",
            ),
        ),
    ]);
    defs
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
        any_of(
            &[
                Requires::on(Setting::Pots),
                Requires::on(Setting::Crates),
                Requires::on(Setting::Grass),
            ],
            toggle(
                Setting::DreamBreakables,
                place::DREAM_WORLD,
                "Dream World Breakables",
                "The pots, crates and grass in the Dream World's rematch rooms are checks too, each kind while its own setting is on. Logic asks for a bed once Zelda is met and Sheik has taught the Prelude, and for the enemy beaten once outside. The rooms of the Wolfos, Lizalfos and Gerudo Thief rematches drop items, which they never do otherwise. The 12 pots before Ganondorf come only after the seed ends, and one of the Gerudo Thief's stands in a locked cell, so those 13 hold nothing the seed needs",
            ),
        ),
    ]
}
