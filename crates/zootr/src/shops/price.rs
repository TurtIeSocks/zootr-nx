//! What a shelf slot costs, what a Great Fairy asks, and the wallet each
//! price needs in logic.

use crate::gifts;
use crate::known::{Name, item, scene};
use crate::rng::Rng;
use anyhow::Result;

use crate::progressive::Lines;
use crate::rules::Need;

/// Each wallet, lowest first, with what it holds: the Kokiri Wallet 200,
/// the Adult's 500 and the Giant's 1,000 (their captions, and 300 rupees
/// given from 0 leave 200 in the Kokiri Wallet).
const WALLETS: [(&Name, i32); 3] = [
    (crate::starter_bags::WALLET, 200),
    (item::WALLET_MEDIUM, 500),
    (item::WALLET_LARGE, 1000),
];

/// A slot's price: steps of 5 from 5 to 300, most of them cheap.
pub fn price(seed: u64, hash: u64) -> i32 {
    let x = Rng::new(seed ^ hash).next_u64();
    let u = (x >> 11) as f64 / (1u64 << 53) as f64;
    (5 * (1 + (60.0 * u * u * u) as i32)).min(300)
}

/// The rupees each Great Fairy asks before her gift, by her scene's flow:
/// its `EventQueryHasRuppe`.
const OFFERINGS: [(&Name, i32); 6] = [
    (scene::FAIRY_FOUNTAIN_POWER, 50),
    (scene::FAIRY_FOUNTAIN_DIN, 25),
    (scene::FAIRY_FOUNTAIN_FRORE, 100),
    (scene::FAIRY_FOUNTAIN_WISDOM, 200),
    (scene::FAIRY_FOUNTAIN_NAYRU, 300),
    (scene::FAIRY_FOUNTAIN_COURAGE, 500),
];

/// The offering the gift with check `hash` asks, if it's a Great Fairy's.
pub fn offering(hash: u64) -> Option<i32> {
    let gift = gifts::GIFTS.iter().find(|g| g.hash() == hash)?;
    let &(_, rupees) = OFFERINGS.iter().find(|(flow, _)| *flow == gift.flow)?;
    Some(rupees)
}

/// The wallet a price needs ([`WALLETS`]), asked as its item in `lines`.
/// Unless `kokiri` (the Kokiri Wallet shuffled), a new game holds the
/// Kokiri Wallet.
pub fn wallet(price: i32, progressive: bool, kokiri: bool, lines: Lines) -> Result<Need> {
    let Some(&(wallet, cap)) = WALLETS.iter().find(|&&(_, cap)| price <= cap) else {
        // Past the Giant's Wallet: no wallet holds it.
        return Ok(Need::Never);
    };
    if price <= 0 || (!kokiri && cap == WALLETS[0].1) {
        return Ok(Need::Always);
    }
    crate::rules::item(wallet.get(), progressive, lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::field;

    #[test]
    fn prices_are_cheap_steps_of_five() {
        let prices: Vec<i32> = (0..2000).map(|h| price(7, h)).collect();
        assert!(prices.iter().all(|p| (5..=300).contains(p) && p % 5 == 0));
        let cheap = prices.iter().filter(|p| **p <= 99).count();
        assert!(cheap > prices.len() * 3 / 5, "{cheap}");
        assert!(prices.iter().any(|p| *p > 200));
        assert_eq!(price(7, 42), price(7, 42));
        assert_ne!(
            (0..20).map(|h| price(7, h)).collect::<Vec<_>>(),
            (0..20).map(|h| price(8, h)).collect::<Vec<_>>()
        );
    }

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

    #[test]
    fn the_dearest_great_fairies_need_a_wallet() {
        let fairy = |flow| gifts::GIFTS.iter().find(|g| g.flow == flow).unwrap().hash();
        assert_eq!(offering(fairy(scene::FAIRY_FOUNTAIN_DIN)), Some(25));
        assert_eq!(offering(fairy(scene::FAIRY_FOUNTAIN_NAYRU)), Some(300));
        assert_eq!(offering(fairy(scene::KOKIRI_0155)), None);
    }

    #[test]
    fn each_offering_is_what_its_fairy_asks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (flow, rupees) in OFFERINGS {
            let f = crate::flows::load(&romfs, flow).unwrap().unwrap();
            let asks = format!("{}(Value={rupees})", field::EVENT_QUERY_HAS_RUPPE);
            let lines = crate::flows::render(&f);
            let all: Vec<_> = lines.lines().filter(|l| l.contains("HasRuppe")).collect();
            assert!(all.len() == 1 && all[0].contains(&asks), "{flow}: {all:?}");
        }
    }
}
