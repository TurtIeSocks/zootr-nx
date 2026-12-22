//! The settings that pick one of several values.

use clap::ValueEnum;
use serde_json::Value;

use super::Settings;
use crate::known::{Name, actor};

/// How big each chest is.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum ChestSize {
    /// As the game has them
    #[default]
    Vanilla,
    /// Every big chest becomes a small one
    Small,
    /// Big for an item the seed needs, the boss key chest for a boss key,
    /// small otherwise
    Matches,
    /// Every small chest becomes a big one: for the sweep that checks each
    /// spot fits a big chest. Not offered as a setting
    #[value(hide = true)]
    Big,
}

impl ChestSize {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Small => "All small",
            Self::Matches => "Matches contents",
            Self::Big => "All big",
        }
    }
}

/// How items are placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Logic {
    /// Every check Link can be shown to reach is reachable, without tricks
    #[default]
    Glitchless,
    /// Items anywhere, so a seed may be unbeatable
    NoLogic,
}

impl Logic {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Glitchless => "Glitchless",
            Self::NoLogic => "No logic",
        }
    }
}

/// Whether Link starts with keys he'd otherwise find.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Keys {
    /// Found in their chests, as in the game
    #[default]
    Vanilla,
    /// Held from the start, so the chests that held them are checks
    Start,
}

impl Keys {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Start => "Start with them",
        }
    }
}

/// Where each dungeon's map and compass are: in the chest that held them,
/// held from the start, or shuffled to the checks of their own dungeon, of
/// any dungeon, outside every dungeon, or anywhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum MapsCompasses {
    /// In the chest that held them, as in the game
    #[default]
    Vanilla,
    /// Held from the start, so the chests that held them are checks
    Start,
    /// Each at a check in its own dungeon
    OwnDungeon,
    /// Each at a check in any dungeon
    AnyDungeon,
    /// Each at a check outside every dungeon
    Overworld,
    /// Each at any check
    Anywhere,
}

impl MapsCompasses {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => Keys::Vanilla.label(),
            Self::Start => Keys::Start.label(),
            Self::OwnDungeon => "Own Dungeon",
            Self::AnyDungeon => "Any Dungeon",
            Self::Overworld => "Overworld",
            Self::Anywhere => "Anywhere",
        }
    }

    /// Whether the chests that held the maps and compasses are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }

    /// Whether Link holds every map and compass from the start, so no copy
    /// is dealt.
    pub fn held(self) -> bool {
        self == Self::Start
    }

    /// Whether the copies are dealt from the pool: the four shuffled picks.
    /// Their actors, lines and flag sets are written only for these.
    pub fn dealt(self) -> bool {
        self.moved() && !self.held()
    }

    /// Whether the pick names a region each copy must land in. Those copies
    /// can't wait behind the filler that may go anywhere.
    pub fn pinned(self) -> bool {
        matches!(self, Self::OwnDungeon | Self::AnyDungeon | Self::Overworld)
    }
}

/// Where a dungeon's keys are: [`Keys`], or shuffled.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum DungeonKeys {
    /// Found in their chests, as in the game
    #[default]
    Vanilla,
    /// Held from the start, so the chests that held them are checks
    Start,
    /// Each dungeon's small keys as one ring, and its boss key, in any chest
    Rings,
    /// Each small key and boss key on its own, in any chest
    Singles,
    /// Each dungeon rolls its own from the seed: a ring, or its keys one
    /// by one
    Mixed,
}

impl DungeonKeys {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Rings => "Key rings",
            Self::Singles => "Keysanity",
            Self::Mixed => "Rings or Keysanity",
            Self::Vanilla => Keys::Vanilla.label(),
            Self::Start => Keys::Start.label(),
        }
    }

    /// Whether the chests that held keys are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }

    /// Whether small keys come as copies the hook credits to their own
    /// dungeon, dealt to any chest.
    pub fn copies(self) -> bool {
        matches!(self, Self::Rings | Self::Singles | Self::Mixed)
    }
}

/// Where the temples' boss keys are: [`Keys`], or each copy at any check.
/// Ganon's Castle's follows [`DungeonKeys`] until it has a setting of its
/// own.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum BossKeys {
    /// Found in their chests, as in the game
    #[default]
    Vanilla,
    /// Held from the start, so the chests that held them are checks
    Start,
    /// Each one at any check, and the chests that held them are checks
    Shuffled,
    /// Ganon's Castle's alone, with a goal: given once it's met, so out of
    /// the pool, and its chest a check (`ganons-boss-key`)
    #[value(skip)]
    Goal,
}

impl BossKeys {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => Keys::Vanilla.label(),
            Self::Start => Keys::Start.label(),
            Self::Shuffled => "Shuffled",
            Self::Goal => "Goal",
        }
    }

    /// Where the boss keys were when `keys` dealt them too: held with
    /// Start, shuffled with any copies. Settings saved before this one
    /// read so, as does Ganon's Castle's boss key.
    pub fn following(keys: DungeonKeys) -> Self {
        match keys {
            DungeonKeys::Vanilla => Self::Vanilla,
            DungeonKeys::Start => Self::Start,
            DungeonKeys::Rings | DungeonKeys::Singles | DungeonKeys::Mixed => Self::Shuffled,
        }
    }

    /// Whether the chests that held them are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }
}

/// Where the Gerudo thieves' keys are, one for each cell left jailed:
/// [`Keys`], or shuffled as a ring or one by one, as [`DungeonKeys`].
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum FortressKeys {
    /// Carried by the thieves, as in the game
    #[default]
    Vanilla,
    /// Held from the start, so the keys the thieves carry are checks
    Start,
    /// One ring for every cell, at any check, and the thieves' keys are
    /// checks
    Rings,
    /// Each key on its own, at any check, and the thieves' keys are checks
    Singles,
    /// The seed rolls a ring or the keys one by one
    Mixed,
}

impl FortressKeys {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => Keys::Vanilla.label(),
            Self::Start => Keys::Start.label(),
            Self::Rings => DungeonKeys::Rings.label(),
            Self::Singles => DungeonKeys::Singles.label(),
            Self::Mixed => DungeonKeys::Mixed.label(),
        }
    }

    /// Whether the keys the thieves carry are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }

    /// Whether the keys come as copies the hook credits to the Fortress.
    pub fn copies(self) -> bool {
        matches!(self, Self::Rings | Self::Singles | Self::Mixed)
    }
}

/// Where the silver rupees are: in their rooms, each one in the pool, or
/// each puzzle's five as one pouch in the pool.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum SilverRupees {
    /// In their rooms, counted as the game counts them
    #[default]
    Vanilla,
    /// Each one an item in the pool, its spot a check
    Shuffled,
    /// Each puzzle's five as one pouch in the pool, every spot a check
    Pouches,
}

impl SilverRupees {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Shuffled => "Shuffled",
            Self::Pouches => "Pouches",
        }
    }

    /// Whether the rupees' spots are checks and their counters count what
    /// Link holds.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }
}

/// How many slots of each shop sell a check, with shopsanity on.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum ShopSlots {
    #[value(name = "1")]
    One,
    #[value(name = "2")]
    Two,
    #[value(name = "3")]
    Three,
    #[default]
    #[value(name = "4")]
    Four,
    #[value(name = "5")]
    Five,
    #[value(name = "6")]
    Six,
    #[value(name = "7")]
    Seven,
    #[value(name = "8")]
    Eight,
    /// Each shop rolls its own count, 1 to 8, from the seed.
    Random,
}

impl ShopSlots {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Random => "Random (1-8 each shop)",
            n => ["1", "2", "3", "4", "5", "6", "7", "8 (every slot)"][n as usize],
        }
    }

    /// How many check slots shop number `shop` has on seed `seed`.
    pub fn count(self, shop: usize, seed: u64) -> usize {
        match self {
            Self::Random => {
                let roll = crate::rng::Rng::new(seed.rotate_left(23) ^ shop as u64).below(8);
                1 + roll as usize
            }
            n => n as usize + 1,
        }
    }
}

/// How much one of a supply gives, by its kind ([`crate::packs`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Sizes {
    /// As the game has it.
    Vanilla,
    Sparse,
    #[default]
    Normal,
    Plentiful,
    /// A number for each kind.
    Custom,
}

impl Sizes {
    pub(super) fn label(self) -> &'static str {
        ["Vanilla", "Sparse", "Normal", "Plentiful", "Custom"][self as usize]
    }
}

/// What a check holding ammo Link can't use yet gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum UnusableAmmo {
    /// The supply he's lowest on ([`crate::low`]).
    #[default]
    AsNeeded,
    /// Always the [`StandInRupee`].
    Rupees,
}

impl UnusableAmmo {
    pub(super) fn label(self) -> &'static str {
        ["As Needed", "Rupees"][self as usize]
    }
}

/// The rupee a check gives in place of ammo Link can't use yet, when no
/// supply stands in ([`crate::ammo::without`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum StandInRupee {
    Green,
    Blue,
    #[default]
    Red,
    Purple,
    Gold,
}

impl StandInRupee {
    pub(super) fn label(self) -> &'static str {
        ["Green", "Blue", "Red", "Purple", "Gold"][self as usize]
    }

    /// The chest's rupee of this color.
    pub fn actor(self) -> &'static Name {
        match self {
            Self::Green => actor::T_BOX_RUPEE_GREEN,
            Self::Blue => actor::T_BOX_RUPEE_BLUE,
            Self::Red => actor::T_BOX_RUPEE_RED,
            Self::Purple => actor::T_BOX_RUPEE_PURPLE,
            Self::Gold => actor::T_BOX_RUPEE_GOLD,
        }
    }
}

/// Which Business Scrubs sell a check, once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Scrubs {
    /// Every scrub sells what it always did.
    #[default]
    Off,
    /// The scrubs that sell once in the vanilla game: the bag upgrades and
    /// the heart pieces. The rest sell their ammo on repeat.
    OneTime,
    /// Every scrub outside the Dream World.
    All,
}

impl Scrubs {
    pub(super) fn label(self) -> &'static str {
        ["Off", "One-Time Only", "All"][self as usize]
    }
}

/// Which of the Zora's River frogs' rewards are checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Frogs {
    /// They give what they always did.
    #[default]
    Off,
    /// The Song of Storms' heart piece and their own game's.
    HeartPieces,
    /// Those two, and one for each song they pay rupees for.
    All,
}

impl Frogs {
    pub(super) fn label(self) -> &'static str {
        ["Off", "Heart Pieces", "All Seven"][self as usize]
    }
}

/// Whether the bean seller's first sale is a check.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Beans {
    /// He sells beans one at a time, as in the game.
    #[default]
    Vanilla,
    /// His first sale is a check, and a pack of ten beans is in the pool.
    Shuffled,
}

impl Beans {
    pub(super) fn label(self) -> &'static str {
        ["Vanilla", "Shuffled"][self as usize]
    }
}

/// How much of the seed's junk becomes ice traps.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum IceTraps {
    /// None
    #[default]
    Off,
    /// One in ten
    Some,
    /// Half
    Lots,
    /// All of it
    Mayhem,
}

impl IceTraps {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Some => "Some (1 in 10)",
            Self::Lots => "Lots (half)",
            Self::Mayhem => "Mayhem (all junk)",
        }
    }

    /// How many of `junk` pieces become traps: a tenth and a half rounded
    /// up, so a seed with any junk gets at least one.
    pub fn of(self, junk: usize) -> usize {
        let (n, d) = self.share();
        (junk * n).div_ceil(d)
    }

    /// The share of junk that becomes traps, as a fraction.
    pub fn share(self) -> (usize, usize) {
        match self {
            Self::Off => (0, 1),
            Self::Some => (1, 10),
            Self::Lots => (1, 2),
            Self::Mayhem => (1, 1),
        }
    }
}

/// What a disguised ice trap is called on a shelf and in an offer.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum IceTrapNames {
    /// A look-alike of its disguise's name, from the game's own words
    #[default]
    Similar,
    /// Its disguise's name with one vowel changed
    Misspelled,
    /// Its disguise's name
    Identical,
    /// Ice Trap
    Revealed,
}

impl IceTrapNames {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Similar => "Similar",
            Self::Misspelled => "Misspelled",
            Self::Identical => "Identical",
            Self::Revealed => "Revealed",
        }
    }
}

/// When Jabu-Jabu waits in the adult fountain.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum AdultJabu {
    /// Never: the adult fountain has no Jabu
    #[default]
    Off,
    /// From the start
    Always,
    /// Once the Water sage is done, after Morpha
    AfterMorpha,
}

impl AdultJabu {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Always => "Always",
            Self::AfterMorpha => "After Morpha",
        }
    }
}

/// Which dungeon doors lead to another dungeon.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum DungeonEntrances {
    /// Every door leads where it always does
    #[default]
    Off,
    /// The eleven dungeons swap doors
    On,
    /// The eleven dungeons and Ganon's Castle swap doors
    OnGanon,
}

impl DungeonEntrances {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::On => "On",
            Self::OnGanon => "On, with Ganon's Castle",
        }
    }

    /// Any door can lead adult Link to the Deku Tree, so its debris goes.
    pub(super) fn forces(self) -> Forces {
        match self {
            Self::Off => NOTHING,
            Self::On | Self::OnGanon => (&[crate::presets::ADULT_DEKU_TREE], &[]),
        }
    }
}

/// Whether the boss doors lead to each other's rooms.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum BossEntrances {
    /// Every boss door leads to its own boss
    #[default]
    Off,
    /// The eight boss doors swap rooms
    On,
}

impl BossEntrances {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::On => "On",
        }
    }

    /// As [`DungeonEntrances::forces`]: adult Link may need Gohma's door.
    pub(super) fn forces(self) -> Forces {
        match self {
            Self::Off => NOTHING,
            Self::On => (&[crate::presets::ADULT_DEKU_TREE], &[]),
        }
    }
}

/// What a choice's pick turns on: toggles and other choices' picks (as
/// `id=option`), then start inventory words.
pub(super) type Forces = (&'static [&'static str], &'static [&'static str]);
const NOTHING: Forces = (&[], &[]);

/// How old Link is on a new file.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum StartingAge {
    /// A child in Link's house, as the game starts
    #[default]
    Child,
    /// An adult in the Temple of Time
    Adult,
    /// Child or adult, rolled from the seed. An adult roll opens the Door of Time and the forest
    Random,
}

impl StartingAge {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Child => "Child",
            Self::Adult => "Adult",
            Self::Random => "Random",
        }
    }

    /// Adult goes back to child at the pedestal, which only the open door
    /// swaps at once, and a child sent back mustn't be shut in the forest.
    /// Adult Mido stays where the player's own setting leaves him: his
    /// gate is in logic, and a spawn roll keeps no start past him that
    /// Link can't leave ([`crate::entrances::spawns::leaves`]).
    /// Random forces it only once it rolls adult ([`super::roll_age`]): a
    /// child roll plays the game's own forest and door.
    pub(super) fn forces(self) -> Forces {
        match self {
            Self::Adult => (&[super::DOOR_OPEN, crate::presets::OPEN_FOREST], &[]),
            Self::Child | Self::Random => NOTHING,
        }
    }

    /// `self` with random rolled from `seed`.
    pub fn resolve(self, seed: u64) -> Self {
        match self {
            Self::Random => match crate::rng::Rng::new(seed.rotate_left(17)).below(2) {
                0 => Self::Child,
                _ => Self::Adult,
            },
            age => age,
        }
    }
}

/// What caps the Bombchus Link can hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Bombchus {
    /// The bomb bag's cap, as in the game
    #[default]
    BombBag,
    /// Their own cap, the Biggest Bomb Bag's
    Free,
    /// Three Bombchu Bags in the pool, each a size up
    Bag,
}

impl Bombchus {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::BombBag => "The bomb bag's",
            Self::Free => "Their own, 40",
            Self::Bag => "Bombchu Bags",
        }
    }
}

/// A goal a gate can wait on, shared by the bridge and Ganon's Boss Key:
/// four set goals, the setting's own text, or one of the four rolled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GoalPreset {
    SixMedallions,
    StonesAndMedallions,
    EveryBoss,
    SkulltulaHunt,
    Custom,
    Random,
}

impl GoalPreset {
    /// What Random rolls from.
    const SET: [Self; 4] = [
        Self::SixMedallions,
        Self::StonesAndMedallions,
        Self::EveryBoss,
        Self::SkulltulaHunt,
    ];

    /// The goal's text: a set goal's own, Custom's `custom`, Random's roll
    /// off `seed`, rotated by `turn` so each gate rolls apart.
    pub fn text(self, custom: &str, seed: u64, turn: u32) -> String {
        match self {
            Self::SixMedallions => "6 of medallions".into(),
            Self::StonesAndMedallions => "9 of rewards".into(),
            Self::EveryBoss => "8 of bosses".into(),
            Self::SkulltulaHunt => "item:gold-skulltula-token*50".into(),
            Self::Custom => custom.into(),
            Self::Random => {
                let roll =
                    crate::rng::Rng::new(seed.rotate_left(turn)).below(Self::SET.len() as u64);
                Self::SET[roll as usize].text(custom, seed, turn)
            }
        }
    }

    /// Whether the text is the same on every seed: neither Custom nor
    /// Random.
    pub fn fixed(self) -> bool {
        Self::SET.contains(&self)
    }

    fn label(self) -> &'static str {
        match self {
            Self::SixMedallions => "Six Medallions",
            Self::StonesAndMedallions => "Stones and Medallions",
            Self::EveryBoss => "Every Boss",
            Self::SkulltulaHunt => "Skulltula Hunt",
            Self::Custom => "Custom",
            Self::Random => "Random",
        }
    }
}

/// How Link wins.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum WinCondition {
    /// By beating Ganon, as in the game
    #[default]
    DefeatGanon,
    /// By holding enough Triforce pieces
    TriforceHunt,
}

impl WinCondition {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::DefeatGanon => "Defeat Ganon",
            Self::TriforceHunt => "Triforce Hunt",
        }
    }
}

/// What raises the rainbow bridge to Ganon's Castle.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Bridge {
    /// Once Zelda gives the Light Arrows, as in the game
    #[default]
    Vanilla,
    /// Up from the start
    Open,
    /// Once Link holds all six medallions
    SixMedallions,
    /// Once Link holds the three stones and the six medallions
    StonesAndMedallions,
    /// Once Link has beaten the eight dungeon bosses
    EveryBoss,
    /// Once Link holds 50 Gold Skulltula tokens
    SkulltulaHunt,
    /// Once the `bridge-goal` setting's goal holds
    Custom,
    /// One of the four goals above, rolled from the seed
    Random,
}

impl Bridge {
    /// The rotation Random's roll takes, which no other roll uses.
    const TURN: u32 = 53;
    /// What Vanilla's bridge waits on: Zelda's Light Arrows scene, after
    /// the Shadow and Spirit Temples.
    const VANILLA: &str = "beat:bongo-bongo and beat:twinrova";

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Open => "Open",
            _ => self.preset().map_or("", GoalPreset::label),
        }
    }

    /// The goal this option waits on, if it waits on one.
    pub fn preset(self) -> Option<GoalPreset> {
        match self {
            Self::Vanilla | Self::Open => None,
            Self::SixMedallions => Some(GoalPreset::SixMedallions),
            Self::StonesAndMedallions => Some(GoalPreset::StonesAndMedallions),
            Self::EveryBoss => Some(GoalPreset::EveryBoss),
            Self::SkulltulaHunt => Some(GoalPreset::SkulltulaHunt),
            Self::Custom => Some(GoalPreset::Custom),
            Self::Random => Some(GoalPreset::Random),
        }
    }

    /// The goal's text, Random rolled off `seed`, if the bridge waits on
    /// a goal.
    pub fn goal_text(self, custom: &str, seed: u64) -> Option<String> {
        Some(self.preset()?.text(custom, seed, Self::TURN))
    }

    /// What the bridge waits on, as goal text: a goal's, or Vanilla's
    /// bosses. `None` stands open.
    pub fn need_text(self, custom: &str, seed: u64) -> Option<String> {
        match self {
            Self::Open => None,
            Self::Vanilla => Some(Self::VANILLA.into()),
            _ => self.goal_text(custom, seed),
        }
    }
}

/// How Link gets Ganon's Castle's boss key.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum GanonsBossKey {
    /// As the small keys deal it
    #[default]
    Keys,
    /// Given once Link holds all six medallions
    SixMedallions,
    /// Given once Link holds the three stones and the six medallions
    StonesAndMedallions,
    /// Given once Link has beaten the eight dungeon bosses
    EveryBoss,
    /// Given once Link holds 50 Gold Skulltula tokens
    SkulltulaHunt,
    /// Given once the `ganons-boss-key-goal` setting's goal holds
    Custom,
    /// One of the four goals above, rolled from the seed
    Random,
}

impl GanonsBossKey {
    /// The rotation Random's roll takes, which no other roll uses.
    const TURN: u32 = 59;

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Keys => "Keys",
            _ => self.preset().map_or("", GoalPreset::label),
        }
    }

    /// The goal that gives the key, if one does.
    pub fn preset(self) -> Option<GoalPreset> {
        match self {
            Self::Keys => None,
            Self::SixMedallions => Some(GoalPreset::SixMedallions),
            Self::StonesAndMedallions => Some(GoalPreset::StonesAndMedallions),
            Self::EveryBoss => Some(GoalPreset::EveryBoss),
            Self::SkulltulaHunt => Some(GoalPreset::SkulltulaHunt),
            Self::Custom => Some(GoalPreset::Custom),
            Self::Random => Some(GoalPreset::Random),
        }
    }

    /// The goal's text, Random rolled off `seed`, if a goal gives the key.
    pub fn goal_text(self, custom: &str, seed: u64) -> Option<String> {
        Some(self.preset()?.text(custom, seed, Self::TURN))
    }
}

/// Whether the six trials in Ganon's Castle stand between Link and the
/// tower.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Trials {
    /// Each trial cleared in the castle, as in the game
    #[default]
    AllSix,
    /// Every barrier down from the start
    Done,
}

impl Trials {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::AllSix => "All Six",
            Self::Done => "Done",
        }
    }
}

/// Whether the Door of Time stands open from the start.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum DoorOfTime {
    /// Opened as in the game, with the stones, the Ocarina of Time and its song
    #[default]
    Closed,
    /// Open from the start
    Open,
}

impl DoorOfTime {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Closed => "Closed",
            Self::Open => "Open",
        }
    }
}

/// How the Gerudo Fortress carpenters start.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum GerudoFortress {
    /// Link frees all four, as in the game
    #[default]
    Normal,
    /// Freeing any one frees all four
    Fast,
    /// All four free from the start
    Freed,
}

impl GerudoFortress {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Fast => "Fast",
            Self::Freed => "Freed",
        }
    }
}

/// What a gossip stone will tell Link when he reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum StoneHints {
    /// Nothing: the stones read as in the game
    #[default]
    Off,
    /// Its hint, with no mask and no small talk
    Always,
    /// Its hint only while Link holds the Echo Gem
    AgonyStone,
    /// Its hint only while Link wears the Mask of Truth
    MaskTruth,
}

impl StoneHints {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Always => "Always",
            Self::AgonyStone => "With the Echo Gem",
            Self::MaskTruth => "With the Mask of Truth",
        }
    }

    /// Whether a stone reads its hint at all.
    pub fn on(self) -> bool {
        self != Self::Off
    }
}

/// Which checks the gossip stones' item hints are drawn from.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum HintDistribution {
    /// Every shuffled check, whatever it holds
    Everything,
    /// Every check holding an item some rule asks for
    #[default]
    Needed,
    /// Every check on the Way of the Hero, the earliest first
    TheWay,
}

impl HintDistribution {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Everything => "Everything",
            Self::Needed => "Needed",
            Self::TheWay => "Way of the Hero",
        }
    }
}

/// How closely a gossip stone says where an item is.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum HintClarity {
    /// The check itself, and its area
    Place,
    /// Its area alone
    #[default]
    Area,
}

impl HintClarity {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Place => "Check",
            Self::Area => "Area",
        }
    }
}

/// Which enemy stands at each enemy placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Enemies {
    /// As the game places them
    #[default]
    Vanilla,
    /// Each placement draws a kind of its habitat
    Shuffled,
    /// None, but those a check or a gate needs: for the play harness's
    /// seeds. Not offered in the app
    #[value(hide = true)]
    None,
}

impl Enemies {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Shuffled => "Shuffled",
            Self::None => "None",
        }
    }
}

/// How Shuffled enemies weigh the kinds they draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum EnemyOdds {
    /// Each kind as often as the game places it
    #[default]
    Weighted,
    /// Every kind left on as often as any other
    Uniform,
}

impl EnemyOdds {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Weighted => "Weighted",
            Self::Uniform => "Uniform",
        }
    }
}

/// The word carrying part `n` (from 1) of choice `id`'s roll: Mixed
/// keys' dungeon `n`, Random slots' shop `n`. A seed takes a carried part
/// over its own roll, so the Archipelago world can roll them.
pub fn part(id: &str, n: usize) -> String {
    format!("{id}@{n}")
}

/// Each of `id`'s `N` parts as `settings` carry them.
pub(super) fn carried<T: ValueEnum, const N: usize>(
    settings: &Settings,
    id: &str,
) -> [Option<T>; N] {
    std::array::from_fn(|i| {
        let value = settings.get(&part(id, i + 1)).and_then(Value::as_str)?;
        T::from_str(value, false).ok()
    })
}
