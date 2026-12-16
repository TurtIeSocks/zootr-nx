//! What a seed leaves as the game has it while its setting is off.

use super::*;

#[test]
fn only_a_randomizer_carries_the_fortress_edits() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("vanilla-world");
    // The bridge's graph.
    let edited = |name: &str, randomized| {
        let dir = dir.join(name);
        let new_game = NewGame {
            vanilla: true,
            randomized,
            ..Default::default()
        };
        let silent = Run::silent();
        shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &silent).unwrap();
        let bridge = crate::graphs::logic(crate::known::map::GERUDO_VALLEY_ADULT_PREFAB_9E43);
        dir.join("romfs").join(bridge).is_file()
    };
    assert!(!edited("vanilla", false));
    assert!(edited("randomizer", true));
}

/// What each comfort toggle puts in a seed, and only it.
#[test]
fn each_comfort_toggle_writes_its_own_part_and_none_is_vanilla() {
    use crate::settings::favorites::COMFORTS;
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("comforts");
    let wrote = |name: &str, on: &[&str]| {
        let dir = dir.join(name);
        let new_game = NewGame {
            vanilla: true,
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();
        let mod_at = dir.join("romfs");
        let has = |rel: &str| mod_at.join(rel).is_file();
        let rows = |data: &[u8]| {
            let doc = ounce_formats::BymlDoc::parse(data).unwrap();
            crate::menu_slots::rows(&doc.root)
        };
        let table = crate::game::POUCH_TABLE;
        let ours = rows(&crate::game::read_built(&romfs, &dir, table));
        // Roc's Feather adds a row of its own.
        let split = ours > rows(&romfs.read(table).unwrap()) + 1;
        let flow = crate::game::read_built(&romfs, &dir, &crate::flows::rel(crate::steps::BANC));
        let flow = ounce_formats::Flowchart::parse(&flow).unwrap().unwrap();
        let asks = crate::steps::arg(zootr_hook::RETURN_EVENT);
        let returns = flow.entry_points.iter().any(|e| e.name == asks);
        // In the order of `COMFORTS`.
        [
            has(&crate::retry::path()),
            has(&ounce_formats::pack_file(&crate::key_tints::chest_key(1))),
            split,
            has(&crate::znx_menu::path()),
            returns,
        ]
    };
    assert_eq!(wrote("none", &[]), [false; 5]);
    assert_eq!(wrote("all", &COMFORTS), [true; 5]);
    for (i, id) in COMFORTS.into_iter().enumerate() {
        let want = std::array::from_fn(|n| n == i);
        assert_eq!(wrote(id, &[id]), want, "{id}");
    }
}
