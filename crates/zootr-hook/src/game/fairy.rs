//! A Fairy a check gives heals Link. At full health it goes in an empty
//! bottle, and does nothing without one. A fairy that's no check of the
//! seed stays the game's.
//!
//! The game's pouch add heals for a Fairy by itself, but not during a get
//! event (a chest, a gift, a stand-in), where the event's own heal passes
//! fairies over.

use core::sync::atomic::Ordering::Relaxed;

use super::{dev, gamedata, name, pickup, shared};
use crate::build::{FillBottle, Fixed};
use crate::fairies::{FAIRY, is_fairy};
use crate::layout::At;
use crate::layout::pouch::Pouch;
use crate::saved::{HEARTS, MAX_HEARTS};
use crate::{OFFSETS, Spot, Table, fnv};

/// The pouch's category of what heals, and what a bottle calls a Fairy.
const CURE: u32 = 8;
static BOTTLED: u32 = 9;

/// Link takes the pickup whose pouch content is `pouched`, `spot`'s if it's
/// one of the seed's: note a fairy the seed didn't give, for [`given`]. One
/// a check keeps has a spot that marks nothing known.
///
/// # Safety
/// `pouched` is a live pickup's pouch content.
pub(super) unsafe fn taken(main: usize, pouched: usize, spot: Option<Spot>) {
    let fairy = unsafe { pickup(pouched) }.is_some_and(|(_, name)| is_fairy(name));
    let wild = fairy && spot.is_none_or(|s| s.known != 0);
    shared(main).wild_fairy.store(u16::from(wild), Relaxed);
}

/// Link's next frame: a take that ran no pouch add leaves no note behind
/// for the next check's Fairy.
pub(super) fn forget(main: usize) {
    shared(main).wild_fairy.store(0, Relaxed);
}

/// The pouch add takes `added`, of pouch category `category`, `during` a
/// get event or not.
///
/// # Safety
/// The arguments are the add's, and the table's offsets this build's.
pub(super) unsafe fn given(
    main: usize,
    table: &Table,
    pouch: At<Pouch>,
    added: *const *const u8,
    category: u32,
    during: bool,
) {
    if category != CURE || shared(main).wild_fairy.swap(0, Relaxed) != 0 {
        return;
    }
    let f = &OFFSETS.funcs;
    let mut item = Fixed::new();
    unsafe {
        let item = item.fill(|to| f.item_of.of(main)(to, added, 0));
        if name(item).is_none_or(|n| fnv(n) != FAIRY) {
            return;
        }
        let Some(gd) = dev::single(main, table.offsets.gamedata) else {
            return;
        };
        let meter = |id| gamedata::get_int(gd, id);
        if meter(HEARTS) >= meter(MAX_HEARTS) {
            f.fill_bottle.of(main)(&mut FillBottle::with(&BOTTLED));
        } else if during {
            f.cure.of(main)(pouch, &item, 1);
        }
    }
}
