//! Archipelago: the data the `znx` world loads, exported from our logic so
//! the Python side only evaluates it. Everything in it is named by us,
//! never by the game's text or ids.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use oot_api::{DefeatGanon, Step};
use ounce_romfs::Romfs;

use crate::prices::{Part, Seller};
use crate::settings::Archipelago::{self, AlwaysOn, Later, Never, Offered, OnUntil};
use crate::settings::{
    At, Bridge, Choice, DungeonKeys, Enemies, FortressKeys, GanonsBossKey, Id, Kind, OpenForest,
    Pick, Place, Setting, SettingDef, Settings, ShopSlots, Skip, StartingAge, Words, def, place,
    schema,
};

pub mod bench;
pub mod client;
mod compat;
pub mod death;
pub mod export;
mod game;
mod golden;
mod ids;
pub mod names;
mod notice;
mod open;
mod presets;
mod priced;
#[cfg(test)]
mod released;
pub mod room;
mod room_state;
mod rule;
mod seed;
pub mod there;
pub mod timing;
mod trouble;
mod when;

pub use compat::write as write_compat;
pub use open::{ApSeed, Placed, Resolved, check_room};

/// The game's name in Archipelago.
pub const GAME: &str = "Ocarina of Time (znx)";

/// The AP contract's version: what a game in progress needs to carry on
/// across an update (`compat`). A seed or room carries it, and this app
/// continues any whose version matches. Bump it whenever the contract
/// changes, then `zootr ap compat --write`.
pub const AP_COMPAT: u32 = 12;

/// The Int an AP seed adds, counting the received items the client has
/// given Link. It's kept in the save, so the count and the items Link holds
/// always roll back together.
pub const RECEIVED: &str = "Rando_ApReceived";

/// Link's deaths in the save (GameData, unnamed). It counts the moment his
/// hearts run out, and a fairy's save doesn't count.
pub const DEATHS: u32 = 0xd30c_8e29;

/// The step Ganon's defeat reaches once his last fight is over.
pub const GOAL_DONE: Step = DefeatGanon::Complete;

/// The save's step for Ganon's defeat, the AP goal at [`GOAL_DONE`].
pub fn goal() -> String {
    crate::steps::saved(crate::steps::quest(GOAL_DONE))
}

/// The settings the AP world exposes, by id. An option changes the
/// export's rules, or the checks and pool it holds through `when` rows.
pub const OPTIONS: &[Setting] = &[
    Setting::OpenForest,
    Setting::KakarikoGate,
    Setting::KakarikoGateLetter,
    Setting::MetZelda,
    Setting::DoorOfTime,
    Setting::JabuOpen,
    Setting::OpenWaterfall,
    Setting::AdultDekuTree,
    Setting::LakeRefilled,
    Setting::ZorasDomainThawed,
    Setting::EarlyFireArrows,
    Setting::DungeonShortcuts,
    Setting::ShuffleDungeonEntrances,
    Setting::ShuffleOverworldEntrances,
    Setting::ShuffleBossEntrances,
    Setting::MixedEntrancePools,
    Setting::DecoupledEntrances,
    Setting::ShuffleSpawns,
    Setting::GerudoFortress,
    Setting::NpcGifts,
    Setting::Songs,
    Setting::Frogs,
    Setting::HundredTokenReward,
    Setting::BossRushChests,
    Setting::TradeChain,
    Setting::Merchants,
    Setting::EarlyGranny,
    Setting::Beans,
    Setting::PlantBeans,
    Seller::Merchant.id(Part::Mode),
    Seller::Merchant.id(Part::Fixed),
    Seller::Merchant.id(Part::Low),
    Seller::Merchant.id(Part::High),
    Seller::Merchant.id(Part::WeightFree),
    Seller::Merchant.id(Part::WeightKokiri),
    Seller::Merchant.id(Part::WeightAdult),
    Seller::Merchant.id(Part::WeightGiant),
    Seller::Merchant.id(Part::Affordable),
    Seller::Fairy.id(Part::Mode),
    Seller::Fairy.id(Part::Fixed),
    Seller::Fairy.id(Part::Low),
    Seller::Fairy.id(Part::High),
    Seller::Fairy.id(Part::WeightFree),
    Seller::Fairy.id(Part::WeightKokiri),
    Seller::Fairy.id(Part::WeightAdult),
    Seller::Fairy.id(Part::WeightGiant),
    Seller::Fairy.id(Part::Affordable),
    Setting::MasterSwordShuffle,
    Setting::Shopsanity,
    Setting::ShopSlots,
    Setting::GateShopShields,
    Seller::Shop.id(Part::Mode),
    Seller::Shop.id(Part::Fixed),
    Seller::Shop.id(Part::Low),
    Seller::Shop.id(Part::High),
    Seller::Shop.id(Part::WeightFree),
    Seller::Shop.id(Part::WeightKokiri),
    Seller::Shop.id(Part::WeightAdult),
    Seller::Shop.id(Part::WeightGiant),
    Seller::Shop.id(Part::Affordable),
    Setting::Freestanding,
    Setting::Cows,
    Setting::Signs,
    Setting::Fishsanity,
    Setting::GoldSkulltulas,
    Setting::BossHearts,
    Setting::DungeonRewards,
    Setting::LinksPocket,
    Setting::MapsCompasses,
    Setting::Keys,
    Setting::LockOverworldDoors,
    Setting::BossKeys,
    Setting::FortressKeys,
    Setting::SilverRupees,
    Setting::Bombchus,
    Setting::Skip(Skip::All),
    Setting::ChestSize,
    Setting::ChestLooks,
    Setting::QuietNavi,
    Setting::BunnyHoodSpeed,
    Setting::OneTapSongs,
    Setting::KeepProgress,
    Setting::KeyColors,
    Setting::MenuCycling,
    Setting::RandomizerTab,
    Setting::FastFishing,
    Setting::FishingAnySize,
    Setting::DampeFirstDig,
    Setting::AnjuCuccoCount,
    Setting::BowlingAllPrizes,
    Setting::MemoryGameOneRound,
    Setting::BigPoeCount,
    Setting::ChestGameSureWin,
    Setting::TalonOneCucco,
    Setting::SkipEponaRace,
    Setting::BiggoronNoClock,
    Setting::OwlAlwaysFlies,
    Setting::Scrubs,
    Setting::RunningRace,
    Setting::Pots,
    Setting::Crates,
    Setting::Rocks,
    Setting::Grass,
    Setting::Bushes,
    Setting::Trees,
    Setting::Hives,
    Setting::ButterflyFairies,
    Setting::Fairies,
    Setting::LooseItems,
    Setting::ShuffleMasks,
    Setting::IceTraps,
    Setting::IceTrapNames,
    Setting::ProgressiveItems,
    Setting::ShuffleNutBag,
    Setting::ShuffleStickBag,
    Setting::Beggar,
    Setting::FishermansHat,
    Setting::ShuffleKokiriWallet,
    Setting::FullWallets,
    Setting::ShuffleLift,
    Setting::ShuffleSwim,
    Setting::ShuffleJump,
    Setting::ShuffleMagicMeter,
    Setting::Logic,
    Setting::StartingAge,
    Setting::RainbowBridge,
    Setting::GanonsBossKey,
    Setting::GanonsTrials,
    Setting::ShuffleBossSouls,
    Setting::ShuffleGanonsSoul,
    Setting::KingZoraMoved,
    Setting::MaskQuestDone,
    Setting::AdultJabuJabu,
    Setting::DaySkulltulas,
    Setting::BreakablesRespawn,
    Setting::BlueFireArrows,
    Seller::Scrub.id(Part::Mode),
    Seller::Scrub.id(Part::Fixed),
    Seller::Scrub.id(Part::Low),
    Seller::Scrub.id(Part::High),
    Seller::Scrub.id(Part::WeightFree),
    Seller::Scrub.id(Part::WeightKokiri),
    Seller::Scrub.id(Part::WeightAdult),
    Seller::Scrub.id(Part::WeightGiant),
    Seller::Scrub.id(Part::Affordable),
    Setting::Enemies,
    Setting::Menus,
    Setting::NoTutorials,
    Setting::NoPickupTexts,
    Setting::Hints,
    Setting::DampesDiary,
    Setting::TenTokenHint,
    Setting::TwentyTokenHint,
    Setting::ThirtyTokenHint,
    Setting::FortyTokenHint,
    Setting::FiftyTokenHint,
    Setting::HundredTokenHint,
    Setting::AltarHint,
    Setting::ZeldaLightArrowsHint,
    Setting::GanondorfHint,
    Setting::OcarinaOfTimeHint,
    Setting::MidoHint,
    Setting::BiggoronHint,
    Setting::MaskShopHint,
    Setting::StoneBirdHint,
    Setting::TrickNoLens,
    Setting::TrickNoGoronTunic,
    Setting::TrickNoZoraTunic,
    Setting::TrickDeku3fNoRange,
    Setting::TrickReverseMirageDesert,
    Setting::TrickLakeBeanHover,
];

/// Settings the world offers together as one AP option, a list.
pub struct Set {
    pub id: &'static str,
    pub label: &'static str,
    pub of: Of,
    pub description: &'static str,
}

/// What a set lists.
pub enum Of {
    /// The children of one parent setting, which turns them all on.
    Parent(Setting),
    /// Every setting in one section.
    Section(Place),
}

pub const SETS: &[Set] = &[
    Set {
        id: "skipped-cutscenes",
        label: "Skipped Cutscenes",
        of: Of::Parent(Setting::Skip(Skip::All)),
        description: "Each cutscene skipped, with Skip Cutscenes off. On, it skips them all",
    },
    Set {
        id: "both-ages",
        label: "Both Ages",
        of: Of::Section(place::BOTH_AGES),
        description: "Each item either Link can use: child Link the adult's, adult Link the child's",
    },
];

impl Set {
    /// Whether this set lists `def`.
    fn holds(&self, def: &SettingDef) -> bool {
        match self.of {
            Of::Parent(parent) => def.parent == Some(parent),
            Of::Section(place) => (def.group, def.section) == (place.group, place.section),
        }
    }

    /// The parent setting that turns every member on, if any.
    pub fn parent(&self) -> Option<Setting> {
        match self.of {
            Of::Parent(parent) => Some(parent),
            Of::Section(_) => None,
        }
    }

    /// The settings this set lists.
    pub fn members(&self) -> Vec<SettingDef> {
        schema().into_iter().filter(|d| self.holds(d)).collect()
    }
}

/// The entrance settings that only pick what the world rolls: the pools
/// it rolls the doors in (the door table holds every door's ways either
/// way), and whether it rolls the starts (the spawn table holds them all).
const WORLD_ROLLS: [Setting; 4] = [
    Setting::ShuffleOverworldEntrances,
    Setting::MixedEntrancePools,
    Setting::DecoupledEntrances,
    Setting::ShuffleSpawns,
];

/// Whether only the world reads setting `id`: a price block's, which each
/// player's world rolls its prices from, or one of [`WORLD_ROLLS`]. It
/// changes no row (a priced check's wallet is a word naming its price's
/// tier), so the export builds no seed for it.
pub(super) fn world_reads(id: Setting) -> bool {
    WORLD_ROLLS.contains(&id) || priced::settings().any(|s| s == id)
}

/// Every setting the world sets: each option, then each set's children.
pub fn exposed() -> Vec<Setting> {
    (OPTIONS.iter().copied())
        .chain(
            SETS.iter()
                .flat_map(|s| s.members().into_iter().map(|d| d.id)),
        )
        .collect()
}

/// Every setting the world doesn't offer, and why: each one coming in a
/// stage of the "Missing from AP" queue, or never. With [`OPTIONS`], it
/// names every setting the app has, so one the app gains waits on a call
/// here (a test holds it), and the app marks these as not in AP.
pub const LEFT_OUT: &[(Setting, Archipelago)] = &[
    (
        Setting::OpenForestAdult,
        Never("Archipelago's Open Forest opens the forest for both ages"),
    ),
    (
        Setting::Chests,
        Never(
            "Archipelago always shuffles chests: they hold the junk each item settings add takes the place of",
        ),
    ),
    (Setting::EnemyOdds, Later(ENEMY_SHUFFLE)),
    (Setting::WinCondition, Later(TRIFORCE_HUNT)),
    (Setting::TriforcePieces, Later(TRIFORCE_HUNT)),
    (Setting::TriforcePiecesNeeded, Later(TRIFORCE_HUNT)),
    (Setting::BridgeGoal, Later(CUSTOM_GOALS)),
    (Setting::GanonsBossKeyGoal, Later(CUSTOM_GOALS)),
    (Setting::OneHitKo, Later(DIFFICULTY)),
    (Setting::DamageMultiplier, Later(DIFFICULTY)),
    (Setting::EnemyHealth, Later(DIFFICULTY)),
    (Setting::EnemySpeed, Later(DIFFICULTY)),
    (
        Setting::ReturnToStart,
        Never("Every randomizer has it, as a way out wherever Link gets stuck"),
    ),
    (
        Setting::BombchuDrops,
        Never("Every randomizer has it, so Link can find more Bombchus once he runs out"),
    ),
    (Setting::DropSizes, Later(RESOURCE_DROPS)),
    (Setting::DropBombs, Later(RESOURCE_DROPS)),
    (Setting::DropBombchus, Later(RESOURCE_DROPS)),
    (Setting::DropArrows, Later(RESOURCE_DROPS)),
    (Setting::DropNuts, Later(RESOURCE_DROPS)),
    (Setting::DropSticks, Later(RESOURCE_DROPS)),
    (Setting::BreakableDrops, Later(RESOURCE_DROPS)),
    (Setting::BreakableDropHearts, Later(RESOURCE_DROPS)),
    (Setting::BreakableDropMagic, Later(RESOURCE_DROPS)),
    (Setting::BreakableDropAmmo, Later(RESOURCE_DROPS)),
    (Setting::BreakableDropRupees, Later(RESOURCE_DROPS)),
    (Setting::EnemyDrops, Later(RESOURCE_DROPS)),
    (Setting::EnemyDropHearts, Later(RESOURCE_DROPS)),
    (Setting::EnemyDropMagic, Later(RESOURCE_DROPS)),
    (Setting::EnemyDropAmmo, Later(RESOURCE_DROPS)),
    (Setting::EnemyDropRupees, Later(RESOURCE_DROPS)),
    (Setting::PackSizes, Later(RESOURCE_POOL)),
    (crate::settings::PACKS[0], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[1], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[2], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[3], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[4], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[5], Later(RESOURCE_POOL)),
    (Setting::UnusableAmmo, Later(RESOURCE_POOL)),
    (Setting::StandInRupee, Later(RESOURCE_POOL)),
    (Setting::RupeesForAmmo, Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[0], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[1], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[2], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[3], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[4], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[5], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[6], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[7], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[8], Later(RESOURCE_POOL)),
    (Setting::HintDistribution, Later(STONE_PICK)),
    (Setting::HintClarity, Later(STONE_PICK)),
    (Setting::BarrenHints, Later(BARREN_HINTS)),
    (Setting::RutoInJabu, Later(TURNS_ON)),
    (Setting::EntranceHints, Later(ENTRANCE_HINTS)),
    (Setting::ShuffleWarpSongs, Later(WARPS)),
    (Setting::ShuffleOwlDrops, Later(WARPS)),
    (Setting::ShuffleInteriorEntrances, Later(INTERIORS)),
    (Setting::ShuffleGrottoEntrances, Later(GROTTOS)),
    (
        Setting::StartInventory,
        Never("Archipelago sets what Link starts with from its own start inventory"),
    ),
    (
        Setting::HookshotSelect,
        Never("Hookshot Select is for playtesting logic, not for play"),
    ),
];

/// The queue's stages, as the app names them. Shuffled enemies: the world's rules would read each seed's draw.
const ENEMY_SHUFFLE: &str = "enemy shuffle";
/// A gate's Custom goal: AP's fill needs its rule in the world, and free
/// text isn't a choice.
const CUSTOM_GOALS: &str = "custom goals";
/// Triforce Hunt: the world's goal would be the pieces, and its pool
/// would hold them.
const TRIFORCE_HUNT: &str = "Triforce Hunt";
/// Warp songs and owl drops: the world would carry each rolled landing, as
/// it does the starts.
const WARPS: &str = "warp songs and owls";
/// Interior entrances: the Python world doesn't roll a room's doors yet.
const INTERIORS: &str = "interior entrances";
/// Grotto entrances: nor a grotto's hole.
const GROTTOS: &str = "grotto entrances";
/// Resource Drops: no rule reads them, so they wait only to be played.
const RESOURCE_DROPS: &str = "resource drops";
/// The Resource Pool: the world's item names carry their counts, and its
/// pool the game's own amounts.
const RESOURCE_POOL: &str = "the resource pool";
/// Difficulty: no rule reads it, so it waits only to be played.
const DIFFICULTY: &str = "difficulty";

/// Ruto in Jabu-Jabu turns two options on, which the Python world does for a
/// choice's pick alone.
const TURNS_ON: &str = "options that turn others on";

/// Which checks the stones name, and how closely: the Python world picks
/// them from the multiworld.
const STONE_PICK: &str = "the stone hint settings";
/// Barren hints: the Python world would add the areas to `seed["hints"]`.
const BARREN_HINTS: &str = "barren hints";
/// Entrance hints: the Python world rolls the doors, so it would pick them.
const ENTRANCE_HINTS: &str = "entrance hints";

/// Whether the world offers `def`, alone or in a set. A toggle left out
/// but on in every Archipelago seed (its default, or pinned like Chests)
/// says so.
pub fn archipelago(def: &SettingDef) -> Option<Archipelago> {
    let in_set = SETS.iter().any(|s| s.holds(def));
    if in_set || OPTIONS.contains(&def.id) {
        return Some(Offered);
    }
    let family = crate::enemies::shuffle::family(def.id).map(|_| Later(ENEMY_SHUFFLE));
    let left = family.or_else(|| Some(LEFT_OUT.iter().find(|(id, _)| *id == def.id)?.1))?;
    Some(match (left, on_in_ap(def)) {
        (Later(why), true) => OnUntil(why),
        (Never(why), true) => AlwaysOn(why),
        (left, _) => left,
    })
}

/// `def`'s default in the world: the schema's, which is vanilla, but a
/// comfort toggle on, as both favorites have it.
fn default_of(def: &SettingDef) -> serde_json::Value {
    if crate::settings::favorites::COMFORTS.contains(&def.id) {
        return true.into();
    }
    def.kind.default_value()
}

/// Whether every Archipelago seed holds toggle `def` on: the world's base
/// pins it on, leaves it at a default of on, or is a randomizer, which
/// always has it.
fn on_in_ap(def: &SettingDef) -> bool {
    match seed::pinned().get(def.id) {
        _ if def.always => true,
        Some(value) => value == &serde_json::Value::Bool(true),
        None => matches!(def.kind, Kind::Toggle { default: true }),
    }
}

/// Whether the world offers `option` of choice `id`, as the app marks it:
/// a held one waits for its stage.
pub fn archipelago_option(id: Setting, option: &str) -> Archipelago {
    let held = HELD.iter().find(|h| h.0.is(id, option));
    held.map_or(Offered, |h| Later(h.2))
}

/// Every setting ([`schema`]), it and its options marked by whether the
/// world offers them: what the app shows.
pub fn marked() -> Vec<SettingDef> {
    let mut all = schema();
    for d in &mut all {
        d.archipelago = archipelago(d).unwrap_or(Offered);
        if let Kind::Choice { options, .. } = &mut d.kind {
            for o in options {
                o.archipelago = archipelago_option(d.id, &o.id);
            }
        }
    }
    all
}

/// Exposed options that change the checks or the pool together, beyond
/// what each changes alone, so the export builds each group's
/// combinations whole: NPC Gifts with Met Zelda (Zelda's Letter ✅ stays
/// put, no Weird Egg), with Gerudo Fortress (Freed has no check
/// for the membership card, and leaves Fortress Keys nothing to deal), with Cows and
/// Merchants (the gifts' bottles and Granny's fill the pouch's five, so
/// the cows' milk deals as rupees) and with King Zora Moved (either
/// makes Ruto's Letter ✅ a check). And Progressive Items with the
/// settings that start a line a level lower (a starter bag shuffled, the
/// Magic Meter pooled): which levels a line's name stands for depends on
/// all four. And Dungeon Entrances with Boss Entrances: either lets both
/// ages beat a boss. And Shuffle Masks with Mask Quest Done, whose masks
/// then leave the pool. And Dungeon Keys with Ganon's Boss Key: either
/// frees the castle's boss key chest. And Dungeon Rewards with Link's
/// Pocket, whose reward picks are a check only once the rewards move.
pub const JOINT: &[&[Setting]] = &[
    &[
        Setting::ShuffleDungeonEntrances,
        Setting::ShuffleBossEntrances,
    ],
    &[
        Setting::NpcGifts,
        Setting::MetZelda,
        Setting::GerudoFortress,
        Setting::FortressKeys,
        Setting::Cows,
        Setting::Merchants,
        Setting::KingZoraMoved,
    ],
    &[
        Setting::ProgressiveItems,
        Setting::ShuffleNutBag,
        Setting::ShuffleStickBag,
        Setting::ShuffleKokiriWallet,
        Setting::ShuffleLift,
        Setting::ShuffleSwim,
        Setting::ShuffleMagicMeter,
    ],
    &[Setting::ShuffleMasks, Setting::MaskQuestDone],
    &[Setting::Keys, Setting::GanonsBossKey],
    &[Setting::DungeonRewards, Setting::LinksPocket],
];

/// Choice options the world leaves out, each as its pick, a
/// sentence of the setting's description that offers it, and the stage it
/// waits for. Dungeon keys leave out Mixed only: one setting value can't
/// carry a roll per dungeon.
const HELD: &[(Pick, &str, &str)] = &[
    // The world's rules can't read a seed's draw yet.
    (
        Enemies::Shuffled.pick(),
        " Shuffled gives each enemy's spot a kind drawn from the seed, of its habitat: one on the ground or in the air, on a wall, or in water. Bosses, Gold Skulltulas, scrubs and other enemies that hold a check stay put. Where beating enemies opens something, logic asks for what beats the ones drawn there",
        ENEMY_SHUFFLE,
    ),
    (
        Bridge::Custom.pick(),
        ". With Custom, the bridge waits on a goal of your own",
        CUSTOM_GOALS,
    ),
    (
        GanonsBossKey::Custom.pick(),
        ". With Custom, the key waits on a goal of your own",
        CUSTOM_GOALS,
    ),
];

/// Picks the app hides that the world offers: no enemies for the bench's
/// rooms, as Quiet Enemies was.
const SHOWN: &[Pick] = &[Enemies::None.pick()];

/// Choice options the world offers but rolls itself, each as its pick
/// and the options it rolls among. The Python world picks one with
/// AP's random before anything reads the settings, and the seed file
/// carries the pick, so AP's fill and `ap open` deal the same. The export
/// builds no seed for a rolled option: no rule or row ever reads it.
pub const ROLLED: &[(Pick, &[&str])] = &[
    (
        FortressKeys::Mixed.pick(),
        &[FortressKeys::Rings.word(), FortressKeys::Singles.word()],
    ),
    // An adult roll opens the door and the forest, a child roll nothing,
    // as `settings::roll_age` does.
    (
        StartingAge::Random.pick(),
        &[StartingAge::Child.word(), StartingAge::Adult.word()],
    ),
    // A goal's Random rolls among the set goals, as `GoalPreset::text` does.
    (Bridge::Random.pick(), GOALS),
    (GanonsBossKey::Random.pick(), GOALS),
];

/// What a pick forces in the world beyond what it forces in ours, as
/// `(pick, toggles)`. A token goal turns Gold Skulltulas on: an
/// unshuffled check is no AP location, so its vanilla token never counts
/// there. Our seeds count them, and the app's pick forces nothing. An
/// adult start opens the forest, which the world's one Open Forest does
/// for both ages ([`FOLLOWS`]): ours leaves adult Mido to his own preset.
const AP_FORCES: &[(Pick, &[Setting])] = &[
    (StartingAge::Adult.pick(), &[Setting::OpenForestAdult]),
    (Bridge::SkulltulaHunt.pick(), &[Setting::GoldSkulltulas]),
    (
        GanonsBossKey::SkulltulaHunt.pick(),
        &[Setting::GoldSkulltulas],
    ),
];

/// What option `option` of choice `id` forces in the world: ours, then
/// [`AP_FORCES`].
pub(crate) fn ap_forces(id: Setting, option: &str, ours: &[At]) -> Vec<At> {
    let more = AP_FORCES.iter().filter(|f| f.0.is(id, option));
    (ours.iter().copied())
        .chain(more.flat_map(|f| f.1.iter().copied().map(At::On)))
        .collect()
}

/// `settings` with what [`AP_FORCES`] turns on for their picks, as the
/// world's `forced()` writes them in.
pub(crate) fn ap_forced(settings: &Settings) -> Settings {
    let mut out = settings.clone();
    for (pick, toggles) in AP_FORCES {
        if pick.picked(settings) {
            out.extend(toggles.iter().map(|&t| (t, true.into())));
        }
    }
    out
}

/// The set goals a gate's Random rolls among: both gates spell them alike.
const GOALS: &[&str] = &[
    Bridge::SixMedallions.word(),
    Bridge::StonesAndMedallions.word(),
    Bridge::EveryBoss.word(),
    Bridge::SkulltulaHunt.word(),
];

/// Choice options the world rolls part by part, each part a word of its
/// own ([`Id::Part`]) that the seed file carries: `(pick,
/// parts, among)`. Under `pick` the world rolls each of the `parts` among
/// `among`; under any other it writes the first, which the export's base
/// holds too, so a rule over a part reads the same either way.
pub const SPLIT: &[(Pick, usize, &[&str])] = &[
    // Each dungeon's small keys come as one ring or one at a time.
    (
        DungeonKeys::Mixed.pick(),
        crate::keys::DUNGEONS.len(),
        &[DungeonKeys::Singles.word(), DungeonKeys::Rings.word()],
    ),
    // Each shop sells 1 to 8 checks.
    (
        ShopSlots::Random.pick(),
        crate::shops::SHOPS.len(),
        &[
            ShopSlots::Four.word(),
            ShopSlots::One.word(),
            ShopSlots::Two.word(),
            ShopSlots::Three.word(),
            ShopSlots::Five.word(),
            ShopSlots::Six.word(),
            ShopSlots::Seven.word(),
            ShopSlots::Eight.word(),
        ],
    ),
];

/// The option of choice `id` that rolls its part `n` ([`SPLIT`]).
pub(crate) fn split_at(id: Setting, n: usize) -> Option<&'static str> {
    let (Pick(_, option), parts, _) = SPLIT.iter().find(|s| s.0.0 == id)?;
    (1..=*parts).contains(&n).then_some(*option)
}

/// Choice options whose name AP keeps for itself, with the name each
/// takes: `random` in a YAML is AP's own pick among the others, which
/// never forces what ours does (the door and the forest, either age).
const RESERVED: &[(&str, &str)] = &[("random", "roll")];

/// Choice option `option`'s name in AP: a YAML's spelling, a Python name.
pub fn option_name(option: &str) -> String {
    let named = RESERVED
        .iter()
        .find(|r| r.0 == option)
        .map_or(option, |r| r.1);
    named.replace('-', "_")
}

/// The options `option` of choice `id` rolls among, if the world rolls it.
pub fn rolls(id: Setting, option: &str) -> Option<&'static [&'static str]> {
    let rolled = ROLLED.iter().find(|r| r.0.is(id, option));
    rolled.map(|r| r.1)
}

/// The first setting of `settings` still at an option the world rolls,
/// as `id=option`: a seed file carries the roll, never the option.
pub fn unrolled(settings: &Settings) -> Option<String> {
    let rolled = ROLLED.iter().map(|r| r.0).find(|p| p.picked(settings));
    // A split's option stays, its parts carry the roll: every one of them.
    let split = SPLIT.iter().find(|(pick, parts, _)| {
        pick.picked(settings) && (1..=*parts).any(|n| !settings.has(Id::Part(pick.0, n)))
    });
    let pick = rolled.or(split.map(|s| s.0))?;
    Some(At::Pick(pick).to_string())
}

/// Whether the world offers `option` of choice `id`.
fn offers(id: Setting, option: &str) -> bool {
    !HELD.iter().any(|h| h.0.is(id, option))
}

/// The picks of choice `id` the world offers: its options and the hidden
/// ones [`SHOWN`] names, less the [`HELD`].
fn offered(id: Setting, kind: &Kind) -> impl Iterator<Item = &Choice> {
    let (options, hidden) = match kind {
        Kind::Choice {
            options, hidden, ..
        } => (&options[..], &hidden[..]),
        _ => (&[][..], &[][..]),
    };
    let shown = hidden
        .iter()
        .filter(move |o| SHOWN.iter().any(|p| p.is(id, &o.id)));
    (options.iter().chain(shown)).filter(move |o| offers(id, &o.id))
}

/// Presets the world leaves out that follow a choice it offers, as
/// `(preset, pick)`: on when the choice is at the pick, in a
/// seed's settings and in the export's rules, which name the option's word
/// for theirs.
pub const FOLLOWS: &[(Setting, Pick)] = &[(Setting::OpenForestAdult, OpenForest::Open.pick())];

/// Setting word `word` as the world reads it: a [`FOLLOWS`] preset on as
/// its choice's option. Its off has no one word there: any other option.
pub(crate) fn followed(word: &str) -> String {
    let on = |preset: Setting| Words::of([preset]).contains(word);
    match FOLLOWS.iter().find(|f| on(f.0)) {
        Some((_, pick)) => At::Pick(*pick).to_string(),
        None => word.to_owned(),
    }
}

/// `settings` with each [`FOLLOWS`] preset on or off as its choice says.
pub(crate) fn follow(settings: &mut Settings) {
    for (preset, Pick(id, option)) in FOLLOWS {
        if let Some(on) = settings.get(*id).map(|v| v == option) {
            settings.set(*preset, on);
        }
    }
}

/// Setting `id`'s description, less what offers options the world leaves
/// out, with what each preset that follows it does.
fn described(id: Setting, description: &str) -> String {
    let held = HELD.iter().filter(|h| h.0.0 == id);
    let mut out = held.fold(description.to_owned(), |d, h| d.replace(h.1, ""));
    for (preset, _) in FOLLOWS.iter().filter(|f| f.1.0 == id) {
        out += &format!(". {}", def(*preset).description);
    }
    out
}

/// Where the world's data lives in the repo. Cargo's run-time
/// `CARGO_MANIFEST_DIR` comes first: CI's test binary can be another job's
/// build, whose baked-in checkout is gone.
pub fn data_dir() -> PathBuf {
    let crate_dir = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let crate_dir = crate_dir.unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    crate_dir.join("../../ap/znx/data")
}

/// Export into `dir`, keeping the ids its `ids.json` already gave out.
pub fn write(romfs: &Romfs, dir: &Path) -> Result<()> {
    let files = export::export(romfs, &kept_ids(dir)?)?;
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    for (name, text) in files {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}

/// The ids `dir` already gave out, or for a folder without them the ones
/// the world ships, so a new folder never hands an old id to a new check.
fn kept_ids(dir: &Path) -> Result<String> {
    let path = dir.join("ids.json");
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ids::IDS.to_owned()),
        read => read.with_context(|| format!("reading {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::{HELD, ROLLED, data_dir, described, kept_ids, offers, rolls, unrolled};
    use crate::settings::{
        At, DungeonKeys, FortressKeys, OpenForest, Pick, Setting, Settings, StartingAge, Words,
    };

    #[test]
    fn a_folder_without_ids_carries_on_from_the_world_s() {
        let dir = data_dir();
        let held = std::fs::read_to_string(dir.join("ids.json")).unwrap();
        assert_eq!(kept_ids(&dir).unwrap(), held);
        let fresh = dir.join("fake-no-such-folder");
        assert_eq!(kept_ids(&fresh).unwrap(), super::ids::IDS);
    }

    /// The adult's forest preset reads as Archipelago's Open Forest: its
    /// words in a rule, its word left open in the export, and what it does
    /// in the option's text.
    #[test]
    fn the_adult_forest_follows_open_forest() {
        let words = Words::of([Setting::OpenForestAdult]);
        for word in words.iter() {
            assert_eq!(super::followed(word), OpenForest::Open.at().word());
        }
        assert_eq!(
            super::followed("open-forest-adultfake"),
            "open-forest-adultfake"
        );
        assert_eq!(super::followed("kakariko-gate"), "kakariko-gate");
        let open = super::seed::open();
        assert!(words.is_subset(&open));
        let defs = crate::settings::schema();
        let forest = defs.iter().find(|d| d.id == Setting::OpenForest).unwrap();
        let adult = super::def(Setting::OpenForestAdult);
        let text = described(Setting::OpenForest, forest.description);
        assert!(text.ends_with(adult.description), "{text}");
    }

    /// Each held sentence is still in its setting's text, so the world's
    /// copy never offers an option it leaves out.
    #[test]
    fn a_held_option_leaves_the_worlds_description() {
        let defs = crate::settings::schema();
        for (Pick(id, option), sentence, _) in HELD {
            let def = defs.iter().find(|d| d.id == *id).unwrap();
            assert!(def.description.contains(sentence), "{id}");
            assert!(
                !described(*id, def.description).contains(sentence),
                "{id}={option}"
            );
        }
    }

    /// A rolled option is one of its setting's, offered, and rolls among
    /// offered options that aren't rolled themselves.
    #[test]
    fn a_rolled_option_rolls_among_options_the_world_deals() {
        let defs = crate::settings::schema();
        for (Pick(id, option), among) in ROLLED {
            let def = defs.iter().find(|d| d.id == *id).unwrap();
            let crate::settings::Kind::Choice { options, .. } = &def.kind else {
                panic!("{id} isn't a choice");
            };
            for o in std::iter::once(option).chain(*among) {
                assert!(options.iter().any(|x| x.id == *o), "{id} has no {o}");
                assert!(offers(*id, o), "{id}={o} is held");
            }
            assert!(among.iter().all(|o| rolls(*id, o).is_none()), "{id}");
        }
    }

    #[test]
    fn a_choice_option_takes_ap_s_spelling_and_never_its_random() {
        assert_eq!(super::option_name("by-wallet"), "by_wallet");
        assert_eq!(super::option_name("random"), "roll");
    }

    #[test]
    fn a_seed_file_still_at_a_rolled_option_is_named() {
        let at = |at: At| {
            let mut settings = Settings::new();
            settings.choose(at);
            unrolled(&settings)
        };
        let named = |at: At| Some(at.to_string());
        for rolled in [FortressKeys::Mixed.at(), StartingAge::Random.at()] {
            assert_eq!(at(rolled), named(rolled));
        }
        for dealt in [FortressKeys::Rings.at(), StartingAge::Adult.at()] {
            assert_eq!(at(dealt), None);
        }
        // A split option stays, so a file names it only missing a part.
        let mut keys = Settings::new().with(Setting::Keys, DungeonKeys::Mixed);
        assert_eq!(unrolled(&keys), named(DungeonKeys::Mixed.at()));
        for d in crate::keys::DUNGEONS {
            keys.set(crate::keys::part(d), DungeonKeys::Rings);
        }
        assert_eq!(unrolled(&keys), None);
    }

    /// Every setting is offered or left out, never both, never neither.
    #[test]
    fn every_setting_is_offered_or_left_out_with_a_reason() {
        let defs = crate::settings::schema();
        let unsorted: Vec<_> = (defs.iter())
            .filter(|d| super::archipelago(d).is_none())
            .map(|d| &d.id)
            .collect();
        assert!(
            unsorted.is_empty(),
            "the AP world neither offers nor leaves out (ap::LEFT_OUT): {unsorted:?}"
        );
        for (id, why) in super::LEFT_OUT {
            assert!(!super::OPTIONS.contains(id), "{id} is offered and left out");
            assert!(!why.why().is_empty(), "{id} is left out without a reason");
            assert!(defs.iter().any(|d| d.id == *id), "{id} isn't a setting");
            let twice = super::LEFT_OUT.iter().filter(|(other, _)| other == id);
            assert_eq!(twice.count(), 1, "{id} is left out twice");
        }
    }

    #[test]
    fn a_toggle_left_out_but_on_in_every_seed_is_forced() {
        let defs = super::marked();
        use super::{AlwaysOn, Later, Never};
        let ap = |id: Setting| defs.iter().find(|d| d.id == id).unwrap().archipelago;
        assert!(matches!(ap(Setting::Chests), AlwaysOn(_)));
        assert!(matches!(ap(Setting::StartInventory), Never(_)));
        assert!(matches!(ap(Setting::EnemyOdds), Later(_)));
    }

    #[test]
    fn the_exported_world_carries_the_contract() {
        let world = std::fs::read_to_string(data_dir().join("world.json")).unwrap();
        let world: serde_json::Value = serde_json::from_str(&world).unwrap();
        assert_eq!(world["compat"], super::AP_COMPAT);
    }

    #[test]
    fn the_world_version_is_the_app_version() {
        let manifest = data_dir().join("../archipelago.json");
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
        assert_eq!(manifest["world_version"], env!("CARGO_PKG_VERSION"));
    }
}
