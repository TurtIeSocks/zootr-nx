//! The settings that pick one of several values.

use clap::ValueEnum;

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
}

impl BossKeys {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => Keys::Vanilla.label(),
            Self::Start => Keys::Start.label(),
            Self::Shuffled => "Shuffled",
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
}

impl ShopSlots {
    pub(super) fn label(self) -> &'static str {
        ["1", "2", "3", "4", "5", "6", "7", "8 (every slot)"][self.count() - 1]
    }

    pub fn count(self) -> usize {
        self as usize + 1
    }
}

/// What every Business Scrub asks for its check.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum ScrubPrice {
    #[value(name = "10")]
    Ten,
    #[value(name = "20")]
    Twenty,
    #[default]
    #[value(name = "40")]
    Forty,
    #[value(name = "60")]
    Sixty,
    #[value(name = "90")]
    Ninety,
}

impl ScrubPrice {
    /// Every price fits the child's wallet, so logic never needs a bigger
    /// one for a scrub.
    pub fn rupees(self) -> i32 {
        PRICES[self as usize]
    }

    pub(super) fn label(self) -> &'static str {
        PRICE_LABELS[self as usize]
    }
}

/// The prices a scrub or merchant check can ask, each fitting the Kokiri
/// Wallet, and how the app says them.
const PRICES: [i32; 5] = [10, 20, 40, 60, 90];
const PRICE_LABELS: [&str; 5] = [
    "10 rupees",
    "20 rupees",
    "40 rupees",
    "60 rupees",
    "90 rupees",
];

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

/// What every merchant asks for his check: his own price, or one of the
/// scrubs' ([`PRICES`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum MerchantPrice {
    #[default]
    Vanilla,
    #[value(name = "10")]
    Ten,
    #[value(name = "20")]
    Twenty,
    #[value(name = "40")]
    Forty,
    #[value(name = "60")]
    Sixty,
    #[value(name = "90")]
    Ninety,
}

impl MerchantPrice {
    /// The rupees every merchant check asks, or none for each merchant's
    /// own. Every price, his own too, fits the Kokiri Wallet, so it changes
    /// no logic.
    pub fn rupees(self) -> Option<i32> {
        (self as usize).checked_sub(1).map(|i| PRICES[i])
    }

    pub(super) fn label(self) -> &'static str {
        match (self as usize).checked_sub(1) {
            Some(i) => PRICE_LABELS[i],
            None => "Vanilla",
        }
    }

    /// The pick among a new game's words (`id=value`, as `toggles_on` lists
    /// them), Vanilla when none names one.
    pub fn of(on: &std::collections::BTreeSet<String>) -> Self {
        let prefix = format!("{}=", super::MERCHANT_PRICE);
        (on.iter())
            .find_map(|w| Self::from_str(w.strip_prefix(&prefix)?, false).ok())
            .unwrap_or_default()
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
    /// Child or adult, rolled from the seed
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
    /// Random may roll adult, so it forces the same, shown before the roll.
    pub(super) fn forces(self) -> Forces {
        match self {
            Self::Adult | Self::Random => (&[super::DOOR_OPEN, crate::presets::OPEN_FOREST], &[]),
            Self::Child => NOTHING,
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

/// What raises the rainbow bridge to Ganon's Castle.
#[derive(Clone, Copy, Debug, Default, PartialEq, ValueEnum)]
pub enum Bridge {
    /// Once Zelda gives the Light Arrows, as in the game
    #[default]
    Vanilla,
    /// Once Link holds all six medallions
    SixMedallions,
    /// Up from the start
    Open,
}

impl Bridge {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::SixMedallions => "Six Medallions",
            Self::Open => "Open",
        }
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
