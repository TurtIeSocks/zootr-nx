//! One-Hit KO: once Link loses any life, he loses the rest, whatever took
//! it. The game's own death follows, so a bottled fairy still saves him.

use core::sync::atomic::Ordering::Relaxed;

use super::dev::player;
use super::shared;
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::saved::HEARTS;
use crate::switches::{LIFE, hurt, meter};
use crate::{ONE_HIT_KO, Table};

/// A map is loading: the life he lands with is no loss.
pub(super) fn forget(main: usize) {
    shared(main).life.store(0, Relaxed);
}

/// On Link's update, with the setting on.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn watch(main: usize, table: &Table, actor: At<Actor>) {
    if table.flags & ONE_HIT_KO == 0 {
        return;
    }
    let Some(owner) = (unsafe { player(main, table.offsets, actor) }) else {
        return;
    };
    let Some(life) = (unsafe { meter(owner, LIFE, HEARTS) }) else {
        return;
    };
    let life = life as *mut i32;
    let now = unsafe { *life }.max(0) as u16;
    if hurt(shared(main).life.swap(now, Relaxed), now) {
        unsafe { *life = 0 };
    }
}
