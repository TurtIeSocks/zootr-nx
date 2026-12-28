use std::collections::HashMap;

use zootr_game::known::map;
use zootr_game::world::Era;
use zootr_ids::settings::{NewGame, Setting, Settings, TrickAt, tricks};
use zootr_ids::vocab::Item;
use zootr_logic::logic::Source;
use zootr_logic::rules::{Ctx, Need};

use super::*;

/// Whether Link, put at the door of `map` at `era`, comes to stand in its
/// `room`, with `on` set and every pool item in hand, plus `with` and less
/// `without`: first with `trick` off, then with it on. The play stays inside
/// the dungeon, so nothing outside hands him what a test leaves out.
fn stands(
    (map, room, era): (&impl ToString, u8, Era),
    on: &[Setting],
    with: &[Item],
    without: &[Item],
    trick: Setting,
) -> Option<[bool; 2]> {
    if no_names() {
        return None;
    }
    let map = map.to_string();
    let room = format!("{map}#{room:02}");
    let held = |i: &Item| i.held().expect("an item the rules know").get();
    let without: Vec<&str> = without.iter().map(held).collect();
    Some([false, true].map(|tricked| {
        let on = on.iter().copied().chain(tricked.then_some(trick));
        let settings: Settings = on.map(|id| (id, true.into())).collect();
        let new_game = NewGame::from_settings(&settings).unwrap();
        let checks = dealt(&new_game);
        let world = built(&Ctx::unrolled(&new_game), &checks);
        let mut all = all_of(&new_game, &checks);
        with.iter().for_each(|i| all.add(held(i)));
        without.iter().for_each(|i| _ = all.items.remove(*i));
        let sources = |s: &Source| !without.contains(&s.item.as_str());
        let at = |name: &str| world.places.iter().position(|p| p.0 == name && p.1 == era);
        let door = at(&map).expect("the dungeon's first room");
        let inside = |p: usize| world.places[p].0.starts_with(&map);
        let play = world.play_in(&[door], &inside, &sources, &all, &HashMap::new());
        let seen = world.seen_in(&[door], &inside, &play.have);
        at(&room).is_some_and(|r| seen[r])
    }))
}

/// An adult crosses the Deku Tree's water room, under its turning spiked
/// log, only with the trick: hard for him, plain for a child (the
/// maintainer, 2026-12-25).
#[test]
fn an_adult_crosses_the_deku_trees_water_room_only_with_its_trick() {
    let got = stands(
        (map::INSIDE_THE_DEKU_TREE, 7, Era::Adult),
        &[Setting::AdultDekuTree],
        &[],
        &[],
        Setting::TrickDekuWaterRoom,
    );
    assert!(got.is_none_or(|got| got == [false, true]), "{got:?}");
}

/// With swimming and jumping shuffled and neither in hand, nor the Iron
/// Boots, Din's Fire alone lands Link in the Deku Tree's basement only with
/// the trick: he has to come down on its dry floor (the maintainer,
/// 2026-12-25).
#[test]
fn dins_fire_alone_reaches_the_deku_trees_basement_only_with_its_trick() {
    let got = stands(
        (map::INSIDE_THE_DEKU_TREE, 4, Era::Child),
        &[Setting::ShuffleSwim, Setting::ShuffleJump],
        &[Item::DinsFire],
        &[
            Item::BronzeScale,
            Item::IronBoots,
            Item::KokirisFeather,
            Item::RocsFeather,
        ],
        Setting::TrickDekuBasementDinsFire,
    );
    assert!(got.is_none_or(|got| got == [false, true]), "{got:?}");
}

/// The torches of Dodongo's Cavern's torch room light to Deku Sticks or
/// fire, and to the Bow alone only with the trick (#1766). The stick bag is
/// shuffled and left out, so no child lights them for the adult.
#[test]
fn the_bow_alone_lights_the_caverns_torches_only_with_its_trick() {
    let got = stands(
        (map::DODONGO_CAVERN, 9, Era::Adult),
        &[Setting::ShuffleStickBag],
        &[],
        &[Item::StickBag, Item::DinsFire, Item::FireArrows],
        Setting::TrickDcTorchesBow,
    );
    assert!(got.is_none_or(|got| got == [false, true]), "{got:?}");
}

/// The cracked wall of the Cavern's Gold Skulltula side room opens to a
/// bomb or the hammer, and to a Baby Dodongo beaten beside it only with the
/// trick (the maintainer, 2026-12-25). The Goron Bracelet stays in hand: its
/// Bomb Flowers open the way there and reach no further.
#[test]
fn a_baby_dodongo_opens_the_caverns_side_room_only_with_its_trick() {
    let got = stands(
        (map::DODONGO_CAVERN, 3, Era::Child),
        &[],
        &[],
        &[
            Item::BombBag,
            Item::Bombchus,
            Item::BombchusSmall,
            Item::BombchusMedium,
            Item::BombchusLarge,
            Item::MegatonHammer,
        ],
        Setting::TrickDcBabyDodongoWall,
    );
    assert!(got.is_none_or(|got| got == [false, true]), "{got:?}");
}

/// ReDeads stand in the Bottom of the Well's basement, so the way in asks
/// the Sun's Song with ReDeads Need Sun's Song on, and only then (the
/// maintainer, 2026-12-28).
#[test]
fn the_wells_basement_waits_on_the_suns_song_only_when_redeads_need_it() {
    let got = stands(
        (map::BOTTOM_OF_THE_WELL, 9, Era::Child),
        &[],
        &[],
        &[Item::SunsSong],
        Setting::RedeadsNeedSunsSong,
    );
    assert!(got.is_none_or(|got| got == [true, false]), "{got:?}");
}

/// An item's own toggle is all of its places' toggles together, at every
/// check, way and source of the world: no rule asks the item with no place
/// to its name.
#[test]
fn an_items_own_toggle_is_all_of_its_places() {
    if no_names() {
        return;
    }
    let world = |on: &mut dyn Iterator<Item = Setting>| {
        let mut ctx = Ctx::unrolled(&NewGame::default());
        on.for_each(|s| ctx.on.insert(s));
        built(&ctx, every_check())
    };
    let settled = |need: &Need| [Era::Child, Era::Adult].map(|era| need.in_era(era));
    for item in tricks::ITEMS {
        let own = world(&mut std::iter::once(item.everywhere));
        let places = world(&mut item.places().map(TrickAt::setting));
        let sizes = |w: &World| [w.locations.len(), w.edges.len(), w.sources.len()];
        assert_eq!(sizes(&own), sizes(&places), "{}", item.word);
        for (a, b) in own.locations.iter().zip(&places.locations) {
            assert_eq!(settled(&a.need), settled(&b.need), "check {}", a.hash);
        }
        for (a, b) in own.edges.iter().zip(&places.edges) {
            let to = &own.places[a.to];
            assert_eq!(settled(&a.need), settled(&b.need), "a way to {to:?}");
        }
        for (a, b) in own.sources.iter().zip(&places.sources) {
            assert_eq!(settled(&a.need), settled(&b.need), "{}", a.name);
        }
    }
}
