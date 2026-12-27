//! Every shuffle on, for what asks which checks a seed could ever deal: the
//! ledger, the dev map, the enemies a seed keeps.

use super::{
    Beans, BossKeys, DungeonKeys, DungeonRewards, FortressKeys, Frogs, Kind, LinksPocket,
    MapsCompasses, Scrubs, Setting, Settings, ShopSlots, SilverRupees, group,
};

/// Every shuffle on: each toggle the Shuffles panel shows, each choice
/// that deals checks at its widest, and every shop slot on sale. The one
/// that merges checks stays off, as it deals none and takes some away, and
/// so do the two that keep keys in their own dungeon and the spare keys.
pub fn every_shuffle() -> Settings {
    let mut out: Settings = (super::schema().iter())
        .filter(|d| d.group == group::SHUFFLES && matches!(d.kind, Kind::Toggle { .. }))
        .map(|d| (d.id, true.into()))
        .collect();
    out.set(Setting::MergeAges, false);
    // Where a key lands is no shuffle: on, each narrows it.
    out.set(Setting::KeysOwnDungeon, false);
    out.set(Setting::BossKeysOwnDungeon, false);
    // Nor is a spare key: it deals no check.
    out.set(Setting::SpareSmallKeys, false);
    out.set(Setting::Keys, DungeonKeys::Singles);
    out.set(Setting::BossKeys, BossKeys::Shuffled);
    out.set(Setting::FortressKeys, FortressKeys::Singles);
    out.set(Setting::SilverRupees, SilverRupees::Shuffled);
    out.set(Setting::MapsCompasses, MapsCompasses::Anywhere);
    out.set(Setting::Beans, Beans::Shuffled);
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

    /// A choice of the Shuffles panel left at the game's own is a check no
    /// one is shown, unless it deals none: these say what a check asks, what
    /// passes for its item, what a hint tells and who fights.
    #[test]
    fn every_shuffle_moves_every_choice_that_deals_checks() {
        let deals_none = |s: Setting| {
            matches!(
                s,
                Setting::IceTraps
                    | Setting::IceTrapNames
                    | Setting::Price(_)
                    | Setting::Bombchus
                    | Setting::GanonsBossKey
                    | Setting::Hints
                    | Setting::HintDistribution
                    | Setting::HintClarity
                    | Setting::Enemies
                    | Setting::EnemyOdds
            )
        };
        let on = every_shuffle();
        let left: Vec<Setting> = (crate::settings::schema().iter())
            .filter(|d| d.group == group::SHUFFLES && matches!(d.kind, Kind::Choice { .. }))
            .filter(|d| on.get(d.id).is_none_or(|v| *v == d.kind.default_value()))
            .map(|d| d.id)
            .filter(|&s| !deals_none(s))
            .collect();
        assert_eq!(left, []);
    }
}
