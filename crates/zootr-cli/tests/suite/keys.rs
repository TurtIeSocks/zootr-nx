//! The keys, maps and compasses a written mod carries. How many a setting
//! deals is tested beside the pool.

use std::collections::HashMap;

use ounce_formats::{Byml, Fields};
use ounce_romfs::pack_file;
use zootr_content::bombchu_bags;
use zootr_game::known::{ItemName, area, flow, item, map};
use zootr_game::{checks, placed};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::keys;
use zootr_logic::holders::pickups;
use zootr_logic::keys::maps;

use crate::written::{self, Mod};

/// What `actor`, a chest or a thief, holds.
fn held(actor: &Byml) -> Option<ItemName> {
    let dynamic = actor.look(checks::DYNAMIC)?;
    checks::str_field(dynamic, checks::DROP_ACTOR).map(ItemName::of)
}

#[test]
fn every_copy_dealt_has_its_actor_and_its_name() {
    let Some(every) = written::every() else {
        return;
    };
    let (mut of_keys, mut of_maps) = (0, 0);
    for spot in &every.report.spots {
        let item = ItemName::of(&spot.item);
        assert!(
            !keys::is_key(&item),
            "a key the game counts, at {}",
            spot.name()
        );
        let map = maps::is_copy(&item);
        if !map && !keys::is_copy(&item) {
            continue;
        }
        assert!(every.wrote(&pack_file(&item)), "{item} has no actor");
        let name = &spot.item_name;
        match map {
            true => of_maps += 1,
            false => of_keys += 1,
        }
        assert!(
            !map || name.ends_with(" Map") || name.ends_with(" Compass"),
            "{item} is {name}"
        );
    }
    assert!(of_keys > 40, "{of_keys}");
    assert_eq!(of_maps, 20);
    // Given once its goal holds, and so at no check.
    let castle = keys::boss_copy(Dungeon::GanonsCastle);
    assert!(every.report.spots.iter().all(|s| s.item != castle));
}

/// The game's thieves carry three keys of the four.
#[test]
fn no_thief_carries_a_key_once_theirs_are_dealt() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let rel = placed::static_file(area::GERUDO_FORTRESS, map::GERUDO_FORTRESS_ADULT);
    let carrying = |seed: &Mod| {
        let doc = seed.byml(&rel);
        let held = checks::actors(&doc.root).unwrap().iter().filter_map(held);
        held.filter(keys::is_key).count()
    };
    assert_eq!((carrying(every), carrying(off)), (0, 3));
    let rescue = flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER;
    assert!(every.wrote_flow(rescue) && !off.wrote_flow(rescue));
    let thieves = every.report.spots.iter();
    let thieves: Vec<_> = thieves.filter(|s| s.holder == pickups::THIEF).collect();
    assert_eq!(thieves.len(), 4);
    assert!(thieves.iter().all(|s| s.child == Some(false)), "adult only");
}

#[test]
fn rings_and_bags_are_dealt_and_said() {
    let Some(first) = written::first_build() else {
        return;
    };
    let rings = &first.report.key_rings;
    assert_eq!(rings.len(), keys::DUNGEONS.len(), "{rings:?}");
    // Each temple's boss key is on its ring, so only Ganon's Castle's is dealt.
    let spots = first.report.spots.iter().map(|s| ItemName::of(&s.item));
    let bosses: Vec<ItemName> = spots.filter(keys::is_boss).collect();
    assert!(
        (bosses.iter()).all(|b| *b == keys::boss_copy(Dungeon::GanonsCastle)),
        "{bosses:?}"
    );
    let bags = bombchu_bags::BAGS.into_iter();
    for bag in bags.chain([item::NUT_BAG_SMALL, item::STICK_BAG_SMALL]) {
        let mut spots = first.report.spots.iter();
        assert!(spots.any(|s| *bag == *s.item), "{bag}");
        assert!(first.wrote(&pack_file(bag)) || first.romfs.read(&pack_file(bag)).is_ok());
    }
}

/// Keys in Dungeon Colors swaps the game's own keys, in chests and on the
/// floor, for ones in their dungeon's color.
#[test]
fn keys_left_in_their_dungeons_take_its_color_with_the_setting() {
    let Some(comforts) = written::comforts() else {
        return;
    };
    let mut colored: HashMap<Dungeon, usize> = HashMap::new();
    for rel in checks::banc_files(&comforts.romfs).unwrap() {
        let Some(dungeon) = keys::dungeon_of(&rel) else {
            continue;
        };
        let game = checks::load_banc(&comforts.romfs, &rel).unwrap();
        let ours = comforts.byml(&rel);
        let (game, ours) = (
            checks::actors(&game.root).unwrap(),
            checks::actors(&ours.root).unwrap(),
        );
        assert_eq!(ours.len(), game.len(), "{rel}");
        for (now, was) in ours.iter().zip(game) {
            let floor = item::OBJ_DUNGEON_SMALL_KEY.get();
            assert_ne!(checks::str_field(now, checks::GYAML), Some(floor), "{rel}");
            let want = match held(was) {
                Some(key) if key == *keys::SMALL => keys::chest_key(dungeon),
                Some(key) if key == *keys::BOSS => keys::boss_copy(dungeon),
                _ => continue,
            };
            assert_eq!(held(now), Some(want), "{rel}");
            *colored.entry(dungeon).or_default() += 1;
        }
    }
    assert_eq!(colored.len(), keys::DUNGEONS.len(), "{colored:?}");
}
