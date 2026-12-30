//! The Logic panel's settings.

use super::*;

/// The Logic panel: how items are placed, the win condition, what stands
/// open and where doors lead.
pub(super) fn logic_defs() -> Vec<SettingDef> {
    vec![
        choice(
            Setting::Logic,
            place::LOGIC,
            "Logic",
            "Glitchless places each item where Link can reach it without that item, so a seed can always be beaten. No logic places items anywhere, so a seed may not be",
            Logic::label,
        ),
        forcing(
            choice(
                Setting::StartingAge,
                place::LOGIC,
                "Starting Age",
                "How old Link is on a new file. Adult wakes in the Temple of Time, and opens the Door of Time and the forest, so he can go back to child and walk out. He holds the Master Sword only when the start inventory does: otherwise the pedestal gives its check on his first pull back to adult. Random rolls one from the seed, and opens the door and the forest only when it rolls adult",
                StartingAge::label,
            ),
            StartingAge::forces,
        ),
        toggle(
            Setting::RedeadsNeedSunsSong,
            place::LOGIC,
            "ReDeads Need Sun's Song",
            "Logic asks for the Sun's Song, and an ocarina to play it on, before it sends Link into a room or grave with ReDeads or Gibdos: the song freezes them. The ReDeads out in the open, as in the ruined Market, ask for nothing. Off, logic expects him past them all without it",
        ),
        choice(
            Setting::ChildStoryNeeds,
            place::LOGIC,
            "Child Story Needs",
            "What brings Zelda's escape over the drawbridge once Link has met her, and with it the gifts in the moat that open a Closed Door of Time. Bosses: Gohma, King Dodongo and Barinade beaten, in any order. Stones: the three Spiritual Stones held, wherever he found them",
            ChildStory::label,
        ),
        choice(
            Setting::AdultStoryNeeds,
            place::LOGIC,
            "Adult Story Needs",
            "What brings the scenes that follow the adult temples. Bosses: Phantom Ganon beaten brings Sheik's Prelude of Light, he, Volvagia and Morpha set Kakariko on fire, where Sheik teaches the Nocturne of Shadow, and Bongo Bongo and Twinrova bring Zelda's Light Arrows. Medallions: those bosses' own medallions held, wherever Link found them. Lake Hylia, Zora's Domain and Kokiri Forest still change once their bosses are beaten",
            AdultStory::label,
        ),
        base(
            choice(
                Setting::GerudoFortress,
                place::AREA_ACCESS,
                "Gerudo Fortress",
                "How the four carpenters in the Gerudo Fortress start. With Normal, all four are jailed, as in the game. With Fast, only the one in the 1 Torch Jail, off the fortress floor, is: the other three cells start open, their carpenters at the valley camp, and freeing the last earns the membership card. With Freed, every cell starts open and the valley bridge is up. Link starts with the membership card and the guards let him by, unless NPC gifts are shuffled: then the card can be anywhere, and the guards watch until he finds it. A cell that starts open has no thief, so her check and her key leave the pool. The cell pots stay checks",
                GerudoFortress::label,
            ),
            GerudoFortress::Normal,
        ),
        toggle(
            Setting::MetZelda,
            place::AREA_ACCESS,
            "Met Zelda",
            "Link starts having met Zelda, with her letter in hand, and Talon and Malon back at Lon Lon Ranch. Her letter's check holds the letter. Impa's check comes at the start (Zelda's Lullaby, unless Songs are shuffled), and Malon's does too when NPC gifts are shuffled. Zelda's Letter and the Weird Egg have been removed from the pool",
        ),
        base(
            choice(
                Setting::WinCondition,
                place::WIN_CONDITION,
                "Win Condition",
                "How Link wins. With Defeat Ganon, he wins by beating Ganon, as in the game. With Triforce Hunt, Triforce pieces join the pool in place of junk, and the ending plays the moment he holds enough of them, wherever he is. His file saves as won first, and loads again past the ending. With Dog Hunt, Link greets all 12 dogs instead, and the ending plays after the last. Richard counts once he's missing, which takes the Kakariko gate open, and the Market's dogs are out at night. Beating Ganon still plays the ending too",
                WinCondition::label,
            ),
            WinCondition::DefeatGanon,
        ),
        any_of(
            &[Requires::is(WinCondition::TriforceHunt)],
            number(
                Setting::TriforcePieces,
                place::WIN_CONDITION,
                "Triforce Pieces",
                "How many Triforce pieces the pool holds with Triforce Hunt. Each takes a junk item's place",
                (1, Hunt::MOST, 1),
                Hunt::TOTAL,
            ),
        ),
        any_of(
            &[Requires::is(WinCondition::TriforceHunt)],
            number(
                Setting::TriforcePiecesNeeded,
                place::WIN_CONDITION,
                "Triforce Pieces Needed",
                "How many Triforce pieces Link needs to win with Triforce Hunt. No more than the pool holds",
                (1, Hunt::MOST, 1),
                Hunt::NEEDED,
            ),
        ),
        base(
            choice(
                Setting::RainbowBridge,
                place::WIN_CONDITION,
                "Rainbow Bridge",
                "What raises the bridge to Ganon's Castle. With Vanilla, Link walks onto the ledge once Zelda has given him the Light Arrows, as in the game. With Open, the bridge stands from the start. Every other option is a goal, and the bridge rises once Link walks onto the ledge with it met, without the Light Arrows first: Six Medallions, Stones and Medallions (all nine), Every Boss (the eight dungeon bosses) or Skulltula Hunt (50 Gold Skulltula tokens). Random rolls one of those four from the seed. With Custom, the bridge waits on a goal of your own",
                Bridge::label,
            ),
            Bridge::Vanilla,
        ),
        any_of(
            &[Requires::is(Bridge::Custom)],
            goal(
                Setting::BridgeGoal,
                place::WIN_CONDITION,
                "Bridge Goal",
                "The bridge's goal with Custom, in the logic's words: `item:` and `beat:` words, `and`, `or`, brackets, `item:NAME*N` for a count, and `N of` a group (medallions, stones, rewards, bosses, dungeons, songs) or a bracketed list. For example `2 of medallions and beat:gohma`",
                GoalPreset::SIX_MEDALLIONS,
            ),
        ),
        base(
            choice(
                Setting::GanonsTrials,
                place::WIN_CONDITION,
                "Ganon's Trials",
                "How many of Ganon's Castle's six trials stand between Link and the tower. With All Six, he clears each one, as in the game. With Done, all six barriers are down from the start. With Set Number, Trials Standing says how many stay up, and the seed chooses which. With Random, the seed rolls that number from 0 to 6, and chooses which",
                Trials::label,
            ),
            Trials::AllSix,
        ),
        any_of(
            &[Requires::is(Trials::Number)],
            number(
                Setting::GanonsTrialsCount,
                place::WIN_CONDITION,
                "Trials Standing",
                "How many trials stay up with Set Number. The others start cleared. At 6 it plays as All Six, and at 0 as Done",
                (0, 6, 1),
                3,
            ),
        ),
        toggle(
            Setting::TrialsNeedMedallions,
            place::WIN_CONDITION,
            "Trials Need Medallions",
            "Each trial's door in Ganon's Castle is barred until Link holds that trial's medallion. A at the bars says which medallion opens them and where it waits. With the Rainbow Bridge on six medallions this adds nothing, since Link has them all by then. Off, the trials are open from the lobby, as in the game",
        ),
        base(
            choice(
                Setting::GanonsBossKey,
                place::WIN_CONDITION,
                "Ganon's Boss Key",
                "With Keys, Ganon's Castle's boss key goes as Small Keys deal it. Every other option is a goal: the key leaves the pool, and Link gets it the moment the goal is met, wherever he is, as Six Medallions, Stones and Medallions (all nine), Every Boss (the eight dungeon bosses) or Skulltula Hunt (50 Gold Skulltula tokens) say. Random rolls one of those four from the seed. Its chest becomes a check. With Custom, the key waits on a goal of your own",
                GanonsBossKey::label,
            ),
            GanonsBossKey::Keys,
        ),
        any_of(
            &[Requires::is(GanonsBossKey::Custom)],
            goal(
                Setting::GanonsBossKeyGoal,
                place::WIN_CONDITION,
                "Ganon's Boss Key Goal",
                "The goal that gives Ganon's Boss Key with Custom, in the words Bridge Goal takes",
                GoalPreset::SIX_MEDALLIONS,
            ),
        ),
        toggle(
            Setting::ShuffleBossSouls,
            place::BOSS_SOULS,
            "Boss Souls",
            "A dungeon's boss isn't in its room until Link holds its soul, and the eight souls are in the pool. Twinrova's covers Koume and Kotake. Off, every boss waits in its room, as in the game",
        ),
        toggle(
            Setting::ShuffleGanonsSoul,
            place::BOSS_SOULS,
            "Ganon's Soul",
            "Ganondorf and Ganon aren't there to fight until Link holds Ganon's soul, which is in the pool. Off, they wait for him, as in the game",
        ),
        toggle(
            Setting::NpcSoulsStory,
            place::NPC_SOULS,
            "NPC Souls: Story",
            "Saria, Darunia, Ruto, Nabooru, Zelda, Sheik, Impa, the Great Fairies, Mido, King Zora, Talon, Malon and the windmill man",
        ),
        toggle(
            Setting::NpcSoulsQuests,
            place::NPC_SOULS,
            "NPC Souls: Quests",
            "The Happy Mask Salesman, the Poe collector, Grog, Fado, the carpenters' boss, Biggoron, the lake scientist, the rolling Goron, the Skull Kids, the frogs, Anju, Ingo, the man on the roof, the dog lady, the Skulltula family, the running man, Link the Goron, Pierre and Bonooru",
        ),
        toggle(
            Setting::NpcSoulsGames,
            place::NPC_SOULS,
            "NPC Souls: Games",
            "The shooting gallery man, the Bombchu Bowling lady, the Treasure Chest Shop's man, the diving game Zora, Dampé, the horseback archery Gerudo and the fishing pond's owner",
        ),
        toggle(
            Setting::NpcSoulsMerchants,
            place::NPC_SOULS,
            "NPC Souls: Merchants",
            "The Kokiri, potion, bazaar, Goron, Zora and Bombchu shopkeepers, the bean seller, the carpet seller, Medigoron, Granny, the beggar and the Business Scrubs",
        ),
        toggle(
            Setting::NpcSoulsOthers,
            place::NPC_SOULS,
            "NPC Souls: Everyone Else",
            "Each of the Kokiri and the Hylians, one soul a person, and the Hylian guards, the Gerudo, the Gorons, the Zoras, the four carpenters, Kaepora Gaebora, the know-it-all brothers and Honey and Darling. Guards and Gerudo still catch Link without theirs",
        ),
        toggle(
            Setting::EnemySoulsSmall,
            place::ENEMY_SOULS,
            "Enemy Souls: Small Enemies",
            "The Keese, Guays, Skulltulas, Skullwalltulas, Gold Skulltulas, Tektites, Deku Babas, Deku Scrubs that fight, Leevers, Octoroks, Shaboms, Bubbles, Stalchildren, Poes, Spikes, Shell Blades, Stingers, Biri, Bari, Tailpasarans, Baby Dodongos and Parasitic Tentacles. They're small in a fight, not in the seed: Skulltulas and Keese hold back the most checks of any enemy",
        ),
        toggle(
            Setting::EnemySoulsTough,
            place::ENEMY_SOULS,
            "Enemy Souls: Tough Enemies",
            "The Stalfos, Wolfos, Lizalfos, Dinolfos, ReDeads, Gibdos, Like Likes, Iron Knuckles, Freezards, Torch Slugs, Dodongos, Peahats, Moblins, Wallmasters, Floormasters, Armos, Anubis and Beamos. Nabooru's Iron Knuckle waits for Nabooru's soul instead",
        ),
        toggle(
            Setting::EnemySoulsMiniBosses,
            place::ENEMY_SOULS,
            "Enemy Souls: Mini-Bosses",
            "Dark Link, Big Octo, the Flare Dancers, Dead Hand, the Poe Sisters and the Gerudo thieves. No thief comes to a carpenter's cell without theirs, so the cell stays locked",
        ),
        toggle(
            Setting::DogSouls,
            place::DOG_SOULS,
            "Dog Souls",
            "Richard and the Market's 11 strays, each with a soul of its own. A Dog Hunt needs all 12. Without one, only Richard's matters, for his owner's reward",
        ),
        base(
            choice(
                Setting::AdultJabuJabu,
                place::AREA_ACCESS,
                "Adult Jabu-Jabu",
                "Jabu-Jabu waits in the frozen fountain for adult Link too, from the start or once the Water sage is done. Adult Link walks in when his mouth is open (the Jabu-Jabu open preset), but only child Link's Boomerang beats the tentacles and Barinade. With dungeon entrances shuffled, his door leads wherever it leads for child Link",
                AdultJabu::label,
            ),
            AdultJabu::Off,
        ),
        base(
            choice(
                Setting::OpenForest,
                place::AREA_ACCESS,
                "Open Forest",
                "Who still blocks child Link in Kokiri Forest. Closed: the Kokiri at the exit until the Great Deku Tree is done, and Mido in front of the tree until Link has a sword and a shield, as in the game. Exit Only: the exit is clear and Mido still blocks. Open: neither blocks",
                OpenForest::label,
            ),
            OpenForest::Closed,
        ),
        base(
            choice(
                Setting::DoorOfTime,
                place::AREA_ACCESS,
                "Door of Time",
                "How the Door of Time opens, so Link can grow up. Closed: Zelda rides out over the drawbridge once Link has met her and done what Child Story Needs asks, and the gifts she throws in the moat open it once he also has the Song of Time. He never has to play it. Song: the Song of Time alone opens it, on either ocarina, with no stones. Open: it stands open from the start. With Song or Open, Zelda and Impa stay until he's met them, and he skips Rauru, whose gift comes at the start. In a randomizer Sheik never blocks the pedestal, so he can put the sword back any time",
                DoorOfTime::label,
            ),
            DoorOfTime::Closed,
        ),
    ]
}
