//! Every setting's definition, as the app and the CLI list them.

use super::*;

mod difficulty;
mod economy;
use difficulty::difficulty_defs;
use economy::economy_defs;

/// Every setting, each panel's sections in the order they show.
pub fn schema() -> Vec<SettingDef> {
    let presets = PRESETS.iter().map(|p| SettingDef {
        parent: [presets::KING_ZORA_MOVED, presets::JABU_OPEN]
            .contains(&p.name)
            .then_some(presets::RUTO_IN_JABU),
        ..toggle(p.name, p.place, p.label, p.what)
    });
    let mut all: Vec<SettingDef> = presets.collect();
    all.extend(logic_defs());
    all.extend(check_defs());
    all.extend(economy_defs());
    all.extend(breakable_defs());
    all.extend(pool_defs());
    all.extend(dungeon_defs());
    all.extend(dream_world_defs());
    all.extend(enemy_defs());
    all.extend(enhancement_defs());
    all.extend(difficulty_defs());
    all.push(start_def());
    all.extend(cutscene_defs());
    all.extend(trick_defs());
    for d in &mut all {
        d.gives = gives(d);
        d.archipelago = crate::ap::archipelago(d).unwrap_or(Archipelago::Offered);
        if let Kind::Choice { options, .. } = &mut d.kind {
            for o in options {
                o.archipelago = crate::ap::archipelago_option(&d.id, &o.id);
            }
        }
    }
    // Stable, so each section keeps the order the panels above give it,
    // bar those `ORDER` lists.
    all.sort_by_key(|d| {
        let section = place::ALL
            .iter()
            .position(|p| p.group == d.group && p.section == d.section);
        (section, ORDER.iter().position(|id| *id == d.id))
    });
    all
}

/// `def`, a choice of `T`, with `pick` as its base game or off: see
/// [`Kind::Choice`].
fn base<T: ValueEnum>(mut def: SettingDef, pick: T) -> SettingDef {
    if let Kind::Choice { off, .. } = &mut def.kind {
        *off = Some(choice_id(pick));
    }
    def
}

/// The Logic panel: how items are placed, the win condition, what stands
/// open and where doors lead.
fn logic_defs() -> Vec<SettingDef> {
    vec![
        choice(
            LOGIC,
            place::LOGIC,
            "Logic",
            "Glitchless places each item where Link can reach it without that item, so a seed can always be beaten. No logic places items anywhere, so a seed may not be",
            Logic::label,
        ),
        forcing(
            choice(
                STARTING_AGE,
                place::LOGIC,
                "Starting Age",
                "How old Link is on a new file. Adult wakes in the Temple of Time, and opens the Door of Time and the forest, so he can go back to child and walk out. He holds the Master Sword only when the start inventory does: otherwise the pedestal gives its check on his first pull back to adult. Random rolls one from the seed, and opens the door and the forest only when it rolls adult",
                StartingAge::label,
            ),
            StartingAge::forces,
        ),
        base(
            choice(
                GERUDO_FORTRESS,
                place::LOGIC,
                "Gerudo Fortress",
                "How the four carpenters in the Gerudo Fortress start. With Normal, all four are jailed, as in the game. With Fast, only the one in the 1 Torch Jail, off the fortress floor, is: the other three cells start open, their carpenters at the valley camp, and freeing the last earns the membership card. With Freed, every cell starts open and the valley bridge is up. Link starts with the membership card and the guards let him by, unless NPC gifts are shuffled: then the card can be anywhere, and the guards watch until he finds it. A cell that starts open has no thief, so her check and her key leave the pool. The cell pots stay checks",
                GerudoFortress::label,
            ),
            GerudoFortress::Normal,
        ),
        toggle(
            MET_ZELDA,
            place::LOGIC,
            "Met Zelda",
            "Link starts having met Zelda, with her letter in hand, and Talon and Malon back at Lon Lon Ranch. Her letter's check holds the letter. Impa's check comes at the start (Zelda's Lullaby, unless Songs are shuffled), and Malon's does too when NPC gifts are shuffled. Zelda's Letter and the Weird Egg have been removed from the pool",
        ),
        base(
            choice(
                BRIDGE,
                place::WIN_CONDITION,
                "Rainbow Bridge",
                "What raises the bridge to Ganon's Castle. With Vanilla, Link walks onto the ledge once Zelda has given him the Light Arrows, as in the game. With Six Medallions, it rises once he holds all six, without the Light Arrows first. With Open, the bridge stands from the start",
                Bridge::label,
            ),
            Bridge::Vanilla,
        ),
        base(
            choice(
                TRIALS,
                place::WIN_CONDITION,
                "Skip Ganon's Trials",
                "Off, the barrier to Ganon's tower comes down once Link clears the castle's six trials, as in the game. On, all six barriers are down from the start",
                Trials::label,
            ),
            Trials::AllSix,
        ),
        base(
            choice(
                ADULT_JABU,
                place::AREA_ACCESS,
                "Adult Jabu-Jabu",
                "Jabu-Jabu waits in the frozen fountain for adult Link too, from the start or once the Water sage is done. Adult Link walks in when his mouth is open (the Jabu-Jabu open preset), but only child Link's Boomerang beats the tentacles and Barinade. With dungeon entrances shuffled, his door leads wherever it leads for child Link",
                AdultJabu::label,
            ),
            AdultJabu::Off,
        ),
        base(
            choice(
                DOOR_OF_TIME,
                place::AREA_ACCESS,
                "Open the Door of Time",
                "On, the Door of Time stands open from the start, so Link can grow up without the stones or the Song of Time. Zelda and Impa stay until he's met them. He skips Rauru, whose gift comes at the start, and can put the sword back any time. Off, it opens as in the game: once Link has met Zelda, brought the three stones to her scene at the moat, and plays the Song of Time on the Ocarina of Time",
                DoorOfTime::label,
            ),
            DoorOfTime::Closed,
        ),
        forcing(
            base(
                choice(
                    DUNGEON_ENTRANCES,
                    place::ENTRANCES,
                    "Dungeon Entrances",
                    "Each dungeon's front door leads into another dungeon, and its way out leads back to that door. On swaps the eleven dungeons. With Ganon's Castle, its door joins them, and Ganondorf waits wherever it leads. A door keeps what it needs to open, whatever is behind it. The Deku Tree lets adult Link in, and blue warps lead where they always do at Link's own age",
                    DungeonEntrances::label,
                ),
                DungeonEntrances::Off,
            ),
            DungeonEntrances::forces,
        ),
        experimental(toggle(
            OVERWORLD_ENTRANCES,
            place::ENTRANCES,
            "Overworld Entrances",
            "Each way between two overworld areas leads to another one, and the way back leads back. Logic follows the layout for both ages",
        )),
        experimental(forcing(
            base(
                choice(
                    BOSS_ENTRANCES,
                    place::ENTRANCES,
                    "Boss Entrances",
                    "Each of the eight boss doors leads into another dungeon's boss room, and the way back leads back. Logic follows the layout: a door asks its own dungeon's route and Boss Key, whoever waits behind it. The Deku Tree opens for adult Link too, and blue warps keep Link's age",
                    BossEntrances::label,
                ),
                BossEntrances::Off,
            ),
            BossEntrances::forces,
        )),
        experimental(toggle(
            SPAWNS,
            place::ENTRANCES,
            "Overworld Spawns",
            "Child Link and adult Link each start somewhere else in the overworld: where an exit, a warp song or the owl lands, never in a dungeon, and never both in one area. A new file starts at its age's spot, and Warp (N64) takes Link back to it",
        )),
        experimental(any_of(
            &[
                Requires::not(DUNGEON_ENTRANCES, DUNGEON_ENTRANCES_OFF_PICK),
                Requires::on(OVERWORLD_ENTRANCES),
                Requires::not(BOSS_ENTRANCES, BOSS_ENTRANCES_OFF_PICK),
            ],
            toggle(
                MIXED_ENTRANCES,
                place::ENTRANCES,
                "Mixed Entrance Pools",
                "Every shuffled kind of entrance trades with every other, so a dungeon's door can lead into an overworld area and an area's way out into a dungeon",
            ),
        )),
        experimental(any_of(
            &[
                Requires::not(DUNGEON_ENTRANCES, DUNGEON_ENTRANCES_OFF_PICK),
                Requires::on(OVERWORLD_ENTRANCES),
                Requires::not(BOSS_ENTRANCES, BOSS_ENTRANCES_OFF_PICK),
            ],
            toggle(
                DECOUPLED_ENTRANCES,
                place::ENTRANCES,
                "Decoupled Entrances",
                "Each shuffled entrance leads somewhere on its own: going back the way Link came can take him somewhere else. Every arrival is still reached by one entrance",
            ),
        )),
    ]
}

/// The checks: which places and people give one.
fn check_defs() -> Vec<SettingDef> {
    vec![
        choice(
            ICE_TRAPS,
            place::CHECKS,
            "Ice Traps",
            "Swaps junk (rupees, ammo, recovery hearts) for ice traps. Each looks like an item logic needs until Link gets it, then says FOOL! and freezes him",
            IceTraps::label,
        ),
        unless(
            ICE_TRAPS,
            ICE_TRAPS_OFF_PICK,
            choice(
                ICE_TRAP_NAMES,
                place::CHECKS,
                "Ice Trap Names",
                "What a disguised trap is called on a shop's shelf and in a scrub's offer. Similar swaps one word for a look-alike from the game's own text (Hoot for Hook); Misspelled changes one vowel; Identical keeps its disguise's name; Revealed says Ice Trap",
                IceTrapNames::label,
            ),
        ),
        toggle(
            CHESTS,
            place::CHECKS,
            "Chests",
            "Each chest is a check, Dampe's race and the Treasure Chest Game's prize included. Off, a chest holds what it always does and the other checks shuffle among themselves, though a starting item's chest holds a Blue Rupee",
        ),
        toggle(
            NPC_GIFTS,
            place::CHECKS,
            "NPC Gifts",
            "What people hand over becomes a check: their gifts, minigame prizes, the House of Skulltula's rewards and the Great Fairies' upgrades. The frogs of Zora's River have a setting of their own",
        ),
        requires(
            NPC_GIFTS,
            toggle(
                HUNDRED_TOKENS,
                place::CHECKS,
                "100-Token Reward",
                "With NPC gifts on, the House of Skulltula's reward for all 100 tokens is a check too. Off, it pays its Gold Rupee as always, and logic never sends Link for all 100",
            ),
        ),
        toggle(
            SONGS,
            place::CHECKS,
            "Songs",
            "Twelve songs become checks, given without the lesson: Zelda's Lullaby, Epona's Song, Saria's Song, the Sun's Song, the Song of Time, the Song of Storms and Sheik's six. The Scarecrow's Song stays where it is",
        ),
        base(
            choice(
                FROGS,
                place::CHECKS,
                "Frogs",
                "What the frogs of Zora's River give becomes a check. Heart Pieces: the one for the Song of Storms and the one for winning their own game, which they offer after all six songs. All Seven: those two, and one each for Zelda's Lullaby, Saria's Song, Epona's Song, the Sun's Song and the Song of Time, which still pay their rupees too",
                Frogs::label,
            ),
            Frogs::Off,
        ),
        toggle(
            FREESTANDING,
            place::CHECKS,
            "Freestanding Heart Pieces",
            "The fourteen heart pieces lying out in the world are checks. One that holds something else shows it, spinning where the piece was",
        ),
        toggle(
            LOOSE_ITEMS,
            place::CHECKS,
            "Loose Items",
            "Every rupee and Recovery Heart lying loose in the world is a check, and so are the Deku Nut, Seed and Stick on Lake Hylia's bed. Each is taken once, as in the game. One that holds something else shows it where the rupee or heart was",
        ),
        toggle(
            COWS,
            place::CHECKS,
            "Cows",
            "Each of the eight cows gives a check once, for Epona's Song. After that it gives milk, which still needs a bottle",
        ),
        toggle(
            FISHSANITY,
            place::CHECKS,
            "Fishsanity",
            "Each of the fishing pond's 19 fish is a check at each age, 38 in all: the first time Link lands that fish, kept or let go. After that it bites as before, and the size prizes stay as they are",
        ),
        toggle(
            TRADE_CHAIN,
            place::CHECKS,
            "Adult Trade Quest",
            "Each trade on the way to Biggoron's sword becomes a check, from Anju's Pocket Egg to Biggoron's Claim Check, and the ten trade items join the pool. Showing an item to the one who wants it gives that check, whatever order Link finds them in. Grog or Fado waits at the stump by which item Link holds. The Pocket Cucco still hatches from the egg",
        ),
        toggle(
            MASTER_SWORD,
            place::CHECKS,
            "Master Sword",
            "The pedestal holds an item from the pool, and the Master Sword can turn up anywhere. Pulling or returning the sword still travels through time without it. Adult Link without it has no sword",
        ),
        toggle(
            RUNNING_RACE,
            place::CHECKS,
            "Running Man's Race",
            "The running man's prize for Link's first win becomes a check. Later wins still pay a Red Rupee. Logic expects it only with Gerudo Fortress Freed, since he offers the race once the valley bridge is fixed",
        ),
        toggle(
            SKULLTULAS,
            place::CHECKS,
            "Gold Skulltulas",
            "Each of the 100 Gold Skulltulas drops a check when killed. A token for each goes in the pool, so the House of Skulltula still counts them. Logic wants the Boomerang or Hookshot for every one",
        ),
    ]
}

/// The things Link breaks or cuts that give a check once.
fn breakable_defs() -> Vec<SettingDef> {
    vec![
        toggle(
            POTS,
            place::BREAKABLES,
            "Pots",
            "Each pot is a check, flying pots included. One placed with no drop of its own brings a Recovery Heart, a Deku Stick and the like to the pool. Its item stays until Link picks it up. After that the pot drops what it always did",
        ),
        toggle(
            CRATES,
            place::BREAKABLES,
            "Crates",
            "Each wooden crate is a check. Link breaks a big one by rolling into it",
        ),
        toggle(
            ROCKS,
            place::BREAKABLES,
            "Rocks",
            "Each small rock is a check. Link lifts and throws one to break it",
        ),
        toggle(
            GRASS,
            place::BREAKABLES,
            "Grass",
            "Each grass shrub Link can cut or lift is a check, like those outside Saria's house",
        ),
        toggle(
            HIVES,
            place::BREAKABLES,
            "Beehives",
            "Each of Kakariko's beehives is a check. Anything thrown or shot but a slingshot seed knocks one down",
        ),
    ]
}

/// The items that join the pool or change how it gives them.
fn pool_defs() -> Vec<SettingDef> {
    vec![
        toggle(
            PROGRESSIVE,
            place::ITEM_POOL,
            "Progressive Items",
            "Upgrade chests and gifts give the next level Link doesn't have: Hookshot then Longshot, the Goron Bracelet then Silver and Gold Gauntlets, Silver then Gold Scale, Fairy Ocarina then Time, and each bag, quiver and wallet up a size",
        ),
        base(
            choice(
                BOMBCHUS,
                place::ITEM_POOL,
                "Bombchus",
                "What caps the Bombchus Link holds. The bomb bag's, as in the game. Their own cap of 40, so they open the same checks bombs do without waiting on the bag. Or three Bombchu Bags in the pool, holding 20, 30 and 40, and none until the first",
                Bombchus::label,
            ),
            Bombchus::BombBag,
        ),
        toggle(
            SHUFFLE_NUT_BAG,
            place::ITEM_POOL,
            "Shuffle the Nut Bag",
            "The Small Nut Bag is an item in the pool, and Link holds no Deku Nuts until he finds it. Off, the first nut he picks up brings it, as in the game",
        ),
        toggle(
            SHUFFLE_STICK_BAG,
            place::ITEM_POOL,
            "Shuffle the Stick Bag",
            "The Small Stick Bag is an item in the pool, and Link holds no Deku Sticks until he finds it. Off, the first stick he picks up brings it, as in the game",
        ),
        toggle(
            SHUFFLE_LIFT,
            place::ITEM_POOL,
            "Shuffle lifting (Power Bracelet)",
            "The Power Bracelet is an item in the pool, and Link lifts nothing (pots, rocks, crates, bombs) until he finds it or a higher bracelet. Off, he lifts them from the start, as in the game",
        ),
        toggle(
            SHUFFLE_SWIM,
            place::ITEM_POOL,
            "Shuffle swimming (Bronze Scale)",
            "The Bronze Scale is an item in the pool, and Link voids out of deep water until he finds it or a higher scale. Iron Boots on, he sinks and walks as usual. Off, he swims from the start, as in the game",
        ),
        toggle(
            SHUFFLE_JUMP,
            place::ITEM_POOL,
            "Shuffle jumping (Roc's Feather)",
            "Roc's Feather is an item in the pool, and Link can't jump until he finds it, whichever button jumps. Running off a ledge still drops him. Off, he jumps from the start, as in the remake",
        ),
        toggle(
            SHUFFLE_MASKS,
            place::ITEM_POOL,
            "Shuffle Masks",
            "The eight masks are items in the pool, less any Link starts with, and the Happy Mask Shop is sold out, its keeper gone. Off, the shop lends them in order, as in the game",
        ),
        toggle(
            SHUFFLE_MAGIC_METER,
            place::ITEM_POOL,
            "Shuffle the Magic Meter",
            "A Magic Meter is an item in the pool, and only it or Doubled Magic turns the magic meter on. Off, the first spell, magic arrow, Lens of Truth or Improved Spin Link finds turns it on, as in the game. With Progressive Items on a Magic Meter joins the pool either way, so the meter always comes before the double",
        ),
    ]
}

/// What bosses and dungeons give, where keys land, and the hints.
fn dungeon_defs() -> Vec<SettingDef> {
    vec![
        toggle(
            DUNGEON_REWARDS,
            place::DUNGEONS,
            "Dungeon Rewards",
            "The Spiritual Stones and five medallions become checks, given by the scene after each boss. Light stays with Rauru",
        ),
        choice(
            MAPS_COMPASSES,
            place::DUNGEONS,
            "Maps and Compasses",
            "Each dungeon's map and compass, as copies that mark their own dungeon wherever Link finds them. Keys stay where they are. With Vanilla each stays in the chest that held it. With Start with them Link holds all 20 from the start, and the 20 chests that held them become checks, each bringing a Red Rupee to the pool. With Own Dungeon each copy turns up at a check in its own dungeon. With Any Dungeon each copy turns up at a check in any dungeon. With Overworld each copy turns up at a check outside every dungeon. With Anywhere each copy turns up at any check. With any shuffled pick the 20 copies join the pool and their chests become checks",
            MapsCompasses::label,
        ),
        choice(
            KEYS,
            place::DUNGEONS,
            "Small Keys",
            "With Start, Link holds every dungeon's small keys from the start. With Key rings, each dungeon's small keys come as one ring that opens all its small-key doors. With Keysanity, each small key comes on its own. With Rings or Keysanity, each dungeon rolls its own from the seed: its small keys come as one ring, or one at a time. Rings and small keys turn up at random checks anywhere, their own dungeon included. The chests that held them become checks. With Start each brings a Red Rupee to the pool. With Key rings, one of a dungeon's rupees becomes its ring. The two keys lying in the open stay where they are. Ganon's Castle's boss key goes with them for now, its chest included: held with Start, anywhere otherwise",
            DungeonKeys::label,
        ),
        base(
            choice(
                BOSS_KEYS,
                place::DUNGEONS,
                "Boss Keys",
                "The boss keys of the Forest, Fire, Water, Shadow and Spirit Temples. With Start, Link holds them from the start. With Shuffled, each turns up at a random check anywhere, its own dungeon included. Either way the five chests that held them become checks, with Start each bringing a Red Rupee to the pool. Ganon's Castle's boss key goes with Small Keys for now",
                BossKeys::label,
            ),
            BossKeys::Vanilla,
        ),
        unless(
            GERUDO_FORTRESS,
            FORTRESS_FREED_PICK,
            choice(
                FORTRESS_KEYS,
                place::DUNGEONS,
                "Fortress Keys",
                "One Gerudo Fortress key for each cell left jailed: four with Normal, one with Fast, none with Freed. With Start, Link holds them from the start, so every cell opens whatever the thieves drop. With Key rings, one ring opens every jailed cell. With Keysanity, each key comes on its own. With Rings or Keysanity, the seed rolls which. The ring or keys turn up at a random check, anywhere. Except with Vanilla, the keys the thieves carry become checks",
                FortressKeys::label,
            ),
        ),
        base(
            choice(
                SILVER_RUPEES,
                place::DUNGEONS,
                "Silver Rupees",
                "With Shuffled, each of the 85 silver rupees is an item in the pool, and the spot where one lay holds whatever the seed puts there. A puzzle's door opens once Link holds all 5 of its rupees, wherever he found them. With Pouches, each puzzle's 5 rupees come together in one pouch",
                SilverRupees::label,
            ),
            SilverRupees::Vanilla,
        ),
        toggle(
            BOSS_HEARTS,
            place::DUNGEONS,
            "Boss Heart Containers",
            "The heart container each of the eight bosses leaves behind is a check",
        ),
        choice(
            HINTS,
            place::HINTS,
            "Gossip Stone Hints",
            "What each gossip stone tells Link when he reads it. With a pick other than Off, its line names where an item Link needs is, with no first-read talk and no closing rumor. Off, the stones read as in the game: the Mask of Truth, then small talk",
            StoneHints::label,
        ),
        unless(
            HINTS,
            HINTS_OFF_PICK,
            choice(
                HINT_DISTRIBUTION,
                place::HINTS,
                "Hint Distribution",
                "Which items the gossip stones name. Everything draws from every shuffled check, junk included. Needed draws from the checks holding an item some rule asks for. Way of the Hero draws only from the items Link must find to win, the earliest first. No two stones say the same thing until the hints run out",
                HintDistribution::label,
            ),
        ),
        unless(
            HINTS,
            HINTS_OFF_PICK,
            choice(
                HINT_CLARITY,
                place::HINTS,
                "Hint Clarity",
                "How closely a gossip stone says where an item is. With Area, \"They say that Kokiri Forest hides the item\". With Check, it names the check too, as the tracker does: \"They say that Midos Top Right Chest in Kokiri Forest hides the item\"",
                HintClarity::label,
            ),
        ),
        // The distribution waits on the stones speaking, so this does too.
        unless(
            HINT_DISTRIBUTION,
            THE_WAY_PICK,
            number(
                BARREN_HINTS,
                place::HINTS,
                "Barren Hints",
                "How many gossip stones name an area where nothing Link needs is hidden, taken out of the 40 stones. Each stone says \"They say that Kokiri Forest hides nothing you need\" and no area is named twice. An area counts as barren when none of its checks is on the Way of the Hero. Fewer areas than the count leave their stones naming items. 0 leaves every stone naming an item",
                (0, 10, 1),
                0,
            ),
        ),
        toggle(
            DAMPES_DIARY,
            place::HINTS,
            "Dampe's Diary Hint",
            "The page of the gravekeeper's diary that describes his keepsake names where this seed's Hookshot is, in every age. Off, the page reads as in the game",
        ),
        toggle(
            TOKEN_10,
            place::HINTS,
            "10 Token Reward Hint",
            "The cursed son freed at 10 tokens names what this seed's 10 token reward is. Off, he reads as in the game",
        ),
        toggle(
            TOKEN_20,
            place::HINTS,
            "20 Token Reward Hint",
            "The cursed son freed at 20 tokens names what this seed's 20 token reward is. Off, he reads as in the game",
        ),
        toggle(
            TOKEN_30,
            place::HINTS,
            "30 Token Reward Hint",
            "The cursed son freed at 30 tokens names what this seed's 30 token reward is. Off, he reads as in the game",
        ),
        toggle(
            TOKEN_40,
            place::HINTS,
            "40 Token Reward Hint",
            "The cursed son freed at 40 tokens names what this seed's 40 token reward is. Off, he reads as in the game",
        ),
        toggle(
            TOKEN_50,
            place::HINTS,
            "50 Token Reward Hint",
            "The cursed son freed at 50 tokens names what this seed's 50 token reward is. Off, he reads as in the game",
        ),
        toggle(
            TOKEN_100,
            place::HINTS,
            "100 Token Reward Hint",
            "The rich man's last handover names what this seed's 100 token reward is. Off, it reads as in the game",
        ),
        unless(
            DOOR_OF_TIME,
            DOOR_OPEN_PICK,
            toggle(
                ALTAR,
                place::HINTS,
                "Altar Legend Hint",
                "Each line of the Temple of Time legend names where this seed's medallion for that sage is. Sheik tells the legend in Link's first adult scene, which an open Door of Time skips, so the hint needs the door closed. Skip All Cutscenes cuts it too. Off, the legend reads as in the game",
            ),
        ),
        toggle(
            ZELDA_ARROWS,
            place::HINTS,
            "Zelda's Light Arrows Hint",
            "Zelda's offer in the Temple of Time names where this seed's Light Arrows are. Skip All Cutscenes cuts the scene, and the hint with it. Off, she offers them as in the game",
        ),
        toggle(
            GANONDORF,
            place::HINTS,
            "Ganondorf Hint",
            "Ganondorf's last word in the Temple of Time names where this seed's Light Arrows are. Skip All Cutscenes cuts the scene, and the hint with it. Off, he speaks as in the game",
        ),
        toggle(
            OCARINA_TIME,
            place::HINTS,
            "Ocarina of Time Hint",
            "Zelda's memory in the Temple of Time names where this seed's Ocarina of Time is. Skip All Cutscenes cuts the scene, and the hint with it. Off, she speaks as in the game",
        ),
        toggle(
            MIDO,
            place::HINTS,
            "Mido's Kokiri Sword Hint",
            "Mido's block at the Deku Tree names where this seed's Kokiri Sword is. He says it once, the first time Link talks to him, and Skip Meeting the Great Deku Tree skips it. Off, he blocks as in the game",
        ),
        toggle(
            BIGGORON,
            place::HINTS,
            "Biggoron Hint",
            "Biggoron's handover at the summit names where this seed's Biggoron Sword is. Off, he hands it over as in the game",
        ),
        requires(
            NPC_GIFTS,
            toggle(
                MASK_SHOP,
                place::HINTS,
                "Mask Shop Hint",
                "The sign in the Happy Mask Shop names what this seed's two Deku Theater rewards are, the Skull Mask's and the Mask of Truth's. Off, it reads as in the game",
            ),
        ),
    ]
}

/// The Dream World: the Hall of Fallen Foes' checks, each beside its kind's
/// own toggle.
fn dream_world_defs() -> Vec<SettingDef> {
    vec![requires(
        CHESTS,
        toggle(
            BOSS_RUSH_CHESTS,
            place::DREAM_WORLD,
            "Boss Rush Chests",
            "With chests on, the ten chests in the Boss Rush's rest room are checks too. Logic reaches the first eight through a bed once Zelda is met and Sheik has taught the Prelude, each after its rush's monument shows. Off, each holds its Gold Rupee as always",
        ),
    )]
}

/// Which enemies stand where, and the kinds Shuffled draws.
fn enemy_defs() -> Vec<SettingDef> {
    let shuffled = || Requires::not(ENEMIES, ENEMIES_VANILLA_PICK);
    // Not ready for players yet: the app shows them with developer tools.
    let mut defs = vec![
        experimental(base(
            choice(
                ENEMIES,
                place::ENEMIES,
                "Shuffle Enemies",
                "Which kind of enemy stands at each spot. Shuffled gives each enemy's spot a kind drawn from the seed, of its habitat: one on the ground or in the air, on a wall, or in water. Bosses, Gold Skulltulas, scrubs and other enemies that hold a check stay put. Where beating enemies opens something, logic asks for what beats the ones drawn there",
                Enemies::label,
            ),
            Enemies::Vanilla,
        )),
        experimental(any_of(
            &[shuffled()],
            choice(
                ENEMY_ODDS,
                place::ENEMIES,
                "Enemy Odds",
                "Weighted draws each kind as often as the game places it, so Iron Knuckles stay rare. Uniform draws every kind left on as often as any other",
                EnemyOdds::label,
            ),
        )),
    ];
    let kinds = crate::enemies::shuffle::FAMILIES.iter().map(|f| {
        let def = toggle(
            f.toggle(),
            place::ENEMY_KINDS,
            f.label,
            place::ENEMY_KINDS.about,
        );
        experimental(any_of(
            &[shuffled()],
            SettingDef {
                kind: Kind::Toggle { default: true },
                ..def
            },
        ))
    });
    defs.extend(kinds);
    defs
}

/// The comfort and gameplay changes, and the items either Link can use.
fn enhancement_defs() -> Vec<SettingDef> {
    let both = (crate::ageless::toggles::TOGGLES.iter())
        .map(|t| toggle(t.id, place::BOTH_AGES, t.label, t.about));
    let mut defs = vec![
        base(
            choice(
                CHEST_SIZE,
                place::COMFORT,
                "Chest Size",
                "All small makes every big chest a small one, which opens without the big chest's long animation. Matches contents makes a chest big when it holds an item the seed needs, the boss key chest when it holds a boss key, and small otherwise. What a chest holds doesn't change",
                ChestSize::label,
            ),
            ChestSize::Vanilla,
        ),
        toggle(
            CHEST_LOOKS,
            place::COMFORT,
            "Chest Looks Match Contents",
            "A chest's metal turns gold when it holds an item the seed needs, or its dungeon's color when it holds a key. A chest holding a Gold Skulltula token is stained dark with a skull, and one holding a heart is tinted rose with a heart. Anything else looks as it always does. Works with every Chest Size",
        ),
        toggle(
            QUIET_NAVI,
            place::COMFORT,
            "Quiet Navi",
            "Navi never stops Link to talk on her own: the Lost Woods warning, dungeon and quest tips, and reminders. Hints you ask her for still work",
        ),
        toggle(
            ONE_TAP_SONGS,
            place::COMFORT,
            "One-Tap Songs",
            "With the ocarina out and the songbook open (hold ZL), Y on a song plays it, as if Link had entered its notes. A still plays its preview",
        ),
        toggle(
            HOOKSHOT_SELECT,
            place::COMFORT,
            "Hookshot Select",
            "Holding both the Hookshot and the Longshot, Link picks which one to fire: A on its pause menu slot, then left or right, or its own entry in Quick Swap. For testing what the Hookshot alone reaches",
        ),
        toggle(
            KEEP_PROGRESS,
            place::COMFORT,
            "Continue Keeps Progress",
            "After a Game Over, Try Again puts Link back in the area with everything he has found. Off, it loads the last save, and anything since is lost",
        ),
        toggle(
            KEY_COLORS,
            place::COMFORT,
            "Keys in Dungeon Colors",
            "Each dungeon's keys have a color of their own. Shuffled keys always do",
        ),
        toggle(
            MENU_CYCLING,
            place::COMFORT,
            "Pick Masks and Trade Items",
            "Holding several masks or trade items, Link picks which one to use: A on their pause menu slot, then left or right, or Quick Swap. Always on in a randomizer, where he can hold several at once",
        ),
        toggle(
            RANDOMIZER_TAB,
            place::COMFORT,
            "Randomizer Tab",
            "A tab in the − menu that tracks the checks of each area",
        ),
        always(toggle(
            RETURN_TO_START,
            place::COMFORT,
            "Return to Start",
            "Warp (N64), on the pause menu's System page, takes Link back to where he starts, or to the entrance of the dungeon he's in. A card tells a new game about it. Always on in a randomizer, where he can get stuck",
        )),
        toggle(
            FAST_FISHING,
            place::TIME_SAVERS,
            "Fast Fishing",
            "At the fishing pond, a hooked fish tires at once and never gets loose, so it reels straight in",
        ),
        toggle(
            FISHING_ANY_SIZE,
            place::TIME_SAVERS,
            "Any Fish Wins",
            "Any fish you keep wins the prize",
        ),
        toggle(
            DAMPE_FIRST_DIG,
            place::TIME_SAVERS,
            "Dampe's First Dig",
            "The first paid dig finds the prize. No extra fee",
        ),
        number(
            ANJU_CUCCOS,
            place::TIME_SAVERS,
            "Anju's Cucco Count",
            "How many of her seven cuccos Anju needs in the pen before she gives her check. At 7, she wants them all, as in the game",
            (1, crate::time_savers::CUCCOS, 1),
            crate::time_savers::CUCCOS,
        ),
        toggle(
            BOWLING_ALL_PRIZES,
            place::TIME_SAVERS,
            "All Bowling Prizes on One Win",
            "The first win gives all three prizes",
        ),
        toggle(
            MEMORY_GAME_ONE_ROUND,
            place::TIME_SAVERS,
            "One Round of Skull Kid's Game",
            "Win the first session for the prize",
        ),
        number(
            BIG_POES,
            place::TIME_SAVERS,
            "Big Poe Count",
            "How many Big Poes the Poe collector buys before he gives his last check. At 10, his first comes with the fifth and his last with the tenth, as in the game. At 5 or fewer, both come at once",
            (1, crate::time_savers::BIG_POES, 1),
            crate::time_savers::BIG_POES,
        ),
        toggle(
            CHEST_GAME_SURE_WIN,
            place::TIME_SAVERS,
            "Sure Win at the Treasure Chest Game",
            "Every room's chests both hold the key",
        ),
        toggle(
            TALON_ONE_CUCCO,
            place::TIME_SAVERS,
            "One Super Cucco",
            "Talon's game ends at the first super cucco found",
        ),
        toggle(
            SKIP_EPONA_RACE,
            place::TIME_SAVERS,
            "Skip Epona's Race",
            "Epona is already won from Ingo, so Link rides her once he has Epona's Song. Malon still teaches her song",
        ),
        toggle(
            BIGGORON_NO_CLOCK,
            place::TIME_SAVERS,
            "Biggoron Keeps No Clock",
            "His sword is ready as soon as Link brings the Claim Check, and the mushroom, frog and eye drops never spoil",
        ),
        number(
            BUNNY_HOOD_SPEED,
            place::GAMEPLAY,
            "Bunny Hood Speed %",
            "How fast Link moves while he wears the Bunny Hood: his run, a hop out of it and the slide as he stops. 100 is his own speed, 150 half again as fast. Backflips and side hops keep theirs",
            (100, 150, 10),
            100,
        ),
        toggle(
            DAY_SKULLTULAS,
            place::GAMEPLAY,
            "Gold Skulltulas by Day",
            "Gold Skulltulas that only come out at night show at any hour",
        ),
        toggle(
            BREAKABLES_RESPAWN,
            place::GAMEPLAY,
            "Breakables Respawn",
            "Pots, crates, rocks, grass and beehives come back every time Link enters an area, as on the N64. Off, they come back on the game's own timer, about a quarter hour of play after Link first leaves the area",
        ),
        toggle(
            BLUE_FIRE_ARROWS,
            place::GAMEPLAY,
            "Blue Fire Arrows",
            "Ice Arrows act like Blue Fire, making them able to melt red ice. Item placement logic will respect this option, so it might be required to use this to progress",
        ),
    ];
    defs.extend(both);
    defs
}

/// Pro: tricks logic leaves out until one is on. Each only changes what a
/// logic word expects.
fn trick_defs() -> Vec<SettingDef> {
    vec![
        toggle(
            TRICK_NO_LENS,
            place::TRICKS,
            "No Lens of Truth",
            "Logic expects Link to find what the Lens of Truth shows without it: invisible chests, fake walls and hidden floors. Off, it asks for the Lens and the magic to use it",
        ),
        toggle(
            TRICK_NO_GORON_TUNIC,
            place::TRICKS,
            "No Goron Tunic",
            "Logic expects Link through the hot rooms of Death Mountain Crater and the Fire Temple on the heat timer, without the Goron Tunic. Off, it asks for the tunic",
        ),
        toggle(
            TRICK_NO_ZORA_TUNIC,
            place::TRICKS,
            "No Zora Tunic",
            "Logic expects Link through underwater stretches on the drowning timer, without the Zora Tunic. Off, it asks for the tunic",
        ),
        toggle(
            TRICK_DEKU_3F_NO_RANGE,
            place::TRICKS,
            "3F Deku Without Range",
            "Logic expects Link up the ivy by the Deku Tree's Map chest to its 3F past the Skullwalltulas on it, without killing them first. Off, it asks for something that kills them from the ivy's foot: the Slingshot, Bow, Boomerang, Hookshot, Longshot or Megaton Hammer",
        ),
        toggle(
            TRICK_REVERSE_MIRAGE_DESERT,
            place::TRICKS,
            "Reverse Mirage Desert",
            "Logic expects an adult Link back across the Mirage Desert from the Desert Colossus, following the guide the Lens of Truth shows, so its checks open from either end. Off, logic reaches them only from the Gerudo Fortress's side",
        ),
    ]
}

/// The starting inventory.
fn start_def() -> SettingDef {
    SettingDef {
        kind: Kind::Inventory {
            default: starting::Start::of(&starting::DEFAULT),
        },
        ..toggle(
            starting::SETTING,
            place::START,
            "Starting Inventory",
            "What a new game starts with. Each item leaves the shuffle, and wherever it was found holds a Blue Rupee instead. The Scarecrow's Song comes with a melody: L R L R L R L R",
        )
    }
}

/// A cutscene skip, which Skip All turns on.
fn cutscene(
    id: String,
    place: Place,
    label: &'static str,
    description: &'static str,
) -> SettingDef {
    SettingDef {
        parent: Some(SKIP_ALL),
        ..toggle(id, place, label, description)
    }
}

/// Skip All, then each skip by name, then each area's.
fn cutscene_defs() -> Vec<SettingDef> {
    let mut defs = vec![
        toggle(
            SKIP_ALL,
            place::CUTSCENES,
            "Skip All Cutscenes",
            "Turns on every skip below. Cutscenes that give an item, set a flag or move Link still play",
        ),
        cutscene(
            SKIP_INTRO.into(),
            place::CUTSCENES,
            "Skip the Intro",
            "A new game starts with Link in control, without the opening movie and Navi's wake-up",
        ),
        cutscene(
            SKIP_SARIA.into(),
            place::CUTSCENES,
            "Skip Saria's Greeting",
            "Link leaves his house without the forest pan or Saria running up to greet him",
        ),
        cutscene(
            SKIP_OWL.into(),
            place::CUTSCENES,
            "Skip Kaepora Gaebora",
            "The owl never stops Link to talk, and his flights are cut. His rides still take Link where he offers",
        ),
        cutscene(
            SKIP_GREAT_DEKU.into(),
            place::CUTSCENES,
            "Skip Meeting the Great Deku Tree",
            "His mouth is open from the start, and the forest quest is where his talk leaves it",
        ),
        cutscene(
            SKIP_ARRIVALS.into(),
            place::CUTSCENES,
            "Skip Area Intros",
            "Reaching an area for the first time skips its camera pan. Any quest step the arrival sets still happens",
        ),
    ];
    let areas = AREAS.iter().map(|(id, label, _)| {
        cutscene(
            skip_id(id),
            place::CUTSCENE_AREAS,
            label,
            place::CUTSCENE_AREAS.about,
        )
    });
    defs.extend(areas);
    defs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The enemy randomizer isn't ready for players: each of its settings
    /// shows only with developer tools, and a seed keeps its enemies
    /// unless one is picked.
    #[test]
    fn the_enemies_settings_are_experimental_and_vanilla() {
        let defs = enemy_defs();
        assert_eq!(defs.len(), 2 + crate::enemies::shuffle::FAMILIES.len());
        assert!(
            defs.iter().all(|d| d.experimental),
            "every one experimental"
        );
        let vanilla = choice_id(Enemies::Vanilla);
        assert!(matches!(&defs[0].kind, Kind::Choice { default, .. } if *default == vanilla));
    }

    /// The app draws a choice of two with a base pick as a switch, and a
    /// choice of three side by side only without one: so a base pick is
    /// one of the options, and the peers have none.
    #[test]
    fn a_base_pick_is_the_default_option_and_peers_have_none() {
        for d in schema() {
            let Kind::Choice {
                default,
                options,
                off,
                ..
            } = &d.kind
            else {
                continue;
            };
            match off {
                Some(pick) => {
                    assert!(options.iter().any(|o| o.id == *pick), "{} has it", d.id);
                    assert_eq!(pick, default, "{}: the base game is the default", d.id);
                }
                None => assert!(
                    options.len() > 3
                        || [
                            LOGIC,
                            STARTING_AGE,
                            ENEMY_ODDS,
                            HINT_DISTRIBUTION,
                            HINT_CLARITY
                        ]
                        .contains(&d.id.as_str()),
                    "{} has {} options and no base pick",
                    d.id,
                    options.len()
                ),
            }
        }
        let switches = ["ganons-trials", "door-of-time", "beans", "enemies"];
        for id in switches {
            let def = schema()
                .into_iter()
                .find(|d| d.id == id)
                .expect("a setting");
            let Kind::Choice { options, off, .. } = def.kind else {
                panic!("{id} is a choice");
            };
            assert!(options.len() == 2 && off.is_some(), "{id} is a switch");
        }
    }
}
