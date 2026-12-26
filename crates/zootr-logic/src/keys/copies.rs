//! What a copy of a dungeon's item is called: its map and compass, its key
//! ring or small key, its boss key, a puzzle's silver rupee or pouch.

use super::{BOSS, KeyMode, KeyModes, KeyPlace, SMALL, boss_copy, ring};
use crate::english;
use crate::holders::silver;
use crate::known::{AreaName, ItemName, is_ours};
use crate::names::Names;

/// The key `item` copies and whose it is.
pub fn copied_as(item: &ItemName) -> Option<(&'static ItemName, KeyPlace)> {
    KeyPlace::all().find_map(|place| match place {
        _ if *item == ring(place) => Some((SMALL, place)),
        KeyPlace::Dungeon(d) if d.boss_key() && *item == boss_copy(d) => Some((BOSS, place)),
        _ => None,
    })
}

/// The lines a copy of `template` for `place` reads as its mode deals it.
pub fn copy_text(template: &ItemName, place: KeyPlace, modes: &KeyModes) -> &'static CopyText {
    match template == BOSS {
        true => &BOSS_TEXT,
        false if modes.mode(place) == KeyMode::Singles => &SINGLE_TEXT,
        false if modes.boss_on_ring(place) => &BOSS_RING_TEXT,
        false => &RING_TEXT,
    }
}

/// The place whose keys copy `item` is, and the English name its get
/// shows as its dungeon's mode deals it, `{}` the place's name.
pub fn english_name(item: &ItemName, modes: &KeyModes) -> Option<(KeyPlace, &'static str)> {
    let (template, place) = copied_as(item)?;
    Some((place, copy_text(template, place, modes)[0].0?))
}

/// Each of `TEXT_PARTS`' English line for a copy, `{}` its dungeon's
/// name, and whether every other language adds the name in brackets.
/// `None` keeps the game's line in every language.
pub type CopyText = [(Option<&'static str>, bool); 3];
const RING_TEXT: CopyText = [
    (Some("{} Key Ring"), true),
    (Some("You found {the} {} key ring!"), true),
    (Some("It holds every {} small key."), false),
];
/// A ring's with its boss key on it.
const BOSS_RING_TEXT: CopyText = {
    let [name, message, _] = RING_TEXT;
    [
        name,
        message,
        (Some("It holds every {} key, boss key too."), false),
    ]
};
const SINGLE_TEXT: CopyText = [
    (Some("{} Small Key"), true),
    (Some("You found {a} {} small key!"), true),
    (Some("It unlocks one {} door."), false),
];
const BOSS_TEXT: CopyText = [
    (Some("{} Boss Key"), true),
    (Some("You found {the} {} boss key!"), true),
    (None, false),
];

/// A ring's, small key's or boss key copy's name, after its dungeon's:
/// `area` gives one. The ring copy is a single small key where
/// its dungeon's keys come one at a time.
pub fn copy_name(
    item: &ItemName,
    area: impl Fn(&AreaName) -> String,
    modes: &KeyModes,
) -> Option<String> {
    if let Some(name) = super::maps::copy_name(item, &area) {
        return Some(name);
    }
    if let Some(name) = silver::english_name(item) {
        return Some(name);
    }
    let (place, english) = english_name(item, modes)?;
    Some(english.replace("{}", &area(&place.area())))
}

/// `item`'s name: a key's or another dungeon item's copy by its dungeon
/// ([`copy_name`]), one of our own as our item list has it, any other item as
/// the game's text has it.
pub fn name_of(names: &Names, item: &ItemName, modes: &KeyModes) -> String {
    let ours = || is_ours(item).then(|| english::item(item)).flatten();
    copy_name(item, |a| names.area(a), modes)
        .or_else(|| ours().map(str::to_owned))
        .unwrap_or_else(|| names.item(item))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::keys;
    use crate::known::item;
    use crate::known::ours::name;
    use crate::settings::DungeonKeys;

    #[test]
    fn an_item_of_ours_goes_by_our_name_for_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let names = Names::load(&romfs, []).unwrap();
        let named = |i| name_of(&names, i, &KeyModes::unrolled());
        assert_eq!(named(name::KEY_TALONS_HOUSE), "Talon's House Key");
        assert_eq!(named(name::ROCS_FEATHER), "Roc's Feather");
        assert_eq!(named(name::SOUL_GOHMA), "Gohma's Soul");
        assert_eq!(named(name::BOMBCHU_BAG_MEDIUM), "Bombchu Bag (30)");
    }

    #[test]
    fn a_copy_is_named_after_its_dungeon() {
        let area = |a: &AreaName| format!("<{a}>");
        let forest = Dungeon::ForestTemple;
        let named = |a: ItemName| copy_name(&a, area, &KeyModes::fixed(DungeonKeys::Rings));
        assert_eq!(
            named(keys::ring(forest)).unwrap(),
            format!("<{}> Key Ring", forest.name())
        );
        assert_eq!(
            named(keys::boss_copy(forest)).unwrap(),
            format!("<{}> Boss Key", forest.name())
        );
        assert!(named(*item::HOOKSHOT).is_none());
        assert_eq!(
            copy_name(
                &keys::ring(forest),
                area,
                &KeyModes::fixed(DungeonKeys::Singles)
            )
            .unwrap(),
            format!("<{}> Small Key", forest.name())
        );
    }
}
