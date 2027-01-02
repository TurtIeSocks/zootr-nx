//! Every item a seed deals has an item kind, so the grid tries its sort.

use zootr_content::ice_traps;
use zootr_edits::inventory;
use zootr_game::game::dev_dump;
use zootr_game::known::{self, ItemName, item, ours};
use zootr_ids::settings::{KeyMode, Settings, every_shuffle};
use zootr_ids::{
    ammo, bottles,
    grid::Section,
    progressive::{self, BOMB_BAGS, BOMBCHU_BAGS, NUT_BAGS, STICK_BAGS},
};
use zootr_live::sweep::gauntlet::{
    grid::{ICE_TRAP, ITEMS},
    settings,
};
use zootr_logic::holders::silver;
use zootr_logic::keys::{self, KeyModes, KeyPlace, maps};

/// The kind of [`ITEMS`] that stands for `item` where the seed deals its
/// keys as `modes`.
fn kind_of(item: &ItemName, modes: &KeyModes) -> Option<&'static str> {
    if ice_traps::is_trap(item) {
        return Some(ICE_TRAP);
    }
    let ringed =
        |place: &KeyPlace| *item == keys::ring(*place) && modes.mode(*place) == KeyMode::Rings;
    let dungeon = || match silver::copy_of(item) {
        Some((_, true)) => "silver-pouch",
        Some((_, false)) => "silver-rupee",
        None if maps::template(item).is_some() => "map",
        None if keys::is_boss(item) => "boss-key",
        None if KeyPlace::all().any(|place| ringed(&place)) => "key-ring",
        None => "small-key",
    };
    Some(match inventory::place(item).map(|(section, _)| section) {
        Some(Section::Trade) => "trade",
        Some(Section::Masks) => "mask",
        Some(Section::Equipment) => "equipment",
        Some(Section::Songs) => "song",
        Some(Section::Stones | Section::Medallions) => "dungeon-reward",
        Some(Section::Souls | Section::NpcSouls | Section::EnemySouls | Section::DogSouls) => {
            "soul"
        }
        Some(Section::DoorKeys) => "door-key",
        Some(Section::Dungeons) => dungeon(),
        Some(Section::Inventory) => gear(item),
        Some(Section::Upgrades) => upgrade(item),
        Some(Section::Quest) => quest(item)?,
        Some(Section::Bosses) => return None,
        None => pickup(item)?,
    })
}

fn gear(item: &ItemName) -> &'static str {
    match item {
        i if i == item::RANGE_SLING_SHOT => "slingshot",
        i if bottles::is_bottle(i) => "bottle",
        i if progressive::line(i).is_some() => "progressive",
        _ => "major",
    }
}

fn upgrade(item: &ItemName) -> &'static str {
    let one_of = |bags: &[&ItemName]| bags.contains(&item);
    match () {
        _ if one_of(&STICK_BAGS) || one_of(&NUT_BAGS) => "stick-bag",
        _ if one_of(&BOMBCHU_BAGS) => "bombchu-bag",
        _ if one_of(&BOMB_BAGS) || progressive::levels(item).contains(item::WALLET_MEDIUM) => {
            "capacity"
        }
        _ => "ability",
    }
}

fn quest(item: &ItemName) -> Option<&'static str> {
    const BLESSINGS: [&ItemName; 3] = [
        item::FAIRY_BLESS_MP,
        item::FAIRY_BLESS_MP_DOUBLE,
        item::FAIRY_BLESS_DEFENSE_DOUBLE,
    ];
    Some(match item {
        i if i == item::OBJ_HEART_PIECE => "heart-piece",
        i if i == item::OBJ_HEART_CONTAINER => "heart-container",
        i if i == item::TOKEN_GOLD => "token",
        i if [item::TOKEN_GERUDO, item::AGONY_STONE].contains(&i) => "major",
        i if [ours::name::KOKIRIS_FEATHER, ours::name::ROCS_FEATHER].contains(&i) => "ability",
        i if BLESSINGS.contains(&i) || i == ours::name::MAGIC_METER => "magic",
        _ => return None,
    })
}

/// What the Items page doesn't show, by the pickups' order.
fn pickup(item: &ItemName) -> Option<&'static str> {
    const ARROWS: [&ItemName; 6] = [
        item::OBJ_ARROW_BUNDLE_SMALL,
        item::OBJ_ARROW_BUNDLE_MEDIUM,
        item::OBJ_ARROW_BUNDLE_LARGE,
        item::T_BOX_ARROW_BUNDLE_SMALL,
        item::T_BOX_ARROW_BUNDLE_MEDIUM,
        item::T_BOX_ARROW_BUNDLE_LARGE,
    ];
    const REFILLS: [&ItemName; 6] = [
        item::OBJ_HEART,
        item::OBJ_HEART_IN_WATER,
        item::OBJ_MAGIC_JAR_SMALL,
        item::OBJ_MAGIC_JAR_LARGE,
        item::TBOX_MAGIC_JAR_LARGE,
        item::SHOP_MAGIC_JAR_SMALL,
    ];
    let one_of = |names: &[&ItemName]| names.contains(&item);
    Some(match () {
        _ if item == ours::name::TRIFORCE_PIECE => "triforce-piece",
        _ if item == ours::name::MAGIC_BEANS => "major",
        _ if one_of(&[item::OBJ_RUPEE_GREEN, item::T_BOX_RUPEE_GREEN]) => "green-rupee",
        _ if item.contains("_Rupee_") => "rupees",
        _ if one_of(&ARROWS) => "arrows",
        _ if item.contains("Bombchu") => "bombchus",
        _ if item == item::OBJ_FAIRY => "fairy",
        // Both refill a meter that's full.
        _ if one_of(&REFILLS) => "magic-jar",
        _ if ammo::NEEDS.iter().any(|(ammo, _)| *ammo == item) => "ammo",
        _ if one_of(&[item::T_BOX_DEKU_NUT_BUNDLE, item::DEKU_STICK_BUNDLE_SMALL]) => "ammo",
        _ => return None,
    })
}

fn modes(settings: &Settings) -> KeyModes {
    KeyModes::of(&zootr_edits::start_edits::new_game(settings).unwrap())
}

#[test]
fn every_pool_item_has_a_kind() {
    let Some(romfs) = dev_dump() else { return };
    let mut missing: Vec<String> = vec![];
    for settings in [settings().unwrap(), every_shuffle()] {
        let modes = modes(&settings);
        let pool = zootr_seed::generate::plando::options(&romfs, &settings, &Default::default());
        let items = pool
            .unwrap()
            .items
            .into_iter()
            .map(|i| ItemName::of(&i.actor));
        // No seed deals the dog: greeting one gives it.
        let ours = known::ours().filter(|i| i != ours::name::DOG_FOUND);
        missing.extend(
            (items.chain(ours))
                .filter(|i| {
                    kind_of(i, &modes).is_none_or(|kind| ITEMS.iter().all(|k| k.name != kind))
                })
                .map(|i| i.to_string()),
        );
    }
    assert!(missing.is_empty(), "no item kind: {missing:?}");
}

#[test]
fn every_kind_s_item_is_of_that_kind() {
    zootr_game::needs_names!();
    let modes = modes(&settings().unwrap());
    for k in &ITEMS {
        assert_eq!(kind_of(&k.item(), &modes), Some(k.name));
    }
}
