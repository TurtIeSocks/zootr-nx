//! Every setting's id, as the schema, the app and the seed name it.

pub const SKIP_ALL: &str = "skip-cutscenes";
pub const SKIP_INTRO: &str = "skip-intro";
pub(super) const SKIP_SARIA: &str = "skip-saria";
pub(super) const SKIP_OWL: &str = "skip-owl";
pub(super) const SKIP_GREAT_DEKU: &str = "skip-great-deku";
pub(super) const SKIP_ARRIVALS: &str = "skip-arrivals";
pub const CHEST_SIZE: &str = "chest-size";
pub(crate) const CHEST_LOOKS: &str = "chest-looks";
pub(crate) const LOGIC: &str = "logic";
pub const CHESTS: &str = "chests";
pub(crate) const BOSS_RUSH_CHESTS: &str = "boss-rush-chests";
pub const PROGRESSIVE: &str = "progressive-items";
pub(crate) const BOMBCHUS: &str = "bombchus";
pub(crate) const SHUFFLE_NUT_BAG: &str = "shuffle-nut-bag";
pub(crate) const SHUFFLE_STICK_BAG: &str = "shuffle-stick-bag";
pub(crate) const SHUFFLE_KOKIRI_WALLET: &str = "shuffle-kokiri-wallet";
pub(crate) const FULL_WALLETS: &str = "full-wallets";
pub(crate) const BEGGAR: &str = "beggar";
pub(crate) const FISHERMANS_HAT: &str = "fishermans-hat";
pub(crate) const SHUFFLE_LIFT: &str = "shuffle-lift";
pub(crate) const SHUFFLE_SWIM: &str = "shuffle-swim";
pub(crate) const SHUFFLE_JUMP: &str = "shuffle-jump";
pub const SHUFFLE_MASKS: &str = "shuffle-masks";
pub(crate) const BUNNY_HOOD_SPEED: &str = "bunny-hood-speed";
/// Each dungeon boss's soul in the pool, which the `soul-*` logic words
/// read.
pub const SHUFFLE_BOSS_SOULS: &str = "shuffle-boss-souls";
/// Ganon's soul in the pool, which the `soul-ganon` logic word reads.
pub const SHUFFLE_GANONS_SOUL: &str = "shuffle-ganons-soul";
pub(super) const DAY_SKULLTULAS: &str = "day-skulltulas";
pub(crate) const BREAKABLES_RESPAWN: &str = "breakables-respawn";
/// Bombchus among the drops ([`crate::bombchu_drops`]).
pub(crate) const BOMBCHU_DROPS: &str = "bombchu-drops";
/// How much an ammo pack gives ([`crate::packs`]).
pub(crate) const PACK_SIZES: &str = "pack-sizes";
/// What each kind of ammo's pack gives at Custom, in
/// [`crate::packs::AMMO`]'s order.
pub(crate) const PACKS: [&str; crate::packs::KINDS] = [
    "pack-bombs",
    "pack-bombchus",
    "pack-arrows",
    "pack-seeds",
    "pack-nuts",
    "pack-sticks",
];
pub(crate) const UNUSABLE_AMMO: &str = "unusable-ammo";
pub(crate) const STAND_IN_RUPEE: &str = "stand-in-rupee";
pub(crate) const RUPEES_FOR_AMMO: &str = "rupees-for-ammo";
/// What each source's checks bring, by [`crate::filler::Filler`].
pub(crate) const FILLERS: [&str; crate::filler::SOURCES] = [
    "filler-fish",
    "filler-signs",
    "filler-plants",
    "filler-boulders",
    "filler-breakables",
    "filler-thanks",
    "filler-refills",
    "filler-keys",
    "filler-started",
];
/// The Magic Meter in the pool, and only it or Doubled Magic turns the
/// meter on. Off, the first magic item does, as in the game.
pub(crate) const SHUFFLE_MAGIC_METER: &str = "shuffle-magic-meter";
/// Enhancements' Blue Fire Arrows, which the `blue-fire` logic word reads.
pub(crate) const BLUE_FIRE_ARROWS: &str = "blue-fire-arrows";
/// Pro's No Lens of Truth, which the `lens` logic word reads.
pub const TRICK_NO_LENS: &str = "trick-no-lens";
/// Pro's No Goron Tunic, which the `goron-tunic` logic word reads.
pub(crate) const TRICK_NO_GORON_TUNIC: &str = "trick-no-goron-tunic";
/// Pro's No Zora Tunic, which the `zora-tunic` logic word reads.
pub(crate) const TRICK_NO_ZORA_TUNIC: &str = "trick-no-zora-tunic";
/// Pro's 3F Deku Without Range, which the Deku Tree lobby's way up to its
/// 3F reads.
pub(crate) const TRICK_DEKU_3F_NO_RANGE: &str = "trick-deku-3f-no-range";
/// Pro's Reverse Mirage Desert, which the Haunted Wasteland's way back
/// from the Desert Colossus reads.
pub(crate) const TRICK_REVERSE_MIRAGE_DESERT: &str = "trick-reverse-mirage-desert";
pub(super) const QUIET_NAVI: &str = "quiet-navi";
pub(crate) const ONE_TAP_SONGS: &str = "one-tap-songs";
pub(crate) const HOOKSHOT_SELECT: &str = "hookshot-select";
pub(crate) const ENEMIES: &str = "enemies";
pub(crate) const ENEMY_ODDS: &str = "enemy-odds";
pub(crate) const ONE_HIT_KO: &str = "one-hit-ko";
pub(crate) const DAMAGE_MULTIPLIER: &str = "damage-multiplier";
pub(crate) const ENEMY_HEALTH: &str = "enemy-health";
pub(crate) const ENEMY_SPEED: &str = "enemy-speed";
pub(crate) const FAST_FISHING: &str = "fast-fishing";
pub(crate) const DAMPE_FIRST_DIG: &str = "dampe-first-dig";
pub(crate) const ANJU_CUCCOS: &str = "anju-cucco-count";
pub(crate) const BOWLING_ALL_PRIZES: &str = "bowling-all-prizes";
pub(crate) const MEMORY_GAME_ONE_ROUND: &str = "memory-game-one-round";
pub(crate) const FISHING_ANY_SIZE: &str = "fishing-any-size";
pub(crate) const BIG_POES: &str = "big-poe-count";
pub(crate) const CHEST_GAME_SURE_WIN: &str = "chest-game-sure-win";
pub(crate) const TALON_ONE_CUCCO: &str = "talon-one-cucco";
pub(crate) const SKIP_EPONA_RACE: &str = "skip-epona-race";
pub(crate) const KEEP_PROGRESS: &str = "keep-progress";
pub(crate) const KEY_COLORS: &str = "key-colors";
pub(crate) const MENU_CYCLING: &str = "menu-cycling";
pub(crate) const RANDOMIZER_TAB: &str = "randomizer-tab";
pub(crate) const RETURN_TO_START: &str = "return-to-start";
pub(crate) const BIGGORON_NO_CLOCK: &str = "biggoron-no-clock";
/// Time Savers' Kaepora Always Flies, which the summit owl's ride reads.
pub(crate) const OWL_ALWAYS_FLIES: &str = "owl-always-flies";
pub const OPEN_FOREST: &str = "open-forest";
/// The rule word for [`OPEN_FOREST`] open ([`value_word`]), which Starting
/// Age's Adult also forces.
pub(crate) const FOREST_OPEN: &str = "open-forest=open";
pub const DOOR_OF_TIME: &str = "door-of-time";
/// The rule word for [`DOOR_OF_TIME`] open ([`value_word`]), which Starting
/// Age's Adult also forces.
pub(crate) const DOOR_OPEN: &str = "door-of-time=open";
/// The rule word for [`DOOR_OF_TIME`] at Song.
pub(crate) const DOOR_SONG: &str = "door-of-time=song";
/// [`DOOR_OF_TIME`] Closed's pick, the one that plays Link's first adult
/// scene, which the Altar Legend Hint is told in.
pub(super) const DOOR_CLOSED_PICK: &str = "closed";
pub(crate) const STARTING_AGE: &str = "starting-age";
pub const GERUDO_FORTRESS: &str = "gerudo-fortress";
pub const MET_ZELDA: &str = "met-zelda";
/// The rule words for [`GERUDO_FORTRESS`] Fast and Freed ([`value_word`]).
pub(crate) const FORTRESS_FAST: &str = "gerudo-fortress=fast";
pub(crate) const FORTRESS_FREED: &str = "gerudo-fortress=freed";
/// Gerudo Fortress Freed's pick, which greys Fortress Keys out.
pub(crate) const FORTRESS_FREED_PICK: &str = "freed";
pub const SCRUBS: &str = "scrubs";
pub const NPC_GIFTS: &str = "npc-gifts";
pub(crate) const HUNDRED_TOKENS: &str = "hundred-token-reward";
pub const DUNGEON_REWARDS: &str = "dungeon-rewards";
/// Dungeon Rewards' picks that make the nine rewards' givers checks.
pub const REWARDS_ON_BOSSES: &str = "dungeon-rewards=bosses";
pub const REWARDS_ANYWHERE: &str = "dungeon-rewards=anywhere";
/// Dungeon Rewards' pick that keeps each with its giver.
pub(crate) const REWARDS_VANILLA_PICK: &str = "vanilla";
pub const LINKS_POCKET: &str = "links-pocket";
/// Link's Pocket's picks that make it a check.
pub const POCKET_REWARD: &str = "links-pocket=stone-or-medallion";
pub const POCKET_STONE: &str = "links-pocket=stone";
pub const POCKET_MEDALLION: &str = "links-pocket=medallion";
pub const POCKET_ANYTHING: &str = "links-pocket=anything";
pub const SONGS: &str = "songs";
pub const FROGS: &str = "frogs";
/// The rule words for [`FROGS`] with a check on it ([`value_word`]).
pub const FROGS_HEARTS: &str = "frogs=heart-pieces";
pub const FROGS_ALL: &str = "frogs=all";
pub const WIN_CONDITION: &str = "win-condition";
/// Triforce Hunt's pick, which brings up the two piece counts.
pub(super) const HUNT_PICK: &str = "triforce-hunt";
/// The Triforce pieces in the pool, with Triforce Hunt.
pub(crate) const TRIFORCE_PIECES: &str = "triforce-pieces";
/// The Triforce pieces Link needs to win, with Triforce Hunt.
pub(crate) const TRIFORCE_PIECES_NEEDED: &str = "triforce-pieces-needed";
pub const BRIDGE: &str = "rainbow-bridge";
/// The bridge's goal, with Custom.
pub const BRIDGE_GOAL: &str = "bridge-goal";
pub const TRIALS: &str = "ganons-trials";
pub(super) const HINTS: &str = "hints";
/// Gossip Stone Hints' pick that says nothing, which greys the hints that
/// ride on the stones.
pub(super) const HINTS_OFF_PICK: &str = "off";
pub(crate) const HINT_DISTRIBUTION: &str = "hint-distribution";
/// Hint Distribution's pick where every stone names an item on the Way of
/// the Hero, which leaves none for a barren area.
pub(super) const THE_WAY_PICK: &str = "the-way";
pub(crate) const HINT_CLARITY: &str = "hint-clarity";
pub(crate) const BARREN_HINTS: &str = "barren-hints";
pub(crate) const ENTRANCE_HINTS: &str = "entrance-hints";
pub(crate) const DAMPES_DIARY: &str = "dampes-diary";
pub(crate) const TOKEN_10: &str = "ten-token-hint";
pub(crate) const TOKEN_20: &str = "twenty-token-hint";
pub(crate) const TOKEN_30: &str = "thirty-token-hint";
pub(crate) const TOKEN_40: &str = "forty-token-hint";
pub(crate) const TOKEN_50: &str = "fifty-token-hint";
pub(crate) const TOKEN_100: &str = "hundred-token-hint";
pub(crate) const ALTAR: &str = "altar-hint";
pub(crate) const ZELDA_ARROWS: &str = "zelda-light-arrows-hint";
pub(crate) const GANONDORF: &str = "ganondorf-hint";
pub(crate) const OCARINA_TIME: &str = "ocarina-of-time-hint";
pub(crate) const MIDO: &str = "mido-hint";
pub(crate) const BIGGORON: &str = "biggoron-hint";
pub(crate) const MASK_SHOP: &str = "mask-shop-hint";
pub(crate) const STONE_BIRD: &str = "stone-bird-hint";
pub const MAPS_COMPASSES: &str = "maps-compasses";
pub const SHOPS: &str = "shopsanity";
pub(crate) const SHOP_SLOTS: &str = "shop-slots";
pub(crate) const GATE_SHOP_SHIELDS: &str = "gate-shop-shields";
pub const FREESTANDING: &str = "freestanding";
pub const LOOSE_ITEMS: &str = "loose-items";
pub const SKULLTULAS: &str = "gold-skulltulas";
pub const BOSS_HEARTS: &str = "boss-hearts";
pub const POTS: &str = "pots";
pub const CRATES: &str = "crates";
pub const ROCKS: &str = "rocks";
pub const GRASS: &str = "grass";
pub const BUSHES: &str = "bushes";
pub const TREES: &str = "trees";
pub const HIVES: &str = "hives";
pub const BUTTERFLY_FAIRIES: &str = "butterfly-fairies";
pub const FAIRIES: &str = "fairies";
pub const COWS: &str = "cows";
pub const SIGNS: &str = "signs";
pub(crate) const FISHSANITY: &str = "fishsanity";
pub const KEYS: &str = "keys";
/// A key for each building of the overworld, which the `door-*` logic
/// words read.
pub const LOCK_DOORS: &str = "lock-overworld-doors";
pub(crate) const BOSS_KEYS: &str = "boss-keys";
pub const GANONS_BOSS_KEY: &str = "ganons-boss-key";
/// The goal that gives Ganon's Boss Key, with Custom.
pub const GANONS_BOSS_KEY_GOAL: &str = "ganons-boss-key-goal";
/// Custom's pick, Rainbow Bridge's and Ganon's Boss Key's alike, which
/// brings up the gate's goal field.
pub(super) const CUSTOM_PICK: &str = "custom";
pub(crate) const FORTRESS_KEYS: &str = "fortress-keys";
pub(crate) const SILVER_RUPEES: &str = "silver-rupees";
pub const ICE_TRAPS: &str = "ice-traps";
pub(crate) const ICE_TRAP_NAMES: &str = "ice-trap-names";
/// Ice Traps' pick that makes none.
pub(super) const ICE_TRAPS_OFF_PICK: &str = "off";
pub const DUNGEON_ENTRANCES: &str = "shuffle-dungeon-entrances";
pub const OVERWORLD_ENTRANCES: &str = "shuffle-overworld-entrances";
pub const BOSS_ENTRANCES: &str = "shuffle-boss-entrances";
pub const INTERIOR_ENTRANCES: &str = "shuffle-interior-entrances";
pub const GROTTO_ENTRANCES: &str = "shuffle-grotto-entrances";
pub const SPAWNS: &str = "shuffle-spawns";
pub const SHUFFLE_WARP_SONGS: &str = "shuffle-warp-songs";
pub const SHUFFLE_OWL_DROPS: &str = "shuffle-owl-drops";
pub(crate) const MIXED_ENTRANCES: &str = "mixed-entrance-pools";
pub(crate) const DECOUPLED_ENTRANCES: &str = "decoupled-entrances";
/// Dungeon Entrances' pick that shuffles nothing.
pub(super) const DUNGEON_ENTRANCES_OFF_PICK: &str = "off";
/// Boss Entrances' pick that shuffles nothing.
pub(super) const BOSS_ENTRANCES_OFF_PICK: &str = "off";
pub(crate) const ADULT_JABU: &str = "adult-jabu-jabu";
pub const MERCHANTS: &str = "merchants";
pub(crate) const EARLY_GRANNY: &str = "early-granny";
pub(crate) const BEANS: &str = "beans";
/// The rule word for [`BEANS`] Shuffled ([`value_word`]), which deals the
/// bean seller's check.
pub const BEANS_SHUFFLED: &str = "beans=shuffled";
/// Beans Vanilla's pick, which greys out what needs a shuffled bean.
pub(super) const BEANS_VANILLA_PICK: &str = "vanilla";
/// Enemies Vanilla's pick, which greys out the odds and the kinds.
pub(crate) const ENEMIES_VANILLA_PICK: &str = "vanilla";
pub const PLANT_BEANS: &str = "plant-beans";
/// Business Scrubs' pick that deals no scrub, which greys out its prices.
pub(super) const SCRUBS_OFF_PICK: &str = "off";
pub const TRADE_CHAIN: &str = "trade-chain";
pub const RUNNING_RACE: &str = "running-race";
pub const MASTER_SWORD: &str = "master-sword-shuffle";
