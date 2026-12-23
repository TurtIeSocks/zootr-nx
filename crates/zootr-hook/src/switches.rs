//! The dev switches: refills the app turns on in a word beside the mailbox,
//! which the hook keeps topped up on Link's update. See
//! `docs/superpowers/specs/2026-11-13-dev-switches-design.md`.

use crate::layout::At;
use crate::layout::actor::{Gauge, Player};
use core::sync::atomic::{AtomicU32, Ordering};

use crate::{LIST, Shared};

/// Where the switches word sits in `main`.
pub const SWITCHES: u32 = LIST + core::mem::offset_of!(Shared, switches) as u32;

/// The switches word's bits.
pub const HEALTH: u32 = 1;
pub const MAGIC: u32 = 2;
pub const RESOURCES: u32 = 4;
/// Not held: Link's hearts drop to zero on his next update, as a last hit
/// would, and the hook clears the bit.
pub const KILL: u32 = 8;
/// Held in any seed, not only a dev one: the game's minimap stays hidden,
/// for the app's own minimap. Turning it off doesn't show it again: the
/// app writes the game's flag back itself.
pub const HIDE_MINIMAP: u32 = 16;
/// GameData's bool that hides the game's minimap. An area sets it when
/// its exit is skipped (a teleport).
pub const NO_MINIMAP: u32 = 0x9a4d_d779;

/// Link's hearts, in quarters, and where his player object keeps them: a
/// ref the player points at, MaxLife's after it.
pub const HEARTS: u32 = 0x31ab_5580;
pub const LIFE: Meter = Meter {
    via: Some(Player::LIFE.at()),
    value: Gauge::VALUE.at(),
    hash: Gauge::HASH.at(),
};

/// Where a value's cap comes from: another Int, or the bag a
/// `CurrentExpansionActor_*` String64 names and each size's cap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cap {
    Int(u32),
    Bag(u32, [i32; 3]),
    /// A fixed number.
    Fixed(i32),
    /// Bombchus: the bomb bag's, [`FREE_BOMBCHUS_CAP`] in a seed that
    /// frees them, or the Bombchu Bag's in a seed that has them.
    Bombchus,
}

/// What a seed with free bombchus caps them at.
pub const FREE_BOMBCHUS_CAP: i32 = 40;

impl Cap {
    /// This cap in a seed with the table's `flags`: only bombchus change.
    pub fn in_seed(self, flags: u32) -> Self {
        match self {
            Self::Bombchus if flags & crate::FREE_BOMBCHUS != 0 => Self::Fixed(FREE_BOMBCHUS_CAP),
            Self::Bombchus if flags & crate::BOMBCHU_BAG != 0 => Self::Bag(BOMBCHU_SLOT, BOMBS),
            Self::Bombchus => Self::Bag(BOMB_BAG, BOMBS),
            cap => cap,
        }
    }
}

/// The bomb bag's expansion value, which bombs and bombchus share.
const BOMB_BAG: u32 = 0xa835_e3b0;
/// The saved expansion actors for Deku Sticks and Deku Nuts.
pub(crate) const STICK_BAG_SLOT: u32 = 0x2808_ee1c;
pub(crate) const NUT_BAG_SLOT: u32 = 0x0da3_a7a7;
/// The saved expansion actors for Deku Seeds and arrows.
pub(crate) const BULLET_BAG_SLOT: u32 = 0xd732_dd7f;
pub(crate) const QUIVER_SLOT: u32 = 0xb629_4119;
/// The Bools set once Link owns the Slingshot and the Bow.
pub(crate) const HAS_SLINGSHOT: u32 = 0x0ec2_2ee1;
pub(crate) const HAS_BOW: u32 = 0x69ec_28be;
/// The Bool set once Link has ever held a Bombchu, which the game's own
/// Bombchu drops wait for.
pub(crate) const HAS_BOMBCHU: u32 = 0x5ab4_9c8e;
/// The saved Bombchu slot entry (the current expansion actor for Bombchus),
/// which a seed with Bombchu Bags adds.
pub const BOMBCHU_SLOT: u32 = 0x9b12_34e0;

/// A GameData Int a switch holds at its cap. Link keeps his own meters
/// and copies them to GameData every frame, so those are held at the
/// `meter` instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refill {
    pub switch: u32,
    pub value: u32,
    pub cap: Cap,
    pub meter: Option<Meter>,
}

/// Where Link's player object keeps a meter: through the pointer at `via`,
/// if any, the value at `value`, and its GameData name hash at `hash`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    pub via: Option<usize>,
    pub value: usize,
    pub hash: usize,
}

const STICKS: [i32; 3] = [10, 20, 30];
const NUTS: [i32; 3] = [20, 30, 40];
const SEEDS: [i32; 3] = [30, 40, 50];
const ARROWS: [i32; 3] = [30, 40, 50];
/// What each bomb bag holds, which a Bombchu Bag of its size does too.
pub const BOMBS: [i32; 3] = [20, 30, 40];
/// What each wallet holds, Link's rupees, and the wallet's expansion
/// value, which caps them.
pub(crate) const RUPEES: [i32; 3] = [200, 500, 1000];
pub(crate) const RUPEE: u32 = 0xa779_21d7;
pub(crate) const WALLET_SLOT: u32 = 0x3e42_affa;

const fn bag(value: u32, kind: u32, caps: [i32; 3]) -> Refill {
    Refill {
        switch: RESOURCES,
        value,
        cap: Cap::Bag(kind, caps),
        meter: None,
    }
}

/// `PlayerStatus.MPMax`, the magic meter's size: 0 until Link has one.
pub const MP_MAX: u32 = 0x12d6_3a97;

/// Link's rupees' place in [`REFILLS`].
pub const WALLET: usize = 8;

/// Every refill, by name hash.
pub const REFILLS: [Refill; 9] = [
    // PlayerStatus.Life to PlayerStatus.MaxLife, in quarter hearts.
    Refill {
        switch: HEALTH,
        value: HEARTS,
        cap: Cap::Int(0xfbe0_1da1),
        meter: Some(LIFE),
    },
    // PlayerStatus.MP to PlayerStatus.MPMax.
    Refill {
        switch: MAGIC,
        value: 0x76b1_8200,
        cap: Cap::Int(MP_MAX),
        // In the player itself.
        meter: Some(Meter {
            via: None,
            value: Player::MAGIC.at(),
            hash: Player::MAGIC_HASH.at(),
        }),
    },
    // Each PouchData.<item>.StockNum to its CurrentExpansionActor_<kind>.
    bag(0xb949_4411, STICK_BAG_SLOT, STICKS),
    bag(0xf30d_9f54, NUT_BAG_SLOT, NUTS),
    bag(0x5fad_f7fc, BULLET_BAG_SLOT, SEEDS),
    bag(0x518e_c74b, QUIVER_SLOT, ARROWS),
    bag(0xdb1b_cd4f, BOMB_BAG, BOMBS),
    // Bombchus have no bag of their own.
    Refill {
        switch: RESOURCES,
        value: 0xdf7c_517a,
        cap: Cap::Bombchus,
        meter: None,
    },
    // Link's rupees to the wallet's expansion value.
    bag(RUPEE, WALLET_SLOT, RUPEES),
];

/// Where Link's player object `owner` keeps the meter `m`, if the name hash
/// it keeps beside it is `hash`.
///
/// # Safety
///
/// `owner` must be Link's player object, or memory laid out like one.
pub unsafe fn meter(owner: At<Player>, m: Meter, hash: u32) -> Option<usize> {
    let base = match m.via {
        Some(off) => unsafe { *((owner.0 + off) as *const usize) },
        None => owner.0,
    };
    let named = base != 0 && unsafe { *((base + m.hash) as *const u32) } == hash;
    named.then_some(base + m.value)
}

/// Clears [`KILL`] in `word`: whether it was set.
pub fn take_kill(word: &AtomicU32) -> bool {
    word.fetch_and(!KILL, Ordering::Relaxed) & KILL != 0
}

/// Whether Link, at `now` after `last`, lost life and still has some. A
/// `last` of 0 is none to compare: his first update on a map, or dead.
pub fn hurt(last: u16, now: u16) -> bool {
    now != 0 && now < last
}

/// The refills of the switches `word` turns on.
pub fn held(word: u32) -> impl Iterator<Item = &'static Refill> {
    REFILLS.iter().filter(move |r| word & r.switch != 0)
}

/// What to write to hold `value` at `cap`: the cap, when the value is below
/// it.
pub fn top_up(value: i32, cap: i32) -> Option<i32> {
    (value < cap).then_some(cap)
}

/// The cap of the bag `text` names, by its size, or 0 for none. The text
/// ends at its first NUL, since clearing a string leaves the rest.
#[inline(always)]
pub fn bag_cap(text: &[u8], caps: [i32; 3]) -> i32 {
    let name = text.split(|&b| b == 0).next().unwrap_or_default();
    let names = |size: &[u8]| name.windows(size.len()).any(|w| w == size);
    // One at a time: a table of the sizes would hold pointers, which the
    // hook can't relocate.
    let [small, medium, large] = caps;
    if names(b"Small") {
        small
    } else if names(b"Medium") {
        medium
    } else if names(b"Large") {
        large
    } else {
        0
    }
}

/// What the wallet `name` holds, which Full Wallets fills on its add, or
/// 0 for anything else. The Kokiri Wallet's copy has no size: the
/// smallest. The add runs before the game names the new wallet in
/// [`WALLET_SLOT`], so the cap comes from the name added.
pub fn wallet_cap(name: &[u8]) -> i32 {
    if !name.windows(6).any(|w| w == b"Wallet") {
        return 0;
    }
    match bag_cap(name, RUPEES) {
        0 => RUPEES[0],
        cap => cap,
    }
}

/// GameData's tables: one per type, `TABLE` bytes apart from the
/// manager's `+8`. See `docs/research/live-flags.md`.
pub const TABLE: usize = 0x60;
/// A table's entry count, entries, `(hash, index)` map and map size.
pub const COUNT: usize = 0x08;
pub const ENTRIES: usize = 0x10;
pub const MAP: usize = 0x18;
pub const MAP_SIZE: usize = 0x24;
/// The Int table: its slot, entry stride, and where an entry keeps its
/// current value, the saved copy right after.
pub const INT: (usize, usize, usize) = (2, 0x28, 0x1c);
/// The UIntArray table, the same way, to its current `(u64 length,
/// pointer)`, the values 4 bytes each.
pub const UINT_ARRAY: (usize, usize, usize) = (21, 0x40, 0x20);
/// The Binary table, the same way, to its current `(capacity, pointer,
/// size)`, the saved copy's the 0x18 after.
pub const BINARY: (usize, usize, usize) = (18, 0x48, 0x18);
/// The UInt64Array table, the same way, the values 8 bytes each.
pub const UINT64_ARRAY: (usize, usize, usize) = (25, 0x48, 0x28);
/// The String64 table, the same way, to its current text.
pub const STRING64: (usize, usize, usize) = (16, 0x108, 0x74);
/// A String64's size, its NUL included.
pub const STRING64_SIZE: usize = 64;

/// The index `map` gives `hash`, if it is one of the table's `count`.
pub fn index(map: &[[u32; 2]], count: u32, hash: u32) -> Option<usize> {
    let &[_, i] = map.iter().find(|[h, _]| *h == hash)?;
    (i < count).then_some(i as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MAILBOX, Mailbox};

    #[test]
    fn a_value_is_topped_up_only_below_its_cap() {
        assert_eq!(top_up(7, 12), Some(12));
        assert_eq!(top_up(12, 12), None);
        assert_eq!(top_up(15, 12), None);
        // No meter, or no bag: nothing to hold.
        assert_eq!(top_up(0, 0), None);
    }

    #[test]
    fn only_the_switches_on_are_held() {
        let values = |word| held(word).map(|r| r.value).collect::<Vec<_>>();
        assert_eq!(values(0), []);
        assert_eq!(values(HEALTH), [0x31ab_5580]);
        assert_eq!(values(MAGIC), [0x76b1_8200]);
        assert_eq!(values(HEALTH | MAGIC).len(), 2);
        assert_eq!(values(RESOURCES).len(), 7);
        assert_eq!(values(HEALTH | MAGIC | RESOURCES).len(), REFILLS.len());
        assert_eq!(values(KILL), []);
    }

    #[test]
    fn a_kill_is_taken_once_and_leaves_the_switches_on() {
        let word = AtomicU32::new(HEALTH | KILL);
        assert!(take_kill(&word));
        assert!(!take_kill(&word));
        assert_eq!(word.load(Ordering::Relaxed), HEALTH);
    }

    #[test]
    fn bombchus_hold_at_the_bag_unless_the_seed_frees_them() {
        assert_eq!(Cap::Bombchus.in_seed(0), Cap::Bag(BOMB_BAG, BOMBS));
        let free = crate::FREE_BOMBCHUS;
        assert_eq!(Cap::Bombchus.in_seed(free), Cap::Fixed(FREE_BOMBCHUS_CAP));
        assert_eq!(Cap::Int(7).in_seed(free), Cap::Int(7));
        let bags = crate::BOMBCHU_BAG;
        assert_eq!(Cap::Bombchus.in_seed(bags), Cap::Bag(BOMBCHU_SLOT, BOMBS));
    }

    #[test]
    fn a_meter_is_found_only_beside_its_hash() {
        let [life, mp] = [REFILLS[0], REFILLS[1]].map(|r| (r.value, r.meter.unwrap()));
        // A player object: the MP in place, and a pointer to the life ref.
        let mut owner = vec![0u64; 0x4000 / 8];
        let life_ref = [0u32, 0, 9, life.0];
        let base = owner.as_mut_ptr() as usize;
        let put = |off: usize, v: u32| unsafe { *((base + off) as *mut u32) = v };
        put(mp.1.hash, mp.0);
        put(mp.1.value, 40);
        let via = life.1.via.unwrap();
        unsafe { *((base + via) as *mut usize) = life_ref.as_ptr() as usize };
        let read = |m, hash| unsafe { meter(At::new(base), m, hash).map(|at| *(at as *const i32)) };
        assert_eq!(read(life.1, life.0), Some(9));
        assert_eq!(read(mp.1, mp.0), Some(40));
        assert_eq!(read(mp.1, life.0), None, "another value's hash");
        unsafe { *((base + via) as *mut usize) = 0 };
        assert_eq!(read(life.1, life.0), None, "no ref yet");
    }

    #[test]
    fn a_bags_cap_goes_by_its_size() {
        assert_eq!(bag_cap(b"FakeBag_Wallet_Small", RUPEES), 200);
        assert_eq!(bag_cap(b"FakeBag_Wallet_Medium", RUPEES), 500);
        assert_eq!(bag_cap(b"FakeBag_Wallet_Large", RUPEES), 1000);
        assert_eq!(
            bag_cap(
                b"Work/Actor/FakeBag_Quiver_Medium.engine__actor__ActorParam.gyml",
                ARROWS
            ),
            40
        );
        assert_eq!(bag_cap(b"", BOMBS), 0);
        // A cleared string keeps its old text after the NUL.
        assert_eq!(bag_cap(b"\0tem_BombBag_Large\0", BOMBS), 0);
        assert_eq!(bag_cap(b"FakeBag_BombBag_Small\0Large", BOMBS), 20);
    }

    #[test]
    fn only_a_wallet_fills_the_rupees_to_its_own_size() {
        assert_eq!(wallet_cap(b"FakeBag_Wallet_Medium"), 500);
        assert_eq!(wallet_cap(b"FakeBag_Wallet_Large"), 1000);
        assert_eq!(wallet_cap(b"FakeBag_Rando_KokiriWallet"), 200);
        assert_eq!(wallet_cap(b"FakeBag_BombBag_Large"), 0);
        assert_eq!(wallet_cap(b""), 0);
    }

    #[test]
    fn an_index_is_found_by_hash_within_the_count() {
        let map = [[0, 0], [0xaa, 3], [0xbb, 9]];
        assert_eq!(index(&map, 5, 0xaa), Some(3));
        assert_eq!(index(&map, 5, 0xbb), None);
        assert_eq!(index(&map, 5, 0xcc), None);
    }

    #[test]
    fn only_a_loss_he_lives_through_hurts() {
        assert!(hurt(12, 11));
        assert!(!hurt(12, 12));
        assert!(!hurt(11, 12), "a heart picked up");
        assert!(!hurt(1, 0), "already dead");
        assert!(!hurt(0, 12), "a map's first update, or a fairy's rescue");
    }

    #[test]
    fn the_switches_word_follows_the_mailbox() {
        assert_eq!(SWITCHES, MAILBOX + size_of::<Mailbox>() as u32);
        assert_eq!(SWITCHES % 4, 0);
    }
}
