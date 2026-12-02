//! Roc's Feather: with jumping shuffled ([`crate::SHUFFLED_JUMP`]), Link
//! doesn't jump while in play until he owns the feather. The game's own
//! jump check says no, after it maps the buttons, so its Swap Jump
//! Controls option and any key bound to the jump are refused alike. Side
//! hops, backflips, the jump attack and a vine's hop have checks of their
//! own and stay. Out of play (an event) the check answers as ever.

use super::chests::progression_owned;
use super::{dev, table};
use crate::SHUFFLED_JUMP;

const FEATHER: &[u8] = b"Item_Rando_RocsFeather\0";

/// Called with the game's answer to "may Link jump now?" (1 yes, 0 no)
/// and Link: no while the seed shuffles jumping and Link is in play
/// without the feather, else the game's answer. The feather is the Stone
/// of Agony's copy, a key item with no stock, so owning it is its `IsGet`
/// flag. A game not up to say keeps its answer.
///
/// # Safety
/// Only the game calls this, from the hooked jump check's entry.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".far4")]
unsafe extern "C" fn jump_check(answer: u64, _player: usize) -> u64 {
    if answer & 1 == 0 {
        return answer;
    }
    let Some((main, table)) = table() else {
        return answer;
    };
    let o = table.offsets;
    let jumpless = table.flags & SHUFFLED_JUMP != 0
        && unsafe { dev::playing(main, o) } == Some(false)
        && unsafe { progression_owned(main, o) }.is_some_and(|owns| !owns(FEATHER));
    if jumpless { 0 } else { answer }
}
