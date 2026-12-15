//! What a seed leaves as the game has it while its setting is off.

use super::*;

#[test]
fn only_a_randomizer_carries_the_fortress_edits_and_the_warp_pads() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("vanilla-world");
    // The bridge's graph, and the pads' actors.
    let edited = |name: &str, randomized| {
        let dir = dir.join(name);
        let new_game = NewGame {
            vanilla: true,
            randomized,
            ..Default::default()
        };
        let silent = Run::silent();
        shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &silent).unwrap();
        let has = |rel: &str| dir.join("romfs").join(rel).is_file();
        let bridge = crate::graphs::logic(crate::known::map::GERUDO_VALLEY_ADULT_PREFAB_9E43);
        let pads = crate::escape::pad_packs().map(|pack| has(&pack));
        (has(&bridge), pads)
    };
    assert_eq!(edited("vanilla", false), (false, [false; 2]));
    assert_eq!(edited("randomizer", true), (true, [true; 2]));
}

/// What each comfort toggle puts in a seed, and only it.
#[test]
fn each_comfort_toggle_writes_its_own_part_and_none_is_vanilla() {
    use crate::settings::{KEEP_PROGRESS, KEY_COLORS, MENU_CYCLING, RANDOMIZER_TAB};
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("comforts");
    let all = [KEEP_PROGRESS, KEY_COLORS, MENU_CYCLING, RANDOMIZER_TAB];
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
        [
            has(&crate::retry::path()),
            has(&ounce_formats::pack_file(&crate::key_tints::chest_key(1))),
            split,
            has(&crate::znx_menu::path()),
        ]
    };
    assert_eq!(wrote("none", &[]), [false; 4]);
    assert_eq!(wrote("all", &all), [true; 4]);
    for (i, id) in all.into_iter().enumerate() {
        let want = std::array::from_fn(|n| n == i);
        assert_eq!(wrote(id, &[id]), want, "{id}");
    }
}
