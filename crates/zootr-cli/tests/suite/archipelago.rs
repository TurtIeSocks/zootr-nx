//! Seeds a room dealt. How a seed file reads and what each part of it does
//! is tested beside it.

use std::collections::{BTreeMap, HashMap};

use zootr_ap::{compat, short_case};
use zootr_content::foreign;
use zootr_game::known::ItemName;
use zootr_ids::english::same;
use zootr_ids::living::IDLE;
use zootr_ids::settings::HintClarity;
use zootr_logic::rules::Book;
use zootr_seed::ap_seed::deal::Dealt;
use zootr_seed::ap_seed::ids::Ids;
use zootr_seed::ap_seed::{AP_COMPAT, ApSeed, Placed, RECEIVED, SAMPLE};
use zootr_seed::generate::{Bench, Extras, Spot, bench};
use zootr_seed::hints::{self, Hint, Kind, Place, STONES, area};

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
fn the_golden_s_short_case_starts_link_with_some_idle_souls() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let start = Dealt::new(&romfs, &short_case()).unwrap().new_game.start;
    let started = IDLE.iter().filter(|&&i| start.holds(i)).count();
    assert!((1..IDLE.len()).contains(&started), "{started}");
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

/// The areas the world's barren hints go by are the ones the app reads.
#[test]
fn each_check_s_area_in_the_world_is_the_one_a_stone_names() {
    let Some(made) = slot() else {
        return;
    };
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ap/znx/data/world.json");
    let world: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let exported: HashMap<u64, &str> = (world["checks"].as_array().unwrap().iter())
        .map(|c| {
            let hash = c["hash"].as_str().unwrap().parse().unwrap();
            (hash, c["area"].as_str().unwrap())
        })
        .collect();
    let areas = area::of_spots(&made.romfs, &made.report.spots).unwrap();
    let mut asked = 0;
    for (hash, area) in areas {
        if let Some(word) = exported.get(&hash) {
            assert_eq!(*word, area::word(&area), "{hash}");
            asked += 1;
        }
    }
    assert!(asked > 100, "{asked}");
}

/// The world's barren areas and the app's own entrance hints each take one
/// stone, and the items, by check when the clarity says so, the rest.
#[test]
fn a_room_s_hints_fill_the_stones_past_its_barren_areas_and_doors() {
    let Some(made) = slot() else {
        return;
    };
    let spots = &made.report.spots;
    let areas = area::of_spots(&made.romfs, spots).unwrap();
    let item = |s: &Spot| Hint {
        kind: Kind::Item,
        place: Place::Area(s.area.clone()),
        item: Some(ItemName::of(&s.item)),
        hash: Some(s.hash),
    };
    let named = |kind, area: &str| Hint {
        kind,
        place: Place::Area(area.into()),
        item: None,
        hash: None,
    };
    let barren = &areas[&spots[0].hash];
    let mut from: Vec<Hint> = vec![named(Kind::Barren, &area::word(barren))];
    from.extend(spots.iter().take(STONES - 1).map(item));
    let laid = |hints: &[Hint], clarity| {
        let given = hints::Given {
            spots,
            hints,
            doors: vec![named(Kind::Door, "FakeHill")],
            clarity,
            seed: 7,
        };
        hints::given(&made.romfs, given)
    };
    let said = laid(&from, HintClarity::Place).unwrap();
    assert_eq!(said.len(), STONES);
    let of = |kind| said.iter().filter(move |h| h.kind == kind);
    assert_eq!(of(Kind::Barren).count(), 1);
    assert_eq!(
        of(Kind::Barren).next().unwrap().place.area(),
        Some(&**barren)
    );
    assert_eq!(of(Kind::Door).count(), 1);
    assert!(
        of(Kind::Item).all(|h| matches!(&h.place, Place::Check { area, name }
        if *area == areas[&h.hash.unwrap()] && !name.is_empty()))
    );
    let by_area = laid(&from, HintClarity::Area).unwrap();
    let mut items = by_area.iter().filter(|h| h.kind == Kind::Item);
    assert!(items.all(|h| h.place == Place::Area(areas[&h.hash.unwrap()].clone())));
    let unknown = laid(&[named(Kind::Barren, "fake-hill")], HintClarity::Area);
    assert!(unknown.unwrap_err().to_string().contains("fake-hill"));
}
