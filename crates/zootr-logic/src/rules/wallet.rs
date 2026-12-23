//! The wallet a price needs.

use anyhow::Result;

use super::Need;
use crate::known::{ItemName, item, ours};
use crate::prices::CAPS;
use crate::progressive::Lines;

/// Each wallet, lowest first, with what it holds.
const WALLETS: [(&ItemName, i32); 3] = [
    (ours::name::KOKIRI_WALLET, CAPS[0]),
    (item::WALLET_MEDIUM, CAPS[1]),
    (item::WALLET_LARGE, CAPS[2]),
];

/// The wallet a price needs ([`WALLETS`]), asked as its item in `lines`.
/// Unless `kokiri` (the Kokiri Wallet shuffled), a new game holds the
/// Kokiri Wallet.
pub(super) fn wallet(price: i32, progressive: bool, kokiri: bool, lines: Lines) -> Result<Need> {
    let Some(&(wallet, cap)) = WALLETS.iter().find(|&&(_, cap)| price <= cap) else {
        // Past the Giant's Wallet: no wallet holds it.
        return Ok(Need::Never);
    };
    if price <= 0 || (!kokiri && cap == WALLETS[0].1) {
        return Ok(Need::Always);
    }
    super::item(wallet.get(), progressive, lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dear_prices_need_a_wallet() {
        needs_names!();
        let lines = Lines::default();
        let wallet = |price, progressive| wallet(price, progressive, false, lines).unwrap();
        assert_eq!(wallet(200, true), Need::Always);
        assert_eq!(need(&wallet(201, true)), (2, 1));
        assert_eq!(need(&wallet(500, false)), (2, 1));
        assert_eq!(need(&wallet(501, true)), (2, 2));
        assert_eq!(need(&wallet(501, false)), (1, 1));
        assert_eq!(wallet(1001, true), Need::Never);
    }

    /// An `Items` need's actor count and count.
    fn need(n: &Need) -> (usize, u32) {
        match n {
            Need::Items { actors, count } => (actors.len(), *count),
            _ => (0, 0),
        }
    }

    #[test]
    fn with_the_kokiri_wallet_shuffled_any_price_needs_a_wallet() {
        needs_names!();
        let lines = Lines {
            kokiri_wallet: true,
            ..Lines::default()
        };
        let wallet = |price, progressive| wallet(price, progressive, true, lines).unwrap();
        assert_eq!(wallet(0, true), Need::Always);
        assert_eq!(need(&wallet(5, true)), (3, 1));
        assert_eq!(need(&wallet(200, false)), (3, 1));
        assert_eq!(need(&wallet(201, true)), (3, 2));
        assert_eq!(need(&wallet(201, false)), (2, 1));
        assert_eq!(need(&wallet(501, true)), (3, 3));
        assert_eq!(need(&wallet(501, false)), (1, 1));
    }
}
