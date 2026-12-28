use oot_api::Check;
use zootr_game::known::item;
use zootr_ids::settings::{At, Setting, Settings};
use zootr_seed::shuffle::{self, Fixed};

use super::*;

#[test]
fn a_dealt_check_takes_over_from_its_source() {
    if no_names() {
        return;
    }
    let sources = |on: &[Setting]| {
        let on: Vec<At> = on.iter().map(|s| At::On(*s)).collect();
        let world = world(&on);
        world
            .graph
            .sources
            .into_iter()
            .map(|s| s.name)
            .collect::<Vec<_>>()
    };
    let off = sources(&[]);
    let on = sources(&[Setting::NpcGifts]);
    for name in ["Light Arrows", "Fire Arrows", "Ruto's Letter", "Cucco"] {
        assert!(off.iter().any(|n| n == name), "{name} without the gifts");
        assert!(!on.iter().any(|n| n == name), "{name} with the gifts");
    }
    // Dampe's race is a check whatever the settings, so the Hookshot is
    // never a source.
    assert!(!off.iter().chain(&on).any(|n| n == "Hookshot"));
    // The bean seller still sells beans after his first sale.
    let sold = sources(&[Setting::Merchants]);
    for list in [&off, &on, &sold] {
        assert!(list.iter().any(|n| n == "Magic Beans"));
    }
    // The trade chain's Biggoron check gives the Claim Check. The world
    // builds, so every trade check has a place.
    let traded = sources(&[Setting::NpcGifts, Setting::TradeChain]);
    assert!(on.iter().any(|n| n == "Claim Check"));
    assert!(!traded.iter().any(|n| n == "Claim Check"));
}

/// With a House of Skulltula reward turned off the house pays its own: a
/// source in logic, no check, and no copy in the pool.
#[test]
fn a_token_reward_turned_off_is_the_house_s_to_pay() {
    if no_names() {
        return;
    }
    let of = |rewards: &[(Setting, bool)]| {
        let on = [Setting::Chests, Setting::NpcGifts].map(|id| (id, true));
        let settings: Settings = (on.iter().chain(rewards))
            .map(|&(id, on)| (id, on.into()))
            .collect();
        let new_game = NewGame::from_settings(&settings).unwrap();
        let checks = dealt(&new_game);
        let world = built(&Ctx::new(&new_game, &Entrances::default()), &checks);
        let pool = shuffle::deal(&checks, &Fixed::new(), &new_game)
            .unwrap()
            .items;
        let sources = (world.graph.sources.iter())
            .filter(|s| s.item == item::WALLET_LARGE.get())
            .count();
        let checks = (world.graph.locations.iter())
            .filter(|l| l.hash == Check::Kak30GoldSkulltulaReward.hash())
            .count();
        let pooled = pool.iter().filter(|i| **i == item::WALLET_LARGE).count();
        (sources > 0, checks > 0, pooled)
    };
    let thirty = Setting::ThirtyTokenReward;
    assert_eq!(of(&[]), (false, true, 1));
    assert_eq!(of(&[(thirty, true)]), (false, true, 1));
    assert_eq!(of(&[(thirty, false)]), (true, false, 0));
    // Another reward's setting leaves it alone.
    assert_eq!(of(&[(Setting::TenTokenReward, false)]), (false, true, 1));
}
