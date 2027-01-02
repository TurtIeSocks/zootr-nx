//! What the Archipelago world offers of our settings: each option, what it
//! leaves out and why, and what it rolls itself.

use crate::goals::Goal;
use crate::prices::{Part, Seller};
use crate::settings::Archipelago::{self, AlwaysOn, Later, Never, Offered, OnUntil};
use crate::settings::{
    At, BOTH_AGES_PLACE, Bridge, Choice, ENEMY_SOULS_PLACE, Enemies, FortressKeys, GanonsBossKey,
    Id, KeyMode, KeyRings, Kind, NPC_SOULS_PLACE, OpenForest, Pick, Place, Requires,
    SILVER_PUZZLES, Setting, SettingDef, Settings, ShopSlots, SilverMode, SilverRupees, Sizes,
    StartingAge, Subject, Trials, WinCondition, Words, def, schema,
};
use crate::vocab::Item;

/// The settings the AP world exposes, by id. An option changes the
/// export's rules, or the checks and pool it holds through `when` rows.
pub const OPTIONS: &[Setting] = &[
    Setting::OpenForest,
    Setting::KakarikoGate,
    Setting::KakarikoGateLetter,
    Setting::MetZelda,
    Setting::DoorOfTime,
    Setting::ChildStoryNeeds,
    Setting::AdultStoryNeeds,
    Setting::JabuOpen,
    Setting::RutoInJabu,
    Setting::OpenWaterfall,
    Setting::AdultDekuTree,
    Setting::LakeRefilled,
    Setting::ZorasDomainThawed,
    Setting::EarlyFireArrows,
    Setting::DungeonShortcuts,
    Setting::ShuffleDungeonEntrances,
    Setting::ShuffleOverworldEntrances,
    Setting::ShuffleBossEntrances,
    Setting::ShuffleInteriorEntrances,
    Setting::ShuffleGrottoEntrances,
    Setting::MixedEntrancePools,
    Setting::DecoupledEntrances,
    Setting::ShuffleSpawns,
    Setting::ShuffleWarpSongs,
    Setting::ShuffleOwlDrops,
    Setting::GerudoFortress,
    Setting::NpcGifts,
    Setting::Songs,
    Setting::Frogs,
    Setting::TenTokenReward,
    Setting::TwentyTokenReward,
    Setting::ThirtyTokenReward,
    Setting::FortyTokenReward,
    Setting::FiftyTokenReward,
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
    Setting::KeyRings,
    Setting::SpareSmallKeys,
    Setting::LockOverworldDoors,
    Setting::BossKeys,
    Setting::FortressKeys,
    Setting::SilverRupees,
    Setting::Bombchus,
    Setting::SkipCutscenes,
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
    Setting::FastTheater,
    Setting::FastSongs,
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
    Setting::SmashableWalls,
    Setting::Grass,
    Setting::TallGrass,
    Setting::FieldGrass,
    Setting::DreamBreakables,
    Setting::Bushes,
    Setting::Trees,
    Setting::Hives,
    Setting::ButterflyFairies,
    Setting::EnemyDropsSmall,
    Setting::EnemyDropsTough,
    Setting::EnemyDropsMiniBosses,
    Setting::LooseFairies,
    Setting::FairyFountainFairies,
    Setting::GossipStoneFairies,
    Setting::BeanSproutFairies,
    Setting::SongSpotFairies,
    Setting::LooseItems,
    Setting::MergeAges,
    Setting::ShuffleMasks,
    Setting::PackSizes,
    Setting::PackBombs,
    Setting::PackBombchus,
    Setting::PackArrows,
    Setting::PackSeeds,
    Setting::PackNuts,
    Setting::PackSticks,
    Setting::RupeesForAmmo,
    Setting::FillerFish,
    Setting::FillerSigns,
    Setting::FillerPlants,
    Setting::FillerBoulders,
    Setting::FillerBreakables,
    Setting::FillerThanks,
    Setting::FillerRefills,
    Setting::FillerKeys,
    Setting::FillerStarted,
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
    Setting::RedeadsNeedSunsSong,
    Setting::RainbowBridge,
    Setting::BridgeGoal,
    Setting::GanonsBossKey,
    Setting::GanonsBossKeyGoal,
    Setting::GanonsTrials,
    Setting::TrialsNeedMedallions,
    Setting::ShuffleBossSouls,
    Setting::ShuffleGanonsSoul,
    Setting::KingZoraMoved,
    Setting::MaskQuestDone,
    Setting::AdultJabuJabu,
    Setting::DaySkulltulas,
    Setting::DropSizes,
    Setting::DropBombs,
    Setting::DropBombchus,
    Setting::DropArrows,
    Setting::DropNuts,
    Setting::DropSticks,
    Setting::BreakableDrops,
    Setting::BreakableDropHearts,
    Setting::BreakableDropMagic,
    Setting::BreakableDropAmmo,
    Setting::BreakableDropRupees,
    Setting::EnemyDrops,
    Setting::EnemyDropHearts,
    Setting::EnemyDropMagic,
    Setting::EnemyDropAmmo,
    Setting::EnemyDropRupees,
    Setting::BreakablesRespawn,
    Setting::UnusableAmmo,
    Setting::StandInRupee,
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
    Setting::WinCondition,
    Setting::TriforcePieces,
    Setting::TriforcePiecesNeeded,
    Setting::Enemies,
    Setting::OneHitKo,
    Setting::DamageMultiplier,
    Setting::EnemyHealth,
    Setting::EnemySpeed,
    Setting::Menus,
    Setting::NoTutorials,
    Setting::NoPickupTexts,
    Setting::Hints,
    Setting::HintDistribution,
    Setting::HintClarity,
    Setting::BarrenHints,
    Setting::EntranceHints,
    Setting::DampesDiary,
    Setting::TenTokenHint,
    Setting::TwentyTokenHint,
    Setting::ThirtyTokenHint,
    Setting::FortyTokenHint,
    Setting::FiftyTokenHint,
    Setting::HundredTokenHint,
    Setting::AltarHint,
    Setting::SheikLightArrowsHint,
    Setting::OcarinaOfTimeHint,
    Setting::MidoHint,
    Setting::BiggoronHint,
    Setting::MaskShopHint,
    Setting::StoneBirdHint,
    Setting::BossDoorHints,
    Setting::TrickNoLens,
    Setting::TrickNoGoronTunic,
    Setting::TrickNoZoraTunic,
    Setting::TrickDeku3fNoRange,
    Setting::TrickReverseMirageDesert,
    Setting::TrickLakeBeanHover,
    Setting::TrickDekuWaterRoom,
    Setting::TrickDekuBasementDinsFire,
    Setting::TrickDcTorchesBow,
    Setting::TrickDcBabyDodongoWall,
    Setting::TrickWindmillBoomerang,
    Setting::ExplosivesBreakables,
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
        id: "both-ages",
        label: "Both Ages",
        of: Of::Section(BOTH_AGES_PLACE),
        description: "Each item either Link can use: child Link the adult's, adult Link the child's",
    },
    Set {
        id: "npc-souls",
        label: "NPC Souls",
        of: Of::Section(NPC_SOULS_PLACE),
        description: "Whose souls are in the pool. A person is a grey stone statue until Link holds theirs: no talk, no trade, no gift",
    },
    Set {
        id: "enemy-souls",
        label: "Enemy Souls",
        of: Of::Section(ENEMY_SOULS_PLACE),
        description: "Whose souls are in the pool. Until Link holds its soul, an enemy is a grey stone statue, or not there at all. Whatever waits on beating it waits for the soul",
    },
    // The members of the next three come from the settings table. An item
    // with no set fails `each_trick_item_has_a_set_of_its_places`.
    Set {
        id: "no-lens-of-truth-in",
        label: "No Lens of Truth In",
        of: Of::Parent(Setting::TrickNoLens),
        description: "Each place logic expects Link through without the Lens of Truth, with No Lens of Truth off. On, it's every place",
    },
    Set {
        id: "no-goron-tunic-in",
        label: "No Goron Tunic In",
        of: Of::Parent(Setting::TrickNoGoronTunic),
        description: "Each hot place logic expects Link through on the heat timer, with No Goron Tunic off. On, it's every place",
    },
    Set {
        id: "no-zora-tunic-in",
        label: "No Zora Tunic In",
        of: Of::Parent(Setting::TrickNoZoraTunic),
        description: "Each underwater place logic expects Link through on the drowning timer, with No Zora Tunic off. On, it's every place",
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

    /// The settings this set lists.
    pub fn members(&self) -> Vec<&'static SettingDef> {
        schema().iter().filter(|d| self.holds(d)).collect()
    }

    /// Member `member`'s name in the set's list: its label, less what the
    /// parent's or section's already says ("Parent: Place" reads "Place").
    pub fn label_of(&self, member: &SettingDef) -> &'static str {
        let said = match self.of {
            Of::Parent(parent) => def(parent).label,
            Of::Section(place) => place.section,
        };
        let rest = (member.label.strip_prefix(said)).and_then(|l| l.strip_prefix(": "));
        rest.unwrap_or(member.label)
    }
}

/// What toggle `id` turns on with it: its children.
pub fn turns_on(id: Setting) -> impl Iterator<Item = Setting> {
    let children = schema().iter().filter(move |d| d.parent == Some(id));
    children.map(|d| d.id)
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
    (Setting::GanonsTrialsCount, Later(TRIAL_PICK)),
    (Setting::Dogs, Never(NO_DOGS)),
    (Setting::DogsInDungeons, Never(NO_DOGS)),
    (Setting::DogSouls, Never(NO_DOGS)),
    (
        Setting::ReturnToStart,
        Never("Every randomizer has it, as a way out wherever Link gets stuck"),
    ),
    (
        Setting::BombchuDrops,
        Never("Every randomizer has it, so Link can find more Bombchus once he runs out"),
    ),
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
/// The world's rules can't read which trials a seed chose.
const TRIAL_PICK: &str = "trial count";
/// Why no dog setting is offered.
const NO_DOGS: &str = "Archipelago leaves the dogs as the game has them";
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
/// comfort toggle on, as both favorites have it, and Pack Sizes as the game
/// has them, so a YAML from before it deals what it did.
pub fn default_of(def: &SettingDef) -> serde_json::Value {
    if def.id == Setting::PackSizes {
        return Sizes::Vanilla.into();
    }
    if crate::settings::favorites::COMFORTS.contains(&def.id) {
        return true.into();
    }
    def.kind.default_value()
}

/// Whether every Archipelago seed holds toggle `def` on: the world's base
/// pins it on, leaves it at a default of on, or is a randomizer, which
/// always has it.
fn on_in_ap(def: &SettingDef) -> bool {
    match super::deal::pinned().get(def.id) {
        _ if def.always => true,
        Some(value) => value == &serde_json::Value::Bool(true),
        None => matches!(def.kind, Kind::Toggle { default: true }),
    }
}

/// Whether the world offers `option` of choice `id`, as the app marks it:
/// a held one says why.
pub fn archipelago_option(id: Setting, option: &str) -> Archipelago {
    let held = HELD.iter().find(|h| h.0.is(id, option));
    held.map_or(Offered, |h| h.2)
}

/// Every setting ([`schema`]), it and its options marked by whether the
/// world offers them: what the app shows.
pub fn marked() -> Vec<SettingDef> {
    let mut all = schema().to_vec();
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

/// Choice options the world leaves out, each as its pick, a sentence of
/// the setting's description that offers it, and why.
const HELD: &[(Pick, &str, Archipelago)] = &[
    // The world's rules can't read a seed's draw yet.
    (
        Enemies::Shuffled.pick(),
        " Shuffled gives each enemy's spot a kind drawn from the seed, of its habitat: one on the ground or in the air, on a wall, or in water. Bosses, Gold Skulltulas and scrubs stay put. An enemy that drops a check still changes kind, and its check and its switch stay with its spot. With Enemy Drops: Small on, the ones over water keep their kinds. Where beating enemies opens something or drops a check, logic asks for what beats the ones drawn there",
        Later(ENEMY_SHUFFLE),
    ),
    (
        Trials::Number.pick(),
        " With Set Number, Trials Standing says how many stay up, and the seed chooses which.",
        Later(TRIAL_PICK),
    ),
    (
        Trials::Random.pick(),
        " With Random, the seed rolls that number from 0 to 6, and chooses which",
        Later(TRIAL_PICK),
    ),
    (
        WinCondition::DogHunt.pick(),
        " With Dog Hunt, Link greets all 12 dogs instead, and the ending plays after the last. Richard counts once he's missing, which takes the Kakariko gate open, and the Market's dogs are out at night.",
        Never(NO_DOGS),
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
pub fn ap_forces(id: Setting, option: &str, ours: &[At]) -> Vec<At> {
    let more = AP_FORCES.iter().filter(|f| f.0.is(id, option));
    (ours.iter().copied())
        .chain(more.flat_map(|f| f.1.iter().copied().map(At::On)))
        .collect()
}

/// What naming an item in a custom goal turns on in the world, as
/// [`AP_FORCES`] does for a token goal's pick.
const GOAL_FORCES: &[(Item, Setting)] = &[
    (Item::GoldSkulltulaToken, Setting::GoldSkulltulas),
    (Item::GoldSkulltulaTokens, Setting::GoldSkulltulas),
];

/// What goal word `word` turns on in the world, in a custom goal.
pub fn goal_forces(word: &str) -> impl Iterator<Item = Setting> {
    let item = word.strip_prefix("item:").and_then(Item::from_word);
    let forces = GOAL_FORCES.iter().filter(move |f| Some(f.0) == item);
    forces.map(|f| f.1)
}

/// `settings` with what [`AP_FORCES`] turns on for their picks and
/// [`GOAL_FORCES`] for their custom goals, as the world's `forced()` and
/// `goals.forced()` write them in.
pub fn ap_forced(settings: &Settings) -> Settings {
    let mut out = settings.clone();
    for (pick, toggles) in AP_FORCES {
        if pick.picked(settings) {
            out.extend(toggles.iter().map(|&t| (t, true.into())));
        }
    }
    for (pick, id) in CUSTOM {
        let text = settings.get(*id).filter(|_| pick.picked(settings));
        // One that doesn't parse is the new game's to refuse.
        let goal = text.and_then(|text| Goal::parse(text.as_str()?).ok());
        for (item, toggle) in GOAL_FORCES {
            if (goal.as_ref()).is_some_and(|g| g.names(&format!("item:{item}"))) {
                out.set(*toggle, true);
            }
        }
    }
    out
}

/// Each gate's Custom pick, and the setting that holds its goal.
pub const CUSTOM: &[(Pick, Setting)] = &[
    (Bridge::Custom.pick(), Setting::BridgeGoal),
    (GanonsBossKey::Custom.pick(), Setting::GanonsBossKeyGoal),
];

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
        KeyRings::Random.pick(),
        crate::keys::DUNGEONS.len(),
        &[KeyMode::Singles.word(), KeyMode::Rings.word()],
    ),
    // Each puzzle's silver rupees come one at a time or as one pouch.
    (
        SilverRupees::Mixed.pick(),
        SILVER_PUZZLES,
        &[SilverMode::Shuffled.word(), SilverMode::Pouches.word()],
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
pub fn split_at(id: Setting, n: usize) -> Option<&'static str> {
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

/// What option `option` of choice `id` waits on, any one of them
/// ([`Choice::requires`]), each as a setting and the pick it must be at.
/// Until then the option plays as [`plays_as`]. A toggle it asks for is no
/// wait: the base holds each on (`deal::pinned`).
pub fn waits_on(id: Setting, option: &str) -> Vec<(Setting, String)> {
    let picks = |r: &Requires| {
        let Subject::Setting(on) = r.id else {
            return Vec::new();
        };
        let Kind::Choice { options, .. } = &def(on).kind else {
            return Vec::new();
        };
        (options.iter().map(|o| o.id.as_str()))
            .filter(|o| r.is.is_none_or(|is| is == *o) && r.not != Some(*o))
            .map(|o| (on, o.to_owned()))
            .collect()
    };
    let Kind::Choice { options, .. } = &def(id).kind else {
        return Vec::new();
    };
    let option = options.iter().find(|o| o.id == option);
    let needs = option.iter().flat_map(|o| &o.requires);
    needs.flat_map(picks).collect()
}

/// The option a waiting one of `kind` plays as.
pub fn plays_as(kind: &Kind) -> Option<&str> {
    match kind {
        Kind::Choice { default, off, .. } => Some(off.as_ref().unwrap_or(default)),
        _ => None,
    }
}

/// Whether the world offers `option` of choice `id`.
pub fn offers(id: Setting, option: &str) -> bool {
    !HELD.iter().any(|h| h.0.is(id, option))
}

/// The picks of choice `id` the world offers: its options and the hidden
/// ones [`SHOWN`] names, less the [`HELD`].
pub fn offered(id: Setting, kind: &Kind) -> impl Iterator<Item = &Choice> {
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
pub fn followed(word: &str) -> String {
    let on = |preset: Setting| Words::of([preset]).contains(word);
    match FOLLOWS.iter().find(|f| on(f.0)) {
        Some((_, pick)) => At::Pick(*pick).to_string(),
        None => word.to_owned(),
    }
}

/// `settings` with each [`FOLLOWS`] preset on or off as its choice says.
pub fn follow(settings: &mut Settings) {
    for (preset, Pick(id, option)) in FOLLOWS {
        if let Some(on) = settings.get(*id).map(|v| v == option) {
            settings.set(*preset, on);
        }
    }
}

/// What a setting does in a room beyond what its description says.
const IN_A_ROOM: &[(Setting, &str)] = &[
    (
        Setting::HintDistribution,
        "In a room, each names only this player's items, in any player's world",
    ),
    (
        Setting::BarrenHints,
        "In a room, an area that holds an item another player needs isn't barren either",
    ),
];

/// Setting `id`'s description, less what offers options the world leaves
/// out, with what each preset that follows it does and what a room adds.
pub fn described(id: Setting, description: &str) -> String {
    let held = HELD.iter().filter(|h| h.0.0 == id);
    let mut out = held.fold(description.to_owned(), |d, h| d.replace(h.1, ""));
    for (preset, _) in FOLLOWS.iter().filter(|f| f.1.0 == id) {
        out += &format!(". {}", def(*preset).description);
    }
    for (_, more) in IN_A_ROOM.iter().filter(|m| m.0 == id) {
        out += &format!(". {more}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ap_seed::deal::pinned;
    use crate::settings::{BossKeys, tricks};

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

    /// An option that waits names the picks it waits for, all offered: the
    /// world reads them as words.
    #[test]
    fn an_option_that_waits_names_picks_the_world_offers() {
        let mut waiting = Vec::new();
        for def in crate::settings::schema() {
            for o in offered(def.id, &def.kind).filter(|o| !o.requires.is_empty()) {
                let on = waits_on(def.id, &o.id);
                let held = |r: &Requires| match r.id {
                    Subject::Setting(id) => pinned().get(id) == Some(&true.into()),
                    _ => false,
                };
                if on.is_empty() && o.requires.iter().all(held) {
                    continue;
                }
                assert!(!on.is_empty(), "{}={}", def.id, o.id);
                assert!(on.iter().all(|(id, pick)| offers(*id, pick)));
                waiting.push((def.id, o.id.clone(), on));
            }
        }
        let rings = |rings: KeyRings| (Setting::KeyRings, rings.word().to_owned());
        let on = [KeyRings::On, KeyRings::Random].map(rings);
        let boss_keys = waiting.iter().find(|w| w.0 == Setting::BossKeys);
        let on_rings = (
            Setting::BossKeys,
            BossKeys::Rings.word().to_owned(),
            on.to_vec(),
        );
        assert_eq!(boss_keys, Some(&on_rings));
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
        let mut keys = Settings::new().with(Setting::KeyRings, KeyRings::Random);
        assert_eq!(unrolled(&keys), named(KeyRings::Random.at()));
        for d in crate::keys::DUNGEONS {
            keys.set(crate::keys::part(d), KeyMode::Rings);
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
            "the AP world neither offers nor leaves out (ap_seed::options::LEFT_OUT): {unsorted:?}"
        );
        for (id, why) in super::LEFT_OUT {
            assert!(!super::OPTIONS.contains(id), "{id} is offered and left out");
            assert!(!why.why().is_empty(), "{id} is left out without a reason");
            assert!(defs.iter().any(|d| d.id == *id), "{id} isn't a setting");
            let twice = super::LEFT_OUT.iter().filter(|(other, _)| other == id);
            assert_eq!(twice.count(), 1, "{id} is left out twice");
        }
    }

    /// An item's places are its set, each by its name alone.
    #[test]
    fn each_trick_item_has_a_set_of_its_places() {
        for item in tricks::ITEMS {
            let mut sets = SETS
                .iter()
                .filter(|s| matches!(s.of, Of::Parent(p) if p == item.everywhere));
            let set = sets
                .next()
                .unwrap_or_else(|| panic!("{} has no set", item.word));
            assert!(sets.next().is_none(), "{} has two sets", item.word);
            let members = set.members().into_iter();
            let parent = def(item.everywhere).label;
            let full = |d| format!("{parent}: {}", set.label_of(d));
            let listed: Vec<_> = members.map(|d| (d.id, full(d))).collect();
            let places = (item.places()).map(|at| (at.setting(), at.label().to_owned()));
            assert_eq!(listed, places.collect::<Vec<_>>());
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
}
