//! Roc's Feather: with jumping shuffled ([`crate::SHUFFLED_JUMP`]), X
//! doesn't jump while Link is in play until he owns the feather. Out of
//! play (an event, a text box, the ocarina) X reaches the game as ever.

use super::chests::progression_owned;
use super::dev;
use crate::ui::Buttons;
use crate::{SHUFFLED_JUMP, Table};

const FEATHER: &[u8] = b"Item_Rando_RocsFeather\0";

/// What the controller filter drops for the jump shuffle: X while Link is
/// in play without the feather, nothing otherwise, or while the game
/// isn't up to say. The feather is the Stone of Agony's copy, a key item
/// with no stock, so owning it is its `IsGet` flag.
///
/// # Safety
/// The table's offsets are this build's.
#[inline(never)]
#[unsafe(link_section = ".far3")]
pub(super) unsafe fn grounded(main: usize, table: &Table) -> Buttons {
    let o = table.offsets;
    let jumpless = table.flags & SHUFFLED_JUMP != 0
        && unsafe { dev::playing(main, o) } == Some(false)
        && unsafe { progression_owned(main, o) }.is_some_and(|owns| !owns(FEATHER));
    if jumpless { Buttons::X } else { Buttons(0) }
}
