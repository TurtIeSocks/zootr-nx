//! Full Wallets ([`crate::FULL_WALLETS`]): each wallet arrives full. The
//! game's own fill on get (`IsItemStockMaxIfGet`) fills a bag's ammo but
//! not rupees, which no pouch stock holds.

use super::{dev, refill};
use crate::Table;
use crate::switches::{RUPEE, top_up, wallet_cap};

/// After the pouch adds `added`: if it's a wallet, fill Link's rupees to
/// what it holds.
///
/// # Safety
/// The table's offsets are this build's.
#[inline(never)]
#[unsafe(link_section = ".far5")]
pub(super) unsafe fn fill(main: usize, table: &Table, added: Option<&[u8]>) {
    let cap = added.map_or(0, wallet_cap);
    if table.flags & crate::FULL_WALLETS == 0 || cap == 0 {
        return;
    }
    let Some(gd) = (unsafe { dev::single(main, table.offsets.gamedata) }) else {
        return;
    };
    let now = unsafe { refill::get_int(gd, RUPEE) };
    if let Some(full) = now.and_then(|n| top_up(n, cap)) {
        unsafe { refill::set_int(gd, RUPEE, full) };
    }
}
