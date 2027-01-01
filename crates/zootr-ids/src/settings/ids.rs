//! Every setting's id, as the schema, the app and the seed name it.

use crate::prices::Price;
use crate::settings::TrickAt;
use crate::typed::words;

words! {
    /// A setting, named as `--setting` spells it. Saved seeds, favorites and
    /// share codes hold the word, so a renamed variant keeps it.
    Setting {
        ChestSize = "chest-size";
        ChestLooks = "chest-looks";
        Logic = "logic";
        Chests = "chests";
        BossRushChests = "boss-rush-chests";
        DreamBreakables = "dream-breakables";
        ProgressiveItems = "progressive-items";
        Bombchus = "bombchus";
        ShuffleNutBag = "shuffle-nut-bag";
        ShuffleStickBag = "shuffle-stick-bag";
        ShuffleKokiriWallet = "shuffle-kokiri-wallet";
        FullWallets = "full-wallets";
        Beggar = "beggar";
        FishermansHat = "fishermans-hat";
        ShuffleLift = "shuffle-lift";
        ShuffleSwim = "shuffle-swim";
        ShuffleJump = "shuffle-jump";
        ShuffleMasks = "shuffle-masks";
        BunnyHoodSpeed = "bunny-hood-speed";
        /// Each dungeon boss's soul in the pool, which the `soul-*` logic words
        /// read.
        ShuffleBossSouls = "shuffle-boss-souls";
        /// Ganon's soul in the pool, which the `soul-ganon` logic word reads.
        ShuffleGanonsSoul = "shuffle-ganons-soul";
        /// Each group of people's souls in the pool (`npcs`), which the
        /// `soul-*` logic words read.
        NpcSoulsStory = "npc-souls-story";
        NpcSoulsQuests = "npc-souls-quests";
        NpcSoulsGames = "npc-souls-games";
        NpcSoulsMerchants = "npc-souls-merchants";
        NpcSoulsOthers = "npc-souls-others";
        /// Each group of enemies' souls in the pool (`foes`), which the same
        /// words read.
        EnemySoulsSmall = "enemy-souls-small";
        EnemySoulsTough = "enemy-souls-tough";
        EnemySoulsMiniBosses = "enemy-souls-mini-bosses";
        /// The 12 dogs' souls in the pool (`dogs`), which the same words read.
        DogSouls = "dog-souls";
        DaySkulltulas = "day-skulltulas";
        BreakablesRespawn = "breakables-respawn";
        /// Bombchus among the drops (`drops::bombchus`).
        BombchuDrops = "bombchu-drops";
        /// How much ammo one drop leaves (`drops`).
        DropSizes = "drop-sizes";
        DropBombs = "drop-bombs";
        DropBombchus = "drop-bombchus";
        /// Arrows or Deku Seeds: the game drops both from one row, by age.
        DropArrows = "drop-arrows";
        DropNuts = "drop-nuts";
        DropSticks = "drop-sticks";
        BreakableDrops = "breakable-drops";
        BreakableDropHearts = "breakable-drop-hearts";
        BreakableDropMagic = "breakable-drop-magic";
        BreakableDropAmmo = "breakable-drop-ammo";
        BreakableDropRupees = "breakable-drop-rupees";
        EnemyDrops = "enemy-drops";
        EnemyDropHearts = "enemy-drop-hearts";
        EnemyDropMagic = "enemy-drop-magic";
        EnemyDropAmmo = "enemy-drop-ammo";
        EnemyDropRupees = "enemy-drop-rupees";
        /// How much an ammo pack gives ([`crate::packs`]).
        PackSizes = "pack-sizes";
        PackBombs = "pack-bombs";
        PackBombchus = "pack-bombchus";
        PackArrows = "pack-arrows";
        PackSeeds = "pack-seeds";
        PackNuts = "pack-nuts";
        PackSticks = "pack-sticks";
        UnusableAmmo = "unusable-ammo";
        StandInRupee = "stand-in-rupee";
        RupeesForAmmo = "rupees-for-ammo";
        FillerFish = "filler-fish";
        FillerSigns = "filler-signs";
        FillerPlants = "filler-plants";
        FillerBoulders = "filler-boulders";
        FillerBreakables = "filler-breakables";
        FillerThanks = "filler-thanks";
        FillerRefills = "filler-refills";
        FillerKeys = "filler-keys";
        FillerStarted = "filler-started";
        /// The Magic Meter in the pool, and only it or Doubled Magic turns the
        /// meter on. Off, the first magic item does, as in the game.
        ShuffleMagicMeter = "shuffle-magic-meter";
        /// Enhancements' Blue Fire Arrows, which the `blue-fire` logic word reads.
        BlueFireArrows = "blue-fire-arrows";
        /// Pro's No Lens of Truth, which the `lens` logic word reads.
        TrickNoLens = "trick-no-lens";
        /// Pro's No Goron Tunic, which the `goron-tunic` logic word reads.
        TrickNoGoronTunic = "trick-no-goron-tunic";
        /// Pro's No Zora Tunic, which the `zora-tunic` logic word reads.
        TrickNoZoraTunic = "trick-no-zora-tunic";
        /// Pro's 3F Deku Without Range, which the Deku Tree lobby's way up to its
        /// 3F reads.
        TrickDeku3fNoRange = "trick-deku-3f-no-range";
        /// Pro's Reverse Mirage Desert, which the Haunted Wasteland's way back
        /// from the Desert Colossus reads.
        TrickReverseMirageDesert = "trick-reverse-mirage-desert";
        /// Pro's Lake Bean Hover, which the `lake-sun` logic word reads.
        TrickLakeBeanHover = "trick-lake-bean-hover";
        /// Pro's Adult Deku Water Room, which the `deku-water-room` logic word
        /// reads.
        TrickDekuWaterRoom = "trick-deku-water-room";
        /// Pro's Deku Basement by Din's Fire, which the Deku Tree lobby's way
        /// down to its basement reads.
        TrickDekuBasementDinsFire = "trick-deku-basement-dins-fire";
        /// Pro's Dodongo's Cavern Torches by Bow, which the torches of its
        /// torch room read.
        TrickDcTorchesBow = "trick-dc-torches-bow";
        /// Pro's Dodongo's Cavern Side Room by Baby Dodongo, which the cracked
        /// wall of its Gold Skulltula's side room reads.
        TrickDcBabyDodongoWall = "trick-dc-baby-dodongo-wall";
        TrickWindmillBoomerang = "trick-windmill-boomerang";
        /// Pro's Explosives Break Breakables, which the `blast` logic word reads.
        ExplosivesBreakables = "explosives-breakables";
        /// Logic's ReDeads Need Sun's Song, which the `pass-redeads` logic word
        /// reads.
        RedeadsNeedSunsSong = "redeads-need-suns-song";
        QuietNavi = "quiet-navi";
        OneTapSongs = "one-tap-songs";
        HookshotSelect = "hookshot-select";
        Enemies = "enemies";
        EnemyOdds = "enemy-odds";
        /// Where Richard and the Market's strays are.
        Dogs = "dogs";
        /// Dogs moved anywhere can be in dungeons too.
        DogsInDungeons = "dogs-in-dungeons";
        OneHitKo = "one-hit-ko";
        DamageMultiplier = "damage-multiplier";
        EnemyHealth = "enemy-health";
        EnemySpeed = "enemy-speed";
        FastFishing = "fast-fishing";
        DampeFirstDig = "dampe-first-dig";
        AnjuCuccoCount = "anju-cucco-count";
        BowlingAllPrizes = "bowling-all-prizes";
        MemoryGameOneRound = "memory-game-one-round";
        FastTheater = "fast-theater";
        FastSongs = "fast-songs";
        FishingAnySize = "fishing-any-size";
        BigPoeCount = "big-poe-count";
        ChestGameSureWin = "chest-game-sure-win";
        TalonOneCucco = "talon-one-cucco";
        SkipEponaRace = "skip-epona-race";
        SkipCutscenes = "skip-cutscenes";
        KeepProgress = "keep-progress";
        KeyColors = "key-colors";
        MenuCycling = "menu-cycling";
        RandomizerTab = "randomizer-tab";
        ReturnToStart = "return-to-start";
        BiggoronNoClock = "biggoron-no-clock";
        /// Time Savers' Kaepora Always Flies, which the summit owl's ride reads.
        OwlAlwaysFlies = "owl-always-flies";
        OpenForest = "open-forest";
        DoorOfTime = "door-of-time";
        ChildStoryNeeds = "child-story-needs";
        AdultStoryNeeds = "adult-story-needs";
        StartingAge = "starting-age";
        GerudoFortress = "gerudo-fortress";
        MetZelda = "met-zelda";
        Scrubs = "scrubs";
        NpcGifts = "npc-gifts";
        TenTokenReward = "ten-token-reward";
        TwentyTokenReward = "twenty-token-reward";
        ThirtyTokenReward = "thirty-token-reward";
        FortyTokenReward = "forty-token-reward";
        FiftyTokenReward = "fifty-token-reward";
        HundredTokenReward = "hundred-token-reward";
        DungeonRewards = "dungeon-rewards";
        LinksPocket = "links-pocket";
        Songs = "songs";
        Frogs = "frogs";
        WinCondition = "win-condition";
        /// The Triforce pieces in the pool, with Triforce Hunt.
        TriforcePieces = "triforce-pieces";
        /// The Triforce pieces Link needs to win, with Triforce Hunt.
        TriforcePiecesNeeded = "triforce-pieces-needed";
        RainbowBridge = "rainbow-bridge";
        /// The bridge's goal, with Custom.
        BridgeGoal = "bridge-goal";
        GanonsTrials = "ganons-trials";
        GanonsTrialsCount = "ganons-trials-count";
        TrialsNeedMedallions = "trials-need-medallions";
        Hints = "hints";
        HintDistribution = "hint-distribution";
        HintClarity = "hint-clarity";
        BarrenHints = "barren-hints";
        EntranceHints = "entrance-hints";
        DampesDiary = "dampes-diary";
        TenTokenHint = "ten-token-hint";
        TwentyTokenHint = "twenty-token-hint";
        ThirtyTokenHint = "thirty-token-hint";
        FortyTokenHint = "forty-token-hint";
        FiftyTokenHint = "fifty-token-hint";
        HundredTokenHint = "hundred-token-hint";
        AltarHint = "altar-hint";
        SheikLightArrowsHint = "sheik-light-arrows-hint";
        OcarinaOfTimeHint = "ocarina-of-time-hint";
        MidoHint = "mido-hint";
        BiggoronHint = "biggoron-hint";
        MaskShopHint = "mask-shop-hint";
        StoneBirdHint = "stone-bird-hint";
        /// What a chained boss door says of its boss key.
        BossDoorHints = "boss-door-hints";
        MapsCompasses = "maps-compasses";
        Shopsanity = "shopsanity";
        ShopSlots = "shop-slots";
        GateShopShields = "gate-shop-shields";
        Freestanding = "freestanding";
        LooseItems = "loose-items";
        GoldSkulltulas = "gold-skulltulas";
        BossHearts = "boss-hearts";
        Pots = "pots";
        Crates = "crates";
        Rocks = "rocks";
        SmashableWalls = "smashable-walls";
        Grass = "grass";
        /// The tall grass shrubs, a bigger model of the same plant.
        TallGrass = "tall-grass";
        /// The grass the game places in Hyrule Field, of the Kokiri plants.
        FieldGrass = "field-grass";
        Bushes = "bushes";
        Trees = "trees";
        Hives = "hives";
        ButterflyFairies = "butterfly-fairies";
        /// Each fairy lying loose in the world.
        LooseFairies = "loose-fairies";
        /// Each fairy of the fairy fountains, back with every load.
        FairyFountainFairies = "fairy-fountain-fairies";
        /// Each fairy a song calls up from a Gossip Stone.
        GossipStoneFairies = "gossip-stone-fairies";
        /// Each fairy Song of Storms calls up at a planted bean sprout.
        BeanSproutFairies = "bean-sprout-fairies";
        /// Each fairy the Sun's Song and Song of Storms call up at their
        /// own spots.
        SongSpotFairies = "song-spot-fairies";
        /// Each group of enemies whose first defeat is a check.
        EnemyDropsSmall = "enemy-drops-small";
        EnemyDropsTough = "enemy-drops-tough";
        EnemyDropsMiniBosses = "enemy-drops-mini-bosses";
        Cows = "cows";
        Signs = "signs";
        /// A spot both ages have a copy of is one check.
        MergeAges = "merge-ages";
        Fishsanity = "fishsanity";
        Keys = "keys";
        /// A key for each building of the overworld, which the `door-*` logic
        /// words read.
        LockOverworldDoors = "lock-overworld-doors";
        /// Whether shuffled small keys come as a ring for each dungeon.
        KeyRings = "key-rings";
        BossKeys = "boss-keys";
        /// The Water Temple and the Spirit Temple each get one small key
        /// more than they have locks.
        SpareSmallKeys = "spare-small-keys";
        GanonsBossKey = "ganons-boss-key";
        /// The goal that gives Ganon's Boss Key, with Custom.
        GanonsBossKeyGoal = "ganons-boss-key-goal";
        FortressKeys = "fortress-keys";
        SilverRupees = "silver-rupees";
        IceTraps = "ice-traps";
        IceTrapNames = "ice-trap-names";
        ShuffleDungeonEntrances = "shuffle-dungeon-entrances";
        ShuffleOverworldEntrances = "shuffle-overworld-entrances";
        ShuffleBossEntrances = "shuffle-boss-entrances";
        ShuffleInteriorEntrances = "shuffle-interior-entrances";
        ShuffleGrottoEntrances = "shuffle-grotto-entrances";
        ShuffleSpawns = "shuffle-spawns";
        ShuffleWarpSongs = "shuffle-warp-songs";
        ShuffleOwlDrops = "shuffle-owl-drops";
        MixedEntrancePools = "mixed-entrance-pools";
        DecoupledEntrances = "decoupled-entrances";
        AdultJabuJabu = "adult-jabu-jabu";
        Merchants = "merchants";
        EarlyGranny = "early-granny";
        Beans = "beans";
        PlantBeans = "plant-beans";
        TradeChain = "trade-chain";
        RunningRace = "running-race";
        MasterSwordShuffle = "master-sword-shuffle";
        KingZoraMoved = "king-zora-moved";
        JabuOpen = "jabu-open";
        RutoInJabu = "ruto-in-jabu";
        /// The preset that opens the forest for adult Link. Child Link's is
        /// [`Self::OpenForest`].
        OpenForestAdult = "open-forest-adult";
        KakarikoGate = "kakariko-gate";
        /// The preset that opens the Kakariko gate once Link has Zelda's Letter.
        KakarikoGateLetter = "kakariko-gate-letter";
        OpenWaterfall = "open-waterfall";
        /// The preset whose Deku Tree takes adult Link in.
        AdultDekuTree = "adult-deku-tree";
        /// The preset that fills Lake Hylia for adult Link (`lake`).
        LakeRefilled = "lake-refilled";
        /// The preset that thaws Zora's Domain before Morpha.
        ZorasDomainThawed = "zoras-domain-thawed";
        /// The preset that brings the Fire Arrows' shot before Morpha.
        EarlyFireArrows = "early-fire-arrows";
        /// The preset whose dungeons have their shortcuts to the boss open.
        DungeonShortcuts = "dungeon-shortcuts";
        Menus = "menus";
        NoTutorials = "no-tutorials";
        NoPickupTexts = "no-pickup-texts";
        /// The preset whose mask quest is over, Link holding every mask.
        MaskQuestDone = "mask-quest-done";
        /// What a new game starts with ([`crate::starting::Start`]).
        StartInventory = "start-inventory";
        BothAgesKokiriSword = "both-ages-kokiri-sword";
        BothAgesMasterSword = "both-ages-master-sword";
        BothAgesGiantsKnife = "both-ages-giants-knife";
        BothAgesBiggoronSword = "both-ages-biggoron-sword";
        BothAgesDekuShield = "both-ages-deku-shield";
        BothAgesMirrorShield = "both-ages-mirror-shield";
        BothAgesBow = "both-ages-bow";
        BothAgesSlingshot = "both-ages-slingshot";
        BothAgesHammer = "both-ages-hammer";
        BothAgesHookshot = "both-ages-hookshot";
        BothAgesLongshot = "both-ages-longshot";
        BothAgesBoomerang = "both-ages-boomerang";
        BothAgesDekuSticks = "both-ages-deku-sticks";
        BothAgesIronBoots = "both-ages-iron-boots";
        BothAgesHoverBoots = "both-ages-hover-boots";
        BothAgesZoraTunic = "both-ages-zora-tunic";
        BothAgesGoronTunic = "both-ages-goron-tunic";
        BothAgesSilverGauntlets = "both-ages-silver-gauntlets";
        BothAgesGoldenGauntlets = "both-ages-golden-gauntlets";
        EnemyStalfos = "enemy-stalfos";
        EnemyRedead = "enemy-redead";
        EnemyGibdo = "enemy-gibdo";
        EnemyWolfos = "enemy-wolfos";
        EnemyMoblin = "enemy-moblin";
        EnemyDodongo = "enemy-dodongo";
        EnemyBabyDodongo = "enemy-baby-dodongo";
        EnemyDinolfos = "enemy-dinolfos";
        EnemyLizalfos = "enemy-lizalfos";
        EnemyIronKnuckle = "enemy-iron-knuckle";
        EnemyDarkLink = "enemy-dark-link";
        EnemyLikeLike = "enemy-like-like";
        EnemyFloormaster = "enemy-floormaster";
        EnemyArmos = "enemy-armos";
        EnemyAnubis = "enemy-anubis";
        EnemyBeamos = "enemy-beamos";
        EnemyFreezard = "enemy-freezard";
        EnemyLeever = "enemy-leever";
        EnemyTektite = "enemy-tektite";
        EnemyDekuBaba = "enemy-deku-baba";
        EnemyTorchSlug = "enemy-torch-slug";
        EnemyTailpasaran = "enemy-tailpasaran";
        EnemySpike = "enemy-spike";
        EnemyKeese = "enemy-keese";
        EnemyGuay = "enemy-guay";
        EnemyBubble = "enemy-bubble";
        EnemyShabom = "enemy-shabom";
        EnemyPeahat = "enemy-peahat";
        EnemyPoe = "enemy-poe";
        EnemyBiri = "enemy-biri";
        EnemyBari = "enemy-bari";
        EnemySkulltula = "enemy-skulltula";
        EnemySkullwalltula = "enemy-skullwalltula";
        EnemyOctorok = "enemy-octorok";
        EnemyStinger = "enemy-stinger";
        EnemyShellBlade = "enemy-shell-blade";
    } and {
        /// One row of a seller's price block.
        Price(Price);
        /// One of Pro's items done without in one place.
        TrickAt(TrickAt);
    }
}

/// What each kind of ammo's pack gives at Custom, in
/// [`crate::packs::AMMO`]'s order.
pub const PACKS: [Setting; crate::packs::KINDS] = [
    Setting::PackBombs,
    Setting::PackBombchus,
    Setting::PackArrows,
    Setting::PackSeeds,
    Setting::PackNuts,
    Setting::PackSticks,
];

/// What each source's checks bring, by [`crate::checks::Filler`].
pub const FILLERS: [Setting; crate::checks::Filler::SOURCES] = [
    Setting::FillerFish,
    Setting::FillerSigns,
    Setting::FillerPlants,
    Setting::FillerBoulders,
    Setting::FillerBreakables,
    Setting::FillerThanks,
    Setting::FillerRefills,
    Setting::FillerKeys,
    Setting::FillerStarted,
];

/// Each kind of fairy, each with its own switch, in the order the app shows
/// them. The butterflies have their own ([`Setting::ButterflyFairies`]).
pub const FAIRIES: [Setting; 5] = [
    Setting::LooseFairies,
    Setting::FairyFountainFairies,
    Setting::GossipStoneFairies,
    Setting::BeanSproutFairies,
    Setting::SongSpotFairies,
];

/// The House of Skulltula's rewards, by the tokens each asks for.
pub const TOKEN_REWARDS: [(u32, Setting); 6] = [
    (10, Setting::TenTokenReward),
    (20, Setting::TwentyTokenReward),
    (30, Setting::ThirtyTokenReward),
    (40, Setting::FortyTokenReward),
    (50, Setting::FiftyTokenReward),
    (100, Setting::HundredTokenReward),
];
