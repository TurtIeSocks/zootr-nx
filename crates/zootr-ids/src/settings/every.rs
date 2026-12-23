//! Every shuffle on, for what asks which checks a seed could ever deal: the
//! ledger, the dev map, the enemies a seed keeps.

use super::{
    BossKeys, DungeonKeys, DungeonRewards, FortressKeys, Frogs, Kind, LinksPocket, Scrubs, Setting,
    Settings, ShopSlots, SilverRupees, group,
};

/// Every shuffle on: each toggle the Shuffles panel shows, and the
/// dungeon keys and silver rupees moved, and every shop slot on sale.
pub fn every_shuffle() -> Settings {
    let mut out: Settings = (super::schema().into_iter())
        .filter(|d| d.group == group::SHUFFLES && matches!(d.kind, Kind::Toggle { .. }))
        .map(|d| (d.id, true.into()))
        .collect();
    out.set(Setting::Keys, DungeonKeys::Singles);
    out.set(Setting::BossKeys, BossKeys::Shuffled);
    out.set(Setting::FortressKeys, FortressKeys::Singles);
    out.set(Setting::SilverRupees, SilverRupees::Shuffled);
    out.set(Setting::Scrubs, Scrubs::All);
    out.set(Setting::Frogs, Frogs::All);
    out.set(Setting::DungeonRewards, DungeonRewards::Anywhere);
    out.set(Setting::LinksPocket, LinksPocket::Anything);
    out.set(Setting::ShopSlots, ShopSlots::Eight);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::NewGame;

    #[test]
    fn every_shuffle_moves_the_keys_and_deals_the_trade_chain() {
        let on = every_shuffle();
        assert_eq!(on.get(Setting::Keys), Some(&"singles".into()));
        assert_eq!(on.get(Setting::FortressKeys), Some(&"singles".into()));
        assert_eq!(on.get(Setting::TradeChain), Some(&true.into()));
    }

    /// Every shelf slot, not the default count: the dev map and the ledger
    /// both show what every shuffle deals.
    #[test]
    fn every_shuffle_sells_every_shop_slot() {
        let new_game = NewGame::from_settings(&every_shuffle()).unwrap();
        assert_eq!(new_game.shop_slots, Some(ShopSlots::Eight));
    }
}
