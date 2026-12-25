//! Seeds a room dealt. How a seed file reads and what each part of it does
//! is tested beside it.

use std::collections::BTreeMap;

use zootr_ap::compat;
use zootr_content::foreign;
use zootr_game::known::ItemName;
use zootr_ids::english::same;
use zootr_logic::rules::Book;
use zootr_seed::ap_seed::deal::Dealt;
use zootr_seed::ap_seed::ids::Ids;
use zootr_seed::ap_seed::{AP_COMPAT, ApSeed, Placed, RECEIVED, SAMPLE};
use zootr_seed::generate::{Bench, Extras, bench};

use crate::written::{Mod, Shared};

/// Link's seed in a room with Zelda's, whose items are ours too.
fn two_slots() -> ApSeed {
    ApSeed {
        compat: Some(AP_COMPAT),
        ..ApSeed::from_zip(SAMPLE).unwrap()
    }
}

/// The mod of [`two_slots`].
fn slot() -> Option<&'static Mod> {
    static MOD: Shared<Mod> = Shared::new();
    MOD.get(|| {
        let ap = two_slots();
        Mod::write("suite-archipelago", ap.full_settings(), Extras::ap(ap))
    })
}

#[test]
fn a_seed_from_a_room_holds_its_items_for_others() {
    let Some(made) = slot() else {
        return;
    };
    let spots = made.report.spots.iter();
    let others: Vec<_> = spots
        .filter(|s| foreign::is_foreign(&ItemName::of(&s.item)))
        .collect();
    let ap = two_slots();
    let placed = ap.placements.values();
    let placed = placed.filter(|p| matches!(p, Placed::Foreign(_))).count();
    assert_eq!(others.len(), placed);
    assert!(others.iter().all(|s| s.item_name.ends_with(" for Zelda")));
    // What the room has sent, counted in the save.
    assert_eq!(made.game_data().kind_of(RECEIVED), Some("Int"));
}

/// A game in progress sends a check when its flag is set, whatever build it
/// goes on under.
#[test]
fn each_location_is_ticked_by_the_flag_the_contract_keeps() {
    let Some(made) = slot() else {
        return;
    };
    let ticked = compat::ticked(&made.romfs, &two_slots(), &made.report.spots).unwrap();
    assert!(!ticked.is_empty());
    let bump = "bump AP_COMPAT in ap_seed/mod.rs, then `zootr ap compat --write`";
    assert_eq!(compat::kept_ticked().unwrap(), ticked, "{bump}");
}

#[test]
fn a_room_of_our_own_items_deals_what_the_shuffle_did() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let mut ap = two_slots();
    let settings = ap.full_settings();
    let book = Book::load().unwrap().into();
    let dealt = |extras: &Extras| bench(&romfs, 7, &settings, extras, &book).unwrap();
    let shuffled = dealt(&Extras::default());
    let ids = Ids::load().unwrap();
    let free = Dealt::new(&romfs, &settings).unwrap().free;
    let id = |item: &str| ids.item_id(same(&ItemName::of(item))).unwrap();
    ap.placements = (shuffled.spots.iter())
        .filter(|s| free.contains(&s.hash))
        .map(|s| (s.hash, Placed::Own(id(&s.item))))
        .collect();
    ap.start.clear();
    let from_room = dealt(&Extras::ap(ap));
    let items = |b: &Bench| -> BTreeMap<u64, ItemName> {
        let spots = b.spots.iter();
        spots
            .map(|s| (s.hash, *same(&ItemName::of(&s.item))))
            .collect()
    };
    assert_eq!(items(&from_room), items(&shuffled));
}
