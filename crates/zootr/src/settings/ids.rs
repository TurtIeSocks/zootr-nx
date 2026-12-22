//! Every setting's id, as the schema, the app and the seed name it.

use crate::prices::Price;
use crate::settings::Skip;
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
        DaySkulltulas = "day-skulltulas";
        BreakablesRespawn = "breakables-respawn";
        /// Bombchus among the drops ([`crate::bombchu_drops`]).
        BombchuDrops = "bombchu-drops";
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
        QuietNavi = "quiet-navi";
        OneTapSongs = "one-tap-songs";
        HookshotSelect = "hookshot-select";
        Enemies = "enemies";
        EnemyOdds = "enemy-odds";
        OneHitKo = "one-hit-ko";
        DamageMultiplier = "damage-multiplier";
        EnemyHealth = "enemy-health";
        EnemySpeed = "enemy-speed";
        FastFishing = "fast-fishing";
        DampeFirstDig = "dampe-first-dig";
        AnjuCuccoCount = "anju-cucco-count";
        BowlingAllPrizes = "bowling-all-prizes";
        MemoryGameOneRound = "memory-game-one-round";
        FishingAnySize = "fishing-any-size";
        BigPoeCount = "big-poe-count";
        ChestGameSureWin = "chest-game-sure-win";
        TalonOneCucco = "talon-one-cucco";
        SkipEponaRace = "skip-epona-race";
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
        StartingAge = "starting-age";
        GerudoFortress = "gerudo-fortress";
        MetZelda = "met-zelda";
        Scrubs = "scrubs";
        NpcGifts = "npc-gifts";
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
        ZeldaLightArrowsHint = "zelda-light-arrows-hint";
        GanondorfHint = "ganondorf-hint";
        OcarinaOfTimeHint = "ocarina-of-time-hint";
        MidoHint = "mido-hint";
        BiggoronHint = "biggoron-hint";
        MaskShopHint = "mask-shop-hint";
        StoneBirdHint = "stone-bird-hint";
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
        Grass = "grass";
        Bushes = "bushes";
        Trees = "trees";
        Hives = "hives";
        ButterflyFairies = "butterfly-fairies";
        Fairies = "fairies";
        Cows = "cows";
        Signs = "signs";
        Fishsanity = "fishsanity";
        Keys = "keys";
        /// A key for each building of the overworld, which the `door-*` logic
        /// words read.
        LockOverworldDoors = "lock-overworld-doors";
        BossKeys = "boss-keys";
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
        OpenWaterfall = "open-waterfall";
        /// The preset whose Deku Tree takes adult Link in.
        AdultDekuTree = "adult-deku-tree";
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
        Skip(Skip);
        /// One row of a seller's price block.
        Price(Price);
    }
}

/// The rule word for [`Setting::OpenForest`] open ([`super::value_word`]),
/// which Starting Age's Adult also forces.
#[cfg(test)]
pub(crate) const FOREST_OPEN: &str = "open-forest=open";
/// The rule word for [`Setting::DoorOfTime`] open ([`super::value_word`]),
/// which Starting Age's Adult also forces.
pub(crate) const DOOR_OPEN: &str = "door-of-time=open";
/// The rule word for [`Setting::DoorOfTime`] at Song.
pub(crate) const DOOR_SONG: &str = "door-of-time=song";
/// [`Setting::DoorOfTime`] Closed's pick, the one that plays Link's first adult
/// scene, which the Altar Legend Hint is told in.
pub(super) const DOOR_CLOSED_PICK: &str = "closed";
/// What each kind of ammo's pack gives at Custom, in
/// [`crate::packs::AMMO`]'s order.
pub(crate) const PACKS: [Setting; crate::packs::KINDS] = [
    Setting::PackBombs,
    Setting::PackBombchus,
    Setting::PackArrows,
    Setting::PackSeeds,
    Setting::PackNuts,
    Setting::PackSticks,
];

/// The rule words for [`Setting::GerudoFortress`] Fast and Freed
/// ([`super::value_word`]).
pub(crate) const FORTRESS_FAST: &str = "gerudo-fortress=fast";
pub(crate) const FORTRESS_FREED: &str = "gerudo-fortress=freed";
/// Gerudo Fortress Freed's pick, which greys Fortress Keys out.
pub(crate) const FORTRESS_FREED_PICK: &str = "freed";
/// Dungeon Rewards' picks that make the nine rewards' givers checks.
pub const REWARDS_ON_BOSSES: &str = "dungeon-rewards=bosses";
pub const REWARDS_ANYWHERE: &str = "dungeon-rewards=anywhere";
/// Dungeon Rewards' pick that keeps each with its giver.
pub(crate) const REWARDS_VANILLA_PICK: &str = "vanilla";
/// Link's Pocket's picks that make it a check.
pub const POCKET_REWARD: &str = "links-pocket=stone-or-medallion";
pub const POCKET_STONE: &str = "links-pocket=stone";
pub const POCKET_MEDALLION: &str = "links-pocket=medallion";
pub const POCKET_ANYTHING: &str = "links-pocket=anything";
/// The rule words for [`Setting::Frogs`] with a check on it
/// ([`super::value_word`]).
pub const FROGS_HEARTS: &str = "frogs=heart-pieces";
pub const FROGS_ALL: &str = "frogs=all";
/// Triforce Hunt's pick, which brings up the two piece counts.
pub(super) const HUNT_PICK: &str = "triforce-hunt";
/// Gossip Stone Hints' pick that says nothing, which greys the hints that
/// ride on the stones.
pub(super) const HINTS_OFF_PICK: &str = "off";
/// Hint Distribution's pick where every stone names an item on the Way of
/// the Hero, which leaves none for a barren area.
pub(super) const THE_WAY_PICK: &str = "the-way";
/// Custom's pick, Rainbow Bridge's and Ganon's Boss Key's alike, which
/// brings up the gate's goal field.
pub(super) const CUSTOM_PICK: &str = "custom";
/// Ice Traps' pick that makes none.
pub(super) const ICE_TRAPS_OFF_PICK: &str = "off";
/// Dungeon Entrances' pick that shuffles nothing.
pub(super) const DUNGEON_ENTRANCES_OFF_PICK: &str = "off";
/// Boss Entrances' pick that shuffles nothing.
pub(super) const BOSS_ENTRANCES_OFF_PICK: &str = "off";
/// The rule word for [`Setting::Beans`] Shuffled ([`super::value_word`]),
/// which deals the bean seller's check.
pub const BEANS_SHUFFLED: &str = "beans=shuffled";
/// Beans Vanilla's pick, which greys out what needs a shuffled bean.
pub(super) const BEANS_VANILLA_PICK: &str = "vanilla";
/// Enemies Vanilla's pick, which greys out the odds and the kinds.
pub(crate) const ENEMIES_VANILLA_PICK: &str = "vanilla";
/// Business Scrubs' pick that deals no scrub, which greys out its prices.
pub(super) const SCRUBS_OFF_PICK: &str = "off";
