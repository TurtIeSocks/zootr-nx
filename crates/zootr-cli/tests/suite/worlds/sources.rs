use zootr_ids::settings::{At, Setting};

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
