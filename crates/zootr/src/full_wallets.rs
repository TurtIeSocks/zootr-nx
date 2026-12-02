//! Full Wallets: Link starts with as many rupees as his wallet holds, and
//! each wallet arrives full. A wallet's pouch row takes the bags' own
//! `IsItemStockMaxIfGet`, so the game fills the rupees on its get: seed
//! data, no hook.

use anyhow::Result;
use ounce_formats::Byml;

use crate::known::field;
use crate::shops::CAPS;
use crate::standins::Tables;
use crate::starter_bags::RUPEE_SLOT as SLOT;
use crate::starting::Start;

/// The start words for the wallets past the Kokiri Wallet, highest first,
/// with what each holds.
const STARTS: [(&str, i32); 2] = [("giants-wallet", CAPS[2]), ("adults-wallet", CAPS[1])];

/// Fill `start`'s rupees to the wallet it holds: the Kokiri Wallet's 200
/// unless it's `shuffled` away. Rupees it names already stay if more.
pub fn fill(start: &mut Start, shuffled: bool) {
    let kokiri = (!shuffled).then_some(CAPS[0]);
    let held = STARTS.iter().find(|(w, _)| start.holds(w)).map(|&(_, n)| n);
    if let Some(cap) = held.or(kokiri) {
        start.at_least_rupees(cap);
    }
}

/// Mark every wallet row, each holding rupees past another, to fill on its
/// get.
pub fn rows(tables: &mut Tables) -> Result<usize> {
    tables.edit_pouch(|row| {
        let rupees = (row.get(field::MAX_NUM_GAME_DATA.get())).and_then(|v| v.as_string().ok());
        let wallet = rupees.is_some_and(|r| r == SLOT)
            && row.contains_key(field::AFTER_EXPANSION_MAX_NUM.get());
        if wallet {
            let key = field::IS_ITEM_STOCK_MAX_IF_GET.to_string();
            row.insert(key.into(), Byml::Bool(true));
        }
        wallet
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rsdb::ROW_ID;

    /// The rupees a start's defaults set, if any.
    fn rupees(start: &Start) -> Option<i32> {
        (start.defaults().iter())
            .find_map(|d| d.strip_prefix(&format!("#{:08x}=", crate::save_editor::RUPEES)))
            .map(|n| n.parse().unwrap())
    }

    #[test]
    fn a_start_fills_the_wallet_it_holds() {
        let filled = |words: &[&str], shuffled| {
            let mut start = Start::of(words);
            fill(&mut start, shuffled);
            rupees(&start)
        };
        assert_eq!(filled(&[], false), Some(200));
        assert_eq!(filled(&[], true), None);
        assert_eq!(filled(&["adults-wallet"], true), Some(500));
        assert_eq!(filled(&["giants-wallet"], false), Some(1000));
        let mut rich = Start::of(&[]);
        rich.at_least_rupees(900);
        fill(&mut rich, false);
        assert_eq!(rupees(&rich), Some(900));
    }

    /// Every wallet row fills on its get, the Kokiri Wallet's copy too, and
    /// each wallet's pouch slot row, as the bags' do.
    #[test]
    fn every_wallet_row_fills_on_its_get() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        crate::starter_bags::wallet_rows(&mut tables).unwrap();
        assert_eq!(rows(&mut tables).unwrap(), 7);
        let mut filled = Vec::new();
        let key = field::IS_ITEM_STOCK_MAX_IF_GET.get();
        tables
            .edit_pouch(|row| {
                if row.get(key) == Some(&Byml::Bool(true))
                    && row
                        .get(field::MAX_NUM_GAME_DATA.get())
                        .and_then(|v| v.as_string().ok())
                        .is_some_and(|r| r == SLOT)
                {
                    filled.push(row[ROW_ID].as_string().unwrap().to_string());
                }
                false
            })
            .unwrap();
        let slots = filled.iter().filter(|id| id.starts_with("Pouch_")).count();
        assert_eq!(slots, 3, "{filled:?}");
        filled.retain(|id| !id.starts_with("Pouch_"));
        filled.sort();
        let mut wallets = [
            crate::starter_bags::WALLET_NAME,
            crate::known::item::WALLET_LARGE.get(),
            crate::known::item::WALLET_MEDIUM.get(),
            crate::known::item::WALLET_SMALL.get(),
        ];
        wallets.sort();
        assert_eq!(filled, wallets);
    }
}
