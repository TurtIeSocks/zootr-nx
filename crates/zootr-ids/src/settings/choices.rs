//! The settings that pick one of several values.

use serde_json::Value;
use zootr_game::worded::Worded;

use super::{At, DoorOfTime, Id, OpenForest, Settings, picks};
use crate::settings::Setting;
use crate::vocab::Item;

picks! {
    /// How big each chest is.
    ChestSize for Setting::ChestSize {
        /// As the game has them
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Every big chest becomes a small one
        Small = "small": "All small";
        /// Big for an item the seed needs, the boss key chest for a boss key,
        /// small otherwise
        Matches = "matches": "Matches contents";
        /// Every small chest becomes a big one: for the sweep that checks each
        /// spot fits a big chest. Not offered as a setting
        Big = "big": "All big", hidden;
    }
}

picks! {
    /// How items are placed.
    Logic for Setting::Logic {
        /// Every check Link can be shown to reach is reachable, without tricks
        #[default]
        Glitchless = "glitchless": "Glitchless";
        /// Items anywhere, so a seed may be unbeatable
        NoLogic = "no-logic": "No logic";
    }
}

picks! {
    /// Where each dungeon's map and compass are: in the chest that held them,
    /// held from the start, or shuffled to the checks of their own dungeon, of
    /// any dungeon, outside every dungeon, or anywhere.
    MapsCompasses for Setting::MapsCompasses {
        /// In the chest that held them, as in the game
        #[default]
        Vanilla = "vanilla": DungeonKeys::Vanilla.label();
        /// Held from the start, so the chests that held them are checks
        Start = "start": DungeonKeys::Start.label();
        /// Each at a check in its own dungeon
        OwnDungeon = "own-dungeon": "Own Dungeon";
        /// Each at a check in any dungeon
        AnyDungeon = "any-dungeon": "Any Dungeon";
        /// Each at a check outside every dungeon
        Overworld = "overworld": "Overworld";
        /// Each at any check
        Anywhere = "anywhere": "Anywhere";
    }
}

impl MapsCompasses {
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

picks! {
    /// Where a dungeon's small keys are: in their chests, held from the
    /// start, or shuffled. Whether a shuffled dungeon's come as a ring is
    /// [`KeyRings`]'s.
    DungeonKeys for Setting::Keys {
        /// Found in their chests, as in the game
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Held from the start, so the chests that held them are checks
        Start = "start": "Start with them";
        /// Each at a check in its own dungeon
        OwnDungeon = "own-dungeon": MapsCompasses::OwnDungeon.label();
        /// Each at any check
        Anywhere = "anywhere": MapsCompasses::Anywhere.label();
    }
}

impl DungeonKeys {
    /// Whether the chests that held keys are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }

    /// Whether small keys come as copies the hook credits to their own
    /// dungeon.
    pub fn copies(self) -> bool {
        matches!(self, Self::OwnDungeon | Self::Anywhere)
    }

    /// This pick with no key held to its own dungeon.
    pub fn freed(self) -> Self {
        match self {
            Self::OwnDungeon => Self::Anywhere,
            pick => pick,
        }
    }
}

picks! {
    /// Whether a dungeon's shuffled small keys come as one ring.
    KeyRings for Setting::KeyRings {
        /// Each small key on its own
        #[default]
        Off = "off": "Off";
        /// Each dungeon's small keys as one ring
        On = "on": "On";
        /// Each dungeon rolls its own from the seed: a ring, or its keys one
        /// by one
        Random = "random": "Random";
    }
}

/// The dungeons with small keys.
pub const KEYED: usize = 8;

picks! {
    /// How one dungeon's small keys come: as its ring, or one key at a time.
    KeyMode {
        /// One copy, which fills the dungeon's counter at once
        Rings = "rings";
        /// One copy for each key, each adding one to the counter. Keys left in
        /// their chests or held from the start ask the same counts.
        #[default]
        Singles = "singles";
    }
}

impl KeyMode {
    /// How many copies `keys` stands for: one ring, or that many keys.
    pub fn count(self, keys: u32) -> u32 {
        match self {
            Self::Rings => 1,
            Self::Singles => keys,
        }
    }

    /// A roll between the two, each as likely.
    pub fn flip(rng: &mut crate::rng::Rng) -> Self {
        match rng.below(2) {
            0 => Self::Rings,
            _ => Self::Singles,
        }
    }
}

picks! {
    /// Where the temples' boss keys are: as [`DungeonKeys`], or on their
    /// dungeons' key rings.
    BossKeys for Setting::BossKeys {
        /// Found in their chests, as in the game
        #[default]
        Vanilla = "vanilla": DungeonKeys::Vanilla.label();
        /// Held from the start, so the chests that held them are checks
        Start = "start": DungeonKeys::Start.label();
        /// Each at a check in its own dungeon
        OwnDungeon = "own-dungeon": DungeonKeys::OwnDungeon.label();
        /// Each at any check
        Anywhere = "anywhere": DungeonKeys::Anywhere.label();
        /// Each on its dungeon's key ring. A dungeon whose small keys come one
        /// at a time has no ring, so its boss key lands where they do
        /// ([`crate::keys::KeyModes::boss`])
        Rings = "rings": "On Keyrings";
    }
}

impl BossKeys {
    /// Where a boss key that goes with the small keys is: Ganon's Castle's,
    /// and every one in settings saved before this one.
    pub fn following(keys: DungeonKeys) -> Self {
        match keys {
            DungeonKeys::Vanilla => Self::Vanilla,
            DungeonKeys::Start => Self::Start,
            DungeonKeys::OwnDungeon => Self::OwnDungeon,
            DungeonKeys::Anywhere => Self::Anywhere,
        }
    }

    /// Whether each comes as a copy of its own, dealt to a check.
    pub fn copies(self) -> bool {
        matches!(self, Self::OwnDungeon | Self::Anywhere)
    }

    /// This pick with no key held to its own dungeon.
    pub fn freed(self) -> Self {
        match self {
            Self::OwnDungeon => Self::Anywhere,
            pick => pick,
        }
    }

    /// Whether the chests that held them are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }
}

picks! {
    /// Where the Gerudo thieves' keys are, one for each cell left jailed.
    FortressKeys for Setting::FortressKeys {
        /// Carried by the thieves, as in the game
        #[default]
        Vanilla = "vanilla": DungeonKeys::Vanilla.label();
        /// Held from the start, so the keys the thieves carry are checks
        Start = "start": DungeonKeys::Start.label();
        /// One ring for every cell, at any check, and the thieves' keys are
        /// checks
        Rings = "rings": "Key rings";
        /// Each key on its own, at any check, and the thieves' keys are checks
        Singles = "singles": "Keysanity";
        /// The seed rolls a ring or the keys one by one
        Mixed = "mixed": "Rings or Keysanity";
    }
}

impl FortressKeys {
    /// Whether the keys the thieves carry are checks.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }

    /// Whether the keys come as copies the hook credits to the Fortress.
    pub fn copies(self) -> bool {
        matches!(self, Self::Rings | Self::Singles | Self::Mixed)
    }
}

picks! {
    /// Where the silver rupees are: in their rooms, each one in the pool, or
    /// each puzzle's five as one pouch in the pool. How each puzzle's come is
    /// its [`SilverMode`](super::SilverMode).
    SilverRupees for Setting::SilverRupees {
        /// In their rooms, counted as the game counts them
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Each one an item in the pool, its spot a check
        Shuffled = "shuffled": "Shuffled";
        /// Each puzzle's five as one pouch in the pool, every spot a check
        Pouches = "pouches": "Pouches";
        /// Each puzzle rolls its own from the seed: its five rupees, or a pouch
        Mixed = "mixed": "Shuffled or Pouches";
    }
}

impl SilverRupees {
    /// Whether the rupees' spots are checks and their counters count what
    /// Link holds.
    pub fn moved(self) -> bool {
        self != Self::Vanilla
    }
}

picks! {
    /// How many slots of each shop sell a check, with shopsanity on.
    ShopSlots for Setting::ShopSlots {
        One = "1": "1";
        Two = "2": "2";
        Three = "3": "3";
        #[default]
        Four = "4": "4";
        Five = "5": "5";
        Six = "6": "6";
        Seven = "7": "7";
        Eight = "8": "8 (every slot)";
        /// Each shop rolls its own count, 1 to 8, from the seed.
        Random = "random": "Random (1-8 each shop)";
    }
}

/// The shops whose slots can be checks.
pub const SHOPS: usize = 8;

impl ShopSlots {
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

picks! {
    /// Which Business Scrubs sell a check, once.
    Scrubs for Setting::Scrubs {
        /// Every scrub sells what it always did.
        #[default]
        Off = "off": "Off";
        /// The scrubs that sell once in the vanilla game: the bag upgrades and
        /// the heart pieces. The rest sell their ammo on repeat.
        OneTime = "one-time": "One-Time Only";
        /// Every scrub outside the Dream World.
        All = "all": "All";
    }
}

picks! {
    /// Which of the Zora's River frogs' rewards are checks.
    Frogs for Setting::Frogs {
        /// They give what they always did.
        #[default]
        Off = "off": "Off";
        /// The Song of Storms' heart piece and their own game's.
        HeartPieces = "heart-pieces": "Heart Pieces";
        /// Those two, and one for each song they pay rupees for.
        All = "all": "All Seven";
    }
}

picks! {
    /// Where the three stones and six medallions are.
    DungeonRewards for Setting::DungeonRewards {
        /// With the giver the game has for each.
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Shuffled among the eight bosses and Rauru.
        Bosses = "bosses": "Bosses";
        /// Each at any check.
        Anywhere = "anywhere": "Anywhere";
    }
}

picks! {
    /// What Link finds in his pocket as a new game starts.
    LinksPocket for Setting::LinksPocket {
        /// Nothing: it's no check.
        #[default]
        Off = "off": "Off";
        /// One of the nine rewards.
        StoneOrMedallion = "stone-or-medallion": "Stone or Medallion";
        /// One of the three Spiritual Stones.
        Stone = "stone": "Stone";
        /// One of the six medallions.
        Medallion = "medallion": "Medallion";
        /// Any item of the pool.
        Anything = "anything": "Anything";
    }
}

impl LinksPocket {
    /// Whether the pick is of the nine rewards, so it waits on them moving.
    pub(super) fn is_reward(self) -> bool {
        matches!(self, Self::StoneOrMedallion | Self::Stone | Self::Medallion)
    }
}

picks! {
    /// Whether the bean seller's first sale is a check.
    Beans for Setting::Beans {
        /// He sells beans one at a time, as in the game.
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// His first sale is a check, and a pack of ten beans is in the pool.
        Shuffled = "shuffled": "Shuffled";
    }
}

picks! {
    /// How much of the seed's junk becomes ice traps.
    IceTraps for Setting::IceTraps {
        /// None
        #[default]
        Off = "off": "Off";
        /// One in ten
        Some = "some": "Some (1 in 10)";
        /// Half
        Lots = "lots": "Lots (half)";
        /// All of it
        Mayhem = "mayhem": "Mayhem (all junk)";
    }
}

impl IceTraps {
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

picks! {
    /// What a disguised ice trap is called on a shelf and in an offer.
    IceTrapNames for Setting::IceTrapNames {
        /// A look-alike of its disguise's name, from the game's own words
        #[default]
        Similar = "similar": "Similar";
        /// Its disguise's name with one vowel changed
        Misspelled = "misspelled": "Misspelled";
        /// Its disguise's name
        Identical = "identical": "Identical";
        /// Ice Trap
        Revealed = "revealed": "Revealed";
    }
}

picks! {
    /// Which dungeon doors lead to another dungeon.
    DungeonEntrances for Setting::ShuffleDungeonEntrances {
        /// Every door leads where it always does
        #[default]
        Off = "off": "Off";
        /// The eleven dungeons swap doors
        On = "on": "On";
        /// The eleven dungeons and Ganon's Castle swap doors
        OnGanon = "on-ganon": "On, with Ganon's Castle";
    }
}

impl DungeonEntrances {
    /// Any door can lead adult Link to the Deku Tree, so its debris goes.
    pub(super) fn forces(self) -> Forces {
        match self {
            Self::Off => NOTHING,
            Self::On | Self::OnGanon => (&[At::On(Setting::AdultDekuTree)], &[]),
        }
    }
}

picks! {
    /// Whether the boss doors lead to each other's rooms.
    BossEntrances for Setting::ShuffleBossEntrances {
        /// Every boss door leads to its own boss
        #[default]
        Off = "off": "Off";
        /// The eight boss doors swap rooms
        On = "on": "On";
    }
}

impl BossEntrances {
    /// As [`DungeonEntrances::forces`]: adult Link may need Gohma's door.
    pub(super) fn forces(self) -> Forces {
        match self {
            Self::Off => NOTHING,
            Self::On => (&[At::On(Setting::AdultDekuTree)], &[]),
        }
    }
}

/// What a choice's pick makes of others, then the items it starts Link with.
pub(super) type Forces = (&'static [At], &'static [Item]);
const NOTHING: Forces = (&[], &[]);

picks! {
    /// How old Link is on a new file.
    StartingAge for Setting::StartingAge {
        /// A child in Link's house, as the game starts
        #[default]
        Child = "child": "Child";
        /// An adult in the Temple of Time
        Adult = "adult": "Adult";
        /// Child or adult, rolled from the seed. An adult roll opens the Door of Time and the forest
        Random = "random": "Random";
    }
}

/// What an adult start forces ([`StartingAge::forces`]).
const ADULT: [At; 2] = [DoorOfTime::Open.at(), OpenForest::Open.at()];

impl StartingAge {
    /// Adult goes back to child at the pedestal, which only the open door
    /// swaps at once, and a child sent back mustn't be shut in the forest.
    /// Adult Mido stays where the player's own setting leaves him: his
    /// gate is in logic, and a spawn roll keeps no start past him that
    /// Link can't leave (`entrances::spawns::leaves`).
    /// Random forces it only once it rolls adult ([`super::roll_age`]): a
    /// child roll plays the game's own forest and door.
    pub(super) fn forces(self) -> Forces {
        match self {
            Self::Adult => (&ADULT, &[]),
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

picks! {
    /// What caps the Bombchus Link can hold.
    Bombchus for Setting::Bombchus {
        /// The bomb bag's cap, as in the game
        #[default]
        BombBag = "bomb-bag": "The bomb bag's";
        /// Their own cap, the Biggest Bomb Bag's
        Free = "free": "Their own, 40";
        /// Three Bombchu Bags in the pool, each a size up
        Bag = "bag": "Bombchu Bags";
    }
}

picks! {
    /// What a gossip stone will tell Link when he reads it.
    StoneHints for Setting::Hints {
        /// Nothing: the stones read as in the game
        #[default]
        Off = "off": "Off";
        /// Its hint, with no mask and no small talk
        Always = "always": "Always";
        /// Its hint only while Link holds the Echo Gem
        AgonyStone = "agony-stone": "With the Echo Gem";
        /// Its hint only while Link wears the Mask of Truth
        MaskTruth = "mask-truth": "With the Mask of Truth";
    }
}

impl StoneHints {
    /// Whether a stone reads its hint at all.
    pub fn on(self) -> bool {
        self != Self::Off
    }
}

picks! {
    /// Which checks the gossip stones' item hints are drawn from.
    HintDistribution for Setting::HintDistribution {
        /// Every shuffled check, whatever it holds
        Everything = "everything": "Everything";
        /// Every check holding an item some rule asks for
        #[default]
        Needed = "needed": "Needed";
        /// Every check on the Way of the Hero, the earliest first
        TheWay = "the-way": "Way of the Hero";
    }
}

picks! {
    /// How closely a gossip stone says where an item is.
    HintClarity for Setting::HintClarity {
        /// The check itself, and its area
        Place = "place": "Check";
        /// Its area alone
        #[default]
        Area = "area": "Area";
    }
}

picks! {
    /// Which enemy stands at each enemy placement.
    Enemies for Setting::Enemies {
        /// As the game places them
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Each placement draws a kind of its habitat
        Shuffled = "shuffled": "Shuffled";
        /// None, but those a check or a gate needs: for the play harness's
        /// seeds. Not offered in the app
        None = "none": "None", hidden;
    }
}

picks! {
    /// Where Richard and the Market's strays are.
    Dogs for Setting::Dogs {
        /// Where the game has them
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// Each at a spot of the Market's streets
        Market = "market": "Within Market";
        /// Each at a spot anywhere, at both ages, day and night
        Anywhere = "anywhere": "Anywhere";
    }
}

picks! {
    /// How Shuffled enemies weigh the kinds they draw.
    EnemyOdds for Setting::EnemyOdds {
        /// Each kind as often as the game places it
        #[default]
        Weighted = "weighted": "Weighted";
        /// Every kind left on as often as any other
        Uniform = "uniform": "Uniform";
    }
}

/// Each of `id`'s `N` parts as `settings` carry them.
pub(super) fn carried<T: Worded, const N: usize>(
    settings: &Settings,
    id: Setting,
) -> [Option<T>; N] {
    std::array::from_fn(|i| {
        let value = settings.get(Id::Part(id, i + 1)).and_then(Value::as_str)?;
        T::from_word(value)
    })
}
