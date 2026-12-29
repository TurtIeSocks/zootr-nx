//! Every entry of the game's saved data (GameData) our code reads or writes
//! by its id, once, with its type. `saved!` holds the game's own, by their
//! ids: the murmur3 of names the hook can't hash. `ours!` holds what a seed
//! adds, by the names we gave them.

use core::fmt;
use core::marker::PhantomData;

use crate::layout::data::{self, Array};

/// The id of an entry of type `K`. A bare `u32` once compiled.
#[repr(transparent)]
pub struct Saved<K>(u32, PhantomData<K>);

impl<K> Saved<K> {
    /// An id read from the seed's table, or worked out.
    pub const fn at(id: u32) -> Self {
        Self(id, PhantomData)
    }

    pub const fn id(self) -> u32 {
        self.0
    }

    /// The entry `n` after this one, in a run a seed adds.
    pub const fn nth(self, n: u32) -> Self {
        Self::at(self.0.wrapping_add(n))
    }
}

// By hand: a derive would ask the same of `K`, which is only a name.
impl<K> Clone for Saved<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Saved<K> {}

impl<K> PartialEq for Saved<K> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<K> Eq for Saved<K> {}

impl<K> fmt::Debug for Saved<K> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "#{:08x}", self.0)
    }
}

/// As the dump's tools take an entry with no name: `#1234abcd`.
#[cfg(not(target_os = "none"))]
impl<K> fmt::Display for Saved<K> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// A type whose values the hook finds by itself, in its table's rows. The
/// table is named where one is read: a constant of the trait's moves the
/// patch's data about.
pub trait InTable {
    type Value;
}

macro_rules! types {
    ($($(#[$doc:meta])* $K:ident $(: $V:ty)?,)*) => {$(
        $(#[$doc])*
        pub enum $K {}
        $(impl InTable for $K {
            type Value = $V;
        })?
    )*};
}

// Named as the game's own tables are: the dump's test asks for each by it.
types! {
    Bool: data::Bool,
    /// A condition worked out from other entries, which holds no value.
    BoolExp,
    Int: data::Int,
    String64: data::String64,
    Binary: data::Binary,
    UIntArray: Array<u32>,
    UInt64: data::Int64,
    UInt64Array: Array<u64>,
    // What only the host reads.
    UInt,
    Int64,
    Float,
    /// One of a list of names, kept as its number.
    Enum,
    /// Named members, each another entry's id.
    Struct,
}

/// A row as the tests read it.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub row: &'static str,
    /// Its type's name, a GameData table's.
    pub kind: &'static str,
    pub id: u32,
}

macro_rules! saved {
    ($($(#[$doc:meta])* $ROW:ident: $K:ident = $id:literal,)*) => {
        $($(#[$doc])* pub const $ROW: Saved<$K> = Saved::at($id);)*

        /// Every row of the game's own.
        #[cfg(not(target_os = "none"))]
        pub const GAMES: &[Row] = &[$(Row {
            row: stringify!($ROW),
            kind: stringify!($K),
            id: $ROW.id(),
        },)*];
    };
}

/// A name is written in parts where it starts as the game's names do.
macro_rules! ours {
    ($($(#[$doc:meta])* $ROW:ident: $K:ident = $($part:literal)+,)*) => {
        $($(#[$doc])* pub const $ROW: Saved<$K> =
            Saved::at(murmur3(concat!($($part),+).as_bytes()));)*

        /// Every row a seed adds, with its name.
        #[cfg(not(target_os = "none"))]
        pub const OURS: &[(Row, &str)] = &[$((
            Row {
                row: stringify!($ROW),
                kind: stringify!($K),
                id: $ROW.id(),
            },
            concat!($($part),+),
        ),)*];
    };
}

saved! {
    /// Link's hearts, in quarters, and the most he can have.
    HEARTS: Int = 0x31ab_5580,
    MAX_HEARTS: Int = 0xfbe0_1da1,
    /// Link's magic, and the meter's size: 0 until he has one.
    MAGIC: Int = 0x76b1_8200,
    MAX_MAGIC: Int = 0x12d6_3a97,
    /// Link's rupees.
    RUPEES: Int = 0xa779_21d7,
    /// How much he has of each kind of ammo.
    STICKS: Int = 0xb949_4411,
    NUTS: Int = 0xf30d_9f54,
    SEEDS: Int = 0x5fad_f7fc,
    ARROWS: Int = 0x518e_c74b,
    BOMBS: Int = 0xdb1b_cd4f,
    BOMBCHUS: Int = 0xdf7c_517a,
    /// The actor of the bag that holds each, empty until he has one.
    WALLET: String64 = 0x3e42_affa,
    STICK_BAG: String64 = 0x2808_ee1c,
    NUT_BAG: String64 = 0x0da3_a7a7,
    BULLET_BAG: String64 = 0xd732_dd7f,
    QUIVER: String64 = 0xb629_4119,
    BOMB_BAG: String64 = 0xa835_e3b0,
    /// Set once Link has had each.
    HAS_SLINGSHOT: Bool = 0x0ec2_2ee1,
    HAS_BOW: Bool = 0x69ec_28be,
    HAS_SILVER_SCALE: Bool = 0x1208_fb3e,
    HAS_GOLD_SCALE: Bool = 0xccc1_909a,
    /// Set once Link has ever held a Bombchu, which the game's own Bombchu
    /// drops wait for.
    HAS_BOMBCHU: Bool = 0x5ab4_9c8e,
    /// Ganon's Castle's boss key.
    HAS_GANONS_BOSS_KEY: Bool = 0x2fd5_9293,
    /// The temples' boss keys.
    HAS_FOREST_TEMPLE_BOSS_KEY: Bool = 0x4273_33a0,
    HAS_FIRE_TEMPLE_BOSS_KEY: Bool = 0xb72d_73df,
    HAS_WATER_TEMPLE_BOSS_KEY: Bool = 0x79da_f80a,
    HAS_SHADOW_TEMPLE_BOSS_KEY: Bool = 0xc33c_66cf,
    HAS_SPIRIT_TEMPLE_BOSS_KEY: Bool = 0x1984_c03f,
    /// The small keys Link holds for each place that has them
    /// ([`crate::small_keys`]).
    WELL_KEYS: Int = 0x7dd7_9d10,
    FOREST_TEMPLE_KEYS: Int = 0x9023_7092,
    FIRE_TEMPLE_KEYS: Int = 0x1df1_1487,
    WATER_TEMPLE_KEYS: Int = 0x877b_dcee,
    SHADOW_TEMPLE_KEYS: Int = 0x5edd_a9e3,
    SPIRIT_TEMPLE_KEYS: Int = 0x79ee_ec8e,
    TRAINING_GROUND_KEYS: Int = 0xea97_86f5,
    GANONS_CASTLE_KEYS: Int = 0xfbfd_2910,
    FORTRESS_KEYS: Int = 0x3a28_b6a4,
    /// The small keys he has found there, used or not.
    WELL_KEYS_FOUND: Int = 0x085d_f1c9,
    FOREST_TEMPLE_KEYS_FOUND: Int = 0x8e3c_aa01,
    FIRE_TEMPLE_KEYS_FOUND: Int = 0x8b3e_a4e5,
    WATER_TEMPLE_KEYS_FOUND: Int = 0xdb94_bf89,
    SHADOW_TEMPLE_KEYS_FOUND: Int = 0x134b_e288,
    SPIRIT_TEMPLE_KEYS_FOUND: Int = 0xe250_88aa,
    TRAINING_GROUND_KEYS_FOUND: Int = 0xb6e1_50c9,
    GANONS_CASTLE_KEYS_FOUND: Int = 0x1f25_1941,
    FORTRESS_KEYS_FOUND: Int = 0x138e_10b3,

    /// Link is a child.
    CHILDHOOD: Bool = 0xcea2_20d3,
    /// A map is loading.
    LOADING: Bool = 0xef2b_60c2,
    /// The map Link is in.
    MAP: String64 = 0x1d61_89da,
    /// The dungeon room Link is in, -1 outside any.
    DUNGEON_ROOM: Int = 0x9b52_9f63,
    /// The map change the game has reserved: the map, the arrival point and
    /// the arrival event. The map change flow writes them and empties them
    /// once used.
    NEXT_MAP: String64 = 0xee27_bf71,
    NEXT_SPOT: String64 = 0x0b57_0ab2,
    NEXT_EVENT: String64 = 0xa242_ccc2,
    /// What starts the arrival event: the arrival point again, or empty where
    /// the event starts by itself. A redirect writes a named one with the
    /// others, or the arrival hangs.
    NEXT_STARTER: String64 = 0x3ad1_fd51,
    /// The scene that shows an adult's map played.
    ADULT_MAP: Bool = 0xc1b2_9b0a,
    /// Hides the game's minimap. An area sets it when its exit is skipped (a
    /// teleport).
    NO_MINIMAP: Bool = 0x9a4d_d779,

    /// The song the songbook's cursor is on, 13 for none.
    HOVERED_SONG: Int = 0x8566_048e,
    /// The melody the Scarecrow learned: pitches
    /// ([`Note::from_pitch`](crate::ui::songs::Note::from_pitch)), 0 past its
    /// end, all 0 with none.
    SCARECROW_MELODY: UIntArray = 0xcc53_5536,
    /// The take the Scarecrow recorded, which the "You played" card and Pierre
    /// replay: the pad's notes and the frames between (`main` `0x3296840`
    /// writes it, `0x11344e0` reads it). Without it the card's staff stays
    /// blank.
    SCARECROW_TAKE: Binary = 0x3339_df55,

    /// The Goron City pot's prize is taken: its own update sets it.
    POT_PRIZE_TAKEN: Bool = 0x1d17_93e9,
    /// The scene that drops the pot's prize has played.
    POT_PRIZE_DROPPED: Bool = 0xf66c_eb94,
    /// Ganon's quest is past its last step: complete. It has no name of its
    /// own.
    GANON_BEATEN: BoolExp = 0xb183_1cc8,

    // The rest only the host reads.

    /// Link's deaths. It counts the moment his hearts run out, and a fairy's
    /// save doesn't count.
    DEATHS: Int64 = 0xd30c_8e29,
    /// The time played, in seconds.
    PLAY_TIME: UInt = 0xe573_f564,
    /// The screen the game shows: play, a menu, the ocarina, the title, a load
    /// or Game Over.
    SCREEN: Enum = 0x578d_41e1,
    /// The reticle on screen.
    RETICLE: Enum = 0x3e89_ea29,
    /// The way Link faces, in radians.
    YAW: Float = 0x1ea9_3bd8,
    /// How heavy a thing Link can lift, or grab to push.
    LIFT_GRADE: Enum = 0x5997_9321,
    /// The price of the goods under the shop cursor, set as it moves onto
    /// them.
    SHOP_PRICE: Int = 0xf036_3f80,

    /// The sword Link has out and the shield he carries, by actor name, and
    /// the other age's.
    SWORD: String64 = 0xa95a_3521,
    SHIELD: String64 = 0xee46_3235,
    OTHER_SWORD: String64 = 0xa1f7_ee2b,
    OTHER_SHIELD: String64 = 0x2342_b619,
    /// Hits the Giant's Knife has left.
    KNIFE_HITS: Int = 0xbdf6_72c2,
    /// The tunic Link wears, by its armor's name.
    TUNIC: String64 = 0x008d_7f0c,
    /// The last pair of boots Link put on from the menu, by its armor's name,
    /// empty before the first. It stays when they come off.
    BOOTS: String64 = 0xd107_a85d,
    /// Link wears a pair from the menu, the Iron or the Hover Boots alike.
    /// Found by putting them on (2026-11-17, both pairs 2026-12-23).
    BOOTS_ON: Bool = 0xa671_9419,
    /// The mask Link wears.
    MASK: String64 = 0x59d9_c7b3,
    /// The ocarina Link plays.
    OCARINA: String64 = 0xb72c_d3fc,
    /// The item on ZR at each age, by the menu's names. The child's never
    /// shows in the adult's (2026-12-02).
    ZR_CHILD: Enum = 0xa002_9837,
    ZR_ADULT: Enum = 0xbc32_ce24,

    /// Whether each chest is opened: a member per chest, named by its
    /// placement hash in decimal.
    OPENED_CHESTS: Struct = 0xce0c_4dfe,
    /// The pouch's counts: a member per item, naming a Struct of its saved
    /// count. The game's pouch count reads it, and the hook asks that count
    /// whether Link holds each level of a line. An item with none reads as
    /// never held, so every Bombchu Bag chest gave the Small.
    POUCH_COUNTS: Struct = 0x3da0_94e3,
    /// The saved ammo caps: a member per pouch slot (a row's
    /// `MaxNumGameData`). A bag's get sets its slot's cap there, then names the
    /// bag in the slot. A slot with no member gets neither, so Link holds none
    /// of its ammo and a chest of it gives a Red Rupee.
    POUCH_CAPS: Struct = 0xf80f_8077,

    /// The Deku Tree's room A is cleared, and room E's graph set its own. Its
    /// map reads both, and room E's wins.
    DEKU_TREE_ROOM_A_CLEARED: Bool = 0xa356_fb4c,
    DEKU_TREE_ROOM_E: Bool = 0xc0cd_8da8,
    /// The Forest Temple's two twisted corridors. The first twists the east
    /// one while it's set, the second the west one while it isn't.
    FOREST_TEMPLE_CORRIDOR_ONE: Bool = 0x98c5_e49d,
    FOREST_TEMPLE_CORRIDOR_TWO: Bool = 0x8f83_a5b8,
    /// The Fire Temple's dropped pillar (room 10).
    FIRE_TEMPLE_PILLAR: Bool = 0xedb9_6a4c,
    /// The Fire Temple's pillar before the boss door, fallen: a flag its graph
    /// makes for itself.
    FIRE_TEMPLE_BOSS_PILLAR: Bool = 0xa82c_c7a2,
    /// The Water Temple's water level: 0 to 2 for the map's L1 to L3.
    WATER_TEMPLE_LEVEL: Int = 0xbeb0_9982,
    /// Set by the Water Temple's Stinger Block Room (room 14) floor switch.
    WATER_TEMPLE_STINGER_ROOM: Bool = 0xde97_1aa8,
    /// The Spirit Temple's hanging floor is lowered (room 31).
    SPIRIT_TEMPLE_LIFT: Bool = 0x6fdf_77b4,
    /// The Shadow Temple's scene 0015 played.
    SHADOW_TEMPLE_SCENE: Bool = 0xe923_5fd3,
    /// The Bottom of the Well's room 1.
    WELL_ROOM: Bool = 0x5d3e_db04,
}

ours! {
    /// The Bombchu Bag Link holds, in a seed with Bombchu Bags.
    BOMBCHU_BAG: String64 = "CurrentExpansionActor_" "Bombchu",

    /// Each supply's own Bool, set while it's the one Link is lowest on
    /// ([`crate::low`]).
    LOW_BOMBCHUS: Bool = "IsGet.Lo0",
    LOW_BOMBS: Bool = "IsGet.Lo1",
    LOW_ARROWS: Bool = "IsGet.Lo2",
    LOW_SEEDS: Bool = "IsGet.Lo3",
    LOW_MAGIC: Bool = "IsGet.Lo4",
    LOW_HEARTS: Bool = "IsGet.Lo5",
    LOW_NUTS: Bool = "IsGet.Lo6",
    LOW_STICKS: Bool = "IsGet.Lo7",
    /// A packed [`Rule`](crate::low::Rule), in a randomized seed. Without it
    /// the hook leaves the supplies' Bools alone.
    LOW_RULE: Int = "Rando_LowRule",

    /// The map change loading now, copied from the game's reserved one.
    PENDING_MAP: String64 = "Rando_Rescue_PendingBanc",
    PENDING_SPOT: String64 = "Rando_Rescue_PendingStartPos",
    PENDING_EVENT: String64 = "Rando_Rescue_PendingBootEvent",
    /// The last one whose arrival event started.
    LAST_MAP: String64 = "Rando_Rescue_LastBanc",
    LAST_SPOT: String64 = "Rando_Rescue_LastStartPos",
    LAST_EVENT: String64 = "Rando_Rescue_LastBootEvent",
    /// The last rescue's stuck arrival.
    FAILED_MAP: String64 = "Rando_Rescue_FailedBanc",
    FAILED_SPOT: String64 = "Rando_Rescue_FailedStartPos",
    /// Where a rescue sends each age when the last good arrival won't do.
    CHILD_START_MAP: String64 = "Rando_Rescue_ChildStartBanc",
    CHILD_START_SPOT: String64 = "Rando_Rescue_ChildStartPos",
    CHILD_START_EVENT: String64 = "Rando_Rescue_ChildStartBootEvent",
    ADULT_START_MAP: String64 = "Rando_Rescue_AdultStartBanc",
    ADULT_START_SPOT: String64 = "Rando_Rescue_AdultStartPos",
    ADULT_START_EVENT: String64 = "Rando_Rescue_AdultStartBootEvent",
    /// The rescues in this file.
    RESCUES: Int = "Rando_Rescue_Count",
    /// Link was a child at the last rescue.
    RESCUED_CHILD: Bool = "Rando_Rescue_Child",

    /// A dealt fairy is touched and hasn't given.
    FAIRY_DUE: BoolExp = "Rando_FairyDue",
    /// The goal for Ganon's Boss Key is met.
    GANONS_BOSS_KEY_DUE: BoolExp = "Rando_GanonBossKeyGoal",
    /// Triforce Hunt's goal is met and Ganon's quest isn't complete.
    TRIFORCE_DUE: BoolExp = "Rando_TriforceGoal",
    /// How many Triforce pieces Link holds: each adds one.
    TRIFORCE_PIECES: Int = "Rando_TriforcePieces",
    /// How many dogs Link has found, for Dog Hunt's counter.
    DOGS_FOUND: Int = "Rando_DogsFound",
    /// How many Heart Pieces and Heart Containers Link has got, for their
    /// counters. The game counts pieces up to a heart, and no containers.
    HEART_PIECES: Int = "Rando_HeartPieces",
    HEART_CONTAINERS: Int = "Rando_HeartContainers",
    /// The towns' Christmas lights are off, in a seed that hangs them. Named
    /// for off, so a file from before they were hung shows them.
    LIGHTS_OFF: Bool = "Rando_Lights_Off",
    /// The feather Link chose in the menu, beside the ones he had then
    /// ([`FeatherWorn`](crate::FeatherWorn)), in a seed that shuffles jumping.
    FEATHER_WORN: Int = "Rando_FeatherWorn",
    /// This file has seen the card about Warp (N64).
    WARP_CARD_SHOWN: Bool = "Rando_StartCard_Shown",

    /// The Randomizer page's order: the key, whether it runs down, and the
    /// maps Link last entered, newest first, each its name's `fnv`.
    SORT_KEY: Int = "Znx.SortKey",
    SORT_DOWN: Bool = "Znx.SortDown",
    RECENT_MAPS: UInt64Array = "Znx.Recent",
    /// Whether its check view hides done checks.
    HIDE_DONE: Bool = "Znx.HideDone",

    /// Unsaved: the spot the known poll looks at next.
    KNOWN_NEXT: Int = "Rando_KnownNext",
    /// Where each run of unsaved entries starts: [`Spot::key`](crate::Spot::key)'s,
    /// [`Cursor::key`](crate::Cursor::key)'s,
    /// [`landing::key`](crate::landing::key)'s, and
    /// [`dream::pouched`](crate::dream::pouched)'s,
    /// [`dream::owned`](crate::dream::owned)'s and
    /// [`Counted::key`](crate::counted::Counted::key)'s.
    SPOTS: UInt64 = "Rando_Spot",
    CURSORS: UInt64 = "Rando_Cursor",
    LANDINGS: String64 = "Rando_Landing",
    DREAM_PICKUPS: String64 = "Rando_DreamPickup",
    DREAM_OWNED: String64 = "Rando_DreamOwned",
    COUNTED: UInt64 = "Rando_SoulCount",
}

#[cfg(not(target_os = "none"))]
impl<K> Saved<K> {
    /// The name a seed adds one of [`OURS`] by.
    ///
    /// # Panics
    /// On one of the game's.
    pub fn name(self) -> &'static str {
        let ours = OURS.iter().find(|(row, _)| row.id == self.0);
        ours.unwrap_or_else(|| panic!("{self:?} isn't ours")).1
    }
}

/// The 32-bit murmur3 of `name`, seed 0, which the game knows an entry by.
const fn murmur3(name: &[u8]) -> u32 {
    let (mut h, mut word, mut i) = (0u32, 0u32, 0);
    while i < name.len() {
        word |= (name[i] as u32) << (i % 4 * 8);
        i += 1;
        if i % 4 == 0 || i == name.len() {
            word = word.wrapping_mul(0xcc9e_2d51).rotate_left(15);
            h ^= word.wrapping_mul(0x1b87_3593);
            word = 0;
        }
        if i % 4 == 0 {
            h = h.rotate_left(13).wrapping_mul(5).wrapping_add(0xe654_6b64);
        }
    }
    h ^= name.len() as u32;
    h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn an_id_is_a_number_and_no_more() {
        assert_eq!(size_of::<Saved<UInt64Array>>(), size_of::<u32>());
    }

    #[test]
    fn no_id_is_listed_twice() {
        let rows = GAMES.iter().chain(OURS.iter().map(|(row, _)| row));
        let mut seen = HashMap::new();
        for row in rows {
            let twin = seen.insert(row.id, row.row);
            assert_eq!(twin, None, "{} has the same id", row.row);
        }
    }

    #[test]
    fn a_row_of_ours_gives_its_name() {
        assert_eq!(LOW_RULE.name(), "Rando_LowRule");
    }

    #[test]
    #[should_panic = "isn't ours"]
    fn one_of_the_games_has_no_name_to_give() {
        RUPEES.name();
    }
}
