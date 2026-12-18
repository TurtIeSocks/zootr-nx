//! What a shelf slot costs, what a Great Fairy asks, and the wallet each
//! price needs in logic.

use crate::gifts;
use crate::known::{Name, flag, item, scene};
use anyhow::Result;

use crate::progressive::Lines;
use crate::rules::Need;

/// What each wallet holds, lowest first: the Kokiri Wallet 200, the
/// Adult's 500 and the Giant's 1,000 (their captions, and 300 rupees given
/// from 0 leave 200 in the Kokiri Wallet).
pub const CAPS: [i32; 3] = [200, 500, 1000];

/// Each wallet, lowest first, with what it holds.
const WALLETS: [(&Name, i32); 3] = [
    (crate::starter_bags::WALLET, CAPS[0]),
    (item::WALLET_MEDIUM, CAPS[1]),
    (item::WALLET_LARGE, CAPS[2]),
];

/// A Great Fairy's offering: what she asks before her gift.
pub struct Offering {
    /// Her fountain's flow, which asks it (its `EventQueryHasRuppe`) and
    /// takes it (its call to `Pay`).
    pub flow: &'static Name,
    pub rupees: i32,
    /// The Int her lines show it by: its default is the offering.
    pub shown: &'static Name,
}

impl Offering {
    /// Her gift's check.
    pub fn hash(&self) -> u64 {
        (gifts::GIFTS.iter())
            .find(|g| g.flow == self.flow)
            .expect("each Great Fairy gives a gift")
            .hash()
    }
}

/// Each Great Fairy's offering.
pub const OFFERINGS: [Offering; 6] = [
    fairy(scene::FAIRY_FOUNTAIN_POWER, 50, flag::GREAT_FAIRY_PRICE2),
    fairy(scene::FAIRY_FOUNTAIN_DIN, 25, flag::GREAT_FAIRY_PRICE1),
    fairy(scene::FAIRY_FOUNTAIN_FRORE, 100, flag::GREAT_FAIRY_PRICE3),
    fairy(scene::FAIRY_FOUNTAIN_WISDOM, 200, flag::GREAT_FAIRY_PRICE4),
    fairy(scene::FAIRY_FOUNTAIN_NAYRU, 300, flag::GREAT_FAIRY_PRICE5),
    fairy(scene::FAIRY_FOUNTAIN_COURAGE, 500, flag::GREAT_FAIRY_PRICE6),
];

const fn fairy(flow: &'static Name, rupees: i32, shown: &'static Name) -> Offering {
    Offering {
        flow,
        rupees,
        shown,
    }
}

/// Each Great Fairy's check, by hash, and the offering she asks.
pub fn offerings() -> impl Iterator<Item = (u64, i32)> {
    OFFERINGS.iter().map(|o| (o.hash(), o.rupees))
}

/// The offering the gift with check `hash` asks, if it's a Great Fairy's.
pub fn offering(hash: u64) -> Option<i32> {
    offerings()
        .find(|(h, _)| *h == hash)
        .map(|(_, rupees)| rupees)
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
        assert_eq!(offerings().count(), OFFERINGS.len());
    }

    #[test]
    fn each_offering_is_what_its_fairy_asks_and_shows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        for o in &OFFERINGS {
            let f = crate::flows::load(&romfs, o.flow).unwrap().unwrap();
            let asks = format!("{}(Value={})", field::EVENT_QUERY_HAS_RUPPE, o.rupees);
            let lines = crate::flows::render(&f);
            let all: Vec<_> = lines.lines().filter(|l| l.contains("HasRuppe")).collect();
            assert!(
                all.len() == 1 && all[0].contains(&asks),
                "{}: {all:?}",
                o.flow
            );
            let entry = gd.entry(crate::gamedata::hash(o.shown).unwrap()).unwrap();
            let shown = entry
                .as_map()
                .unwrap()
                .get(&**field::DEFAULT_VALUE)
                .unwrap();
            assert_eq!(crate::gamedata::int(shown).unwrap(), i64::from(o.rupees));
        }
    }
}
