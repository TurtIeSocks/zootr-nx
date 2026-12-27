//! What an item a seed can hold is called in English: its own name, a copy
//! the hook credits by its dungeon, and an upgrade line's one name at every
//! level with progressive items on.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Context, Result};

use crate::areas::area;
use crate::english::{self, same};
use crate::keys::{KeyModes, KeyPlace, copies};
use crate::known::{AreaName, ItemName, item};
use crate::packs::{AMMO, KINDS};
use crate::progressive::{Level, Lines};
use crate::settings::{DungeonKeys, KeyMode, KeyRings, Sizes};
use crate::{ice_traps, key_tints, silver};

/// The level whose id each upgrade line's name keeps with progressive items
/// on: its first before the starter bags and the Magic Meter's setting
/// joined AP. The name is the line's label ([`crate::progressive::NAMED`]).
const PROGRESSIVE: &[&ItemName] = &[
    item::HOOKSHOT,
    item::GAUNTLET_GORON,
    item::OCARINA_FAIRY,
    item::SCALE_SILVER,
    item::WALLET_MEDIUM,
    item::BOMB_BAG_SMALL,
    item::RANGE_BOW,
    item::RANGE_SLING_SHOT,
    item::STICK_BAG_MEDIUM,
    item::NUT_BAG_MEDIUM,
    crate::bombchu_bags::SMALL,
    crate::magic::meter::METER,
    crate::feathers::KOKIRIS,
];

/// `name` in English, or as the game has it where it has none.
fn area_name(name: &AreaName) -> String {
    area(name).unwrap_or(name.get()).to_owned()
}

/// The label of the line [`PROGRESSIVE`] keys by `id`.
fn line_label(id: &ItemName) -> Option<&'static str> {
    let key = PROGRESSIVE.iter().find(|n| **n == id)?;
    crate::progressive::named(*key).map(|l| l.label)
}

/// Each copy the hook credits (a dungeon's map, compass, small key or
/// boss key, a Fortress key, a puzzle's silver rupee or pouch), by its
/// actor, named for its dungeon.
static COPIES: LazyLock<BTreeMap<ItemName, String>> = LazyLock::new(|| {
    let mut out = BTreeMap::new();
    for copy in crate::map_copies::copies() {
        let name = crate::map_copies::copy_name(&copy, area_name);
        out.insert(copy, name.expect("a map copy names itself"));
    }
    out.extend(key_copies(false).map(|(copy, _, name)| (copy, name)));
    for (nn, _) in silver::numbered() {
        for copy in [silver::rupee(nn), silver::pouch(nn)] {
            let name = silver::english_name(&copy);
            out.insert(copy, name.expect("a silver copy names itself"));
        }
    }
    out
});

/// Each ring copy's name where its keys come as a ring, by its actor, with
/// whose keys they are: one at a time it's a Small Key ([`COPIES`]). Each
/// name has its own id, both giving the same actor.
static RINGS: LazyLock<BTreeMap<ItemName, (KeyPlace, String)>> = LazyLock::new(|| {
    let differs = |(copy, _, name): &(ItemName, KeyPlace, String)| COPIES.get(copy) != Some(name);
    (key_copies(true).filter(differs))
        .map(|(copy, place, name)| (copy, (place, name)))
        .collect()
});

/// Each key copy with whose it is and its name, with `rings` its
/// ring copy as a ring, else as a single small key.
fn key_copies(rings: bool) -> impl Iterator<Item = (ItemName, KeyPlace, String)> {
    let come = match rings {
        true => KeyRings::On,
        false => KeyRings::Off,
    };
    let modes = KeyModes::roll(DungeonKeys::Anywhere, come, 0);
    let fortress = match rings {
        true => "Gerudo's Fortress Key Ring",
        false => "Gerudo's Fortress Small Key",
    };
    key_tints::made(true, true.into(), true)
        .into_iter()
        .map(move |(copy, _, place)| {
            let name = match place {
                // Its area isn't a folder.
                KeyPlace::Fortress => fortress.to_owned(),
                _ => copies::copy_name(&copy, area_name, &modes).expect("a key copy names itself"),
            };
            (copy, place, name)
        })
}

/// The name ring copy `actor` goes by where its keys come as a ring.
pub fn ring_name(actor: &ItemName) -> Option<&'static str> {
    RINGS.get(actor).map(|(_, name)| name.as_str())
}

/// Each ammo pack's name where Pack Sizes says how much it gives, in
/// [`AMMO`]'s order. At Vanilla it goes by its own, which counts what the
/// game's gives. Each name has its own id, both giving the same actor.
const PACKS: [&str; KINDS] = [
    "Bomb Pack",
    "Bombchu Pack",
    "Arrow Pack",
    "Deku Seed Pack",
    "Deku Nut Pack",
    "Deku Stick Pack",
];

/// The name ammo pack `actor` goes by at any Pack Sizes but Vanilla.
pub fn pack_name(actor: &ItemName) -> Option<&'static str> {
    let kind = AMMO.iter().position(|a| a.pack == same(actor))?;
    Some(PACKS[kind])
}

/// The item's name as a seed with `modes` and Pack Sizes at `sizes` deals
/// it ([`item`]): a ring copy dealt as a ring goes by its ring's name, and
/// a pack the seed sizes by one with no count.
pub fn dealt(
    actor: &ItemName,
    progressive: bool,
    modes: &KeyModes,
    sizes: Sizes,
) -> Result<&'static str> {
    let actor = same(actor);
    if sizes != Sizes::Vanilla
        && let Some(name) = pack_name(actor)
    {
        return Ok(name);
    }
    match RINGS.get(actor) {
        Some((place, name)) if modes.mode(*place) == KeyMode::Rings => Ok(name),
        _ => item(actor, progressive),
    }
}

/// Every actor the world names: any of ours another slot's seed can hold.
pub fn named() -> impl Iterator<Item = ItemName> {
    let tables = english::ITEMS.iter().map(|(n, _)| **n);
    let tables = tables.chain(PROGRESSIVE.iter().map(|n| **n));
    let tables = tables.chain(crate::buildings::ACTORS.into_iter().copied());
    let tables = tables.chain(crate::living::ACTORS.into_iter().copied());
    let trap = std::iter::once(ice_traps::pooled());
    tables.chain(COPIES.keys().copied()).chain(trap)
}

/// The item's name: with progressive items on, its line's at any level,
/// else its own.
pub fn item(actor: &ItemName, progressive: bool) -> Result<&'static str> {
    let actor = same(actor);
    if let Some(name) = COPIES.get(actor) {
        return Ok(name);
    }
    if *actor == *ice_traps::POOLED {
        // No name table has it: no dump holds it.
        return Ok(ice_traps::NAME);
    }
    let name = match progressive.then(|| key(actor)).flatten() {
        Some(key) => line_label(key),
        None => english::item(actor),
    };
    name.with_context(|| format!("no Archipelago name for item {actor}"))
}

/// The level [`PROGRESSIVE`] names the line `actor` is any level of by,
/// if it climbs.
fn key(actor: &ItemName) -> Option<&'static ItemName> {
    let line = lines().find(|l| l.iter().any(|level| level.0 == actor))?;
    let mut levels = line.iter().map(|level| level.0);
    levels.find(|a| line_label(a).is_some())
}

/// The upgrade lines AP names, at their longest: both starter bags, the
/// Bombchu Bags and the Magic Meter. One name stands for a line at every
/// level, and a seed keeps the levels its settings do (`pool.json`
/// `levels`, each with its `when`).
fn lines() -> impl Iterator<Item = &'static [Level]> {
    Lines::widest(false).all().filter(|l| l.len() > 1)
}

/// A line's name and its levels, lowest first: each level's actor and own
/// name.
pub type Levels = (&'static str, Vec<(&'static ItemName, &'static str)>);

/// Each line's [`Levels`].
pub fn levels() -> Result<Vec<Levels>> {
    let named = |l: &[Level]| -> Result<_> {
        let steps = l.iter().map(|level| Ok((level.0, item(level.0, false)?)));
        Ok((item(l[0].0, true)?, steps.collect::<Result<_>>()?))
    };
    lines().map(named).collect()
}

/// The name of the line `actor` is any level of, if it climbs, and the
/// level whose id the name keeps: with progressive items on, the world
/// gives the line's name to each check's own item, which the pool names.
pub fn line(actor: &ItemName) -> Result<Option<(&'static str, &'static ItemName)>> {
    let key = key(same(actor));
    key.map(|k| Ok((item(k, true)?, k))).transpose()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::dungeon::Dungeon;

    /// The starter bags and the Magic Meter included, so a level a
    /// setting adds never goes by a name of its own.
    #[test]
    fn a_line_goes_by_one_name_at_every_level() {
        for l in lines() {
            let name = item(l[0].0, true).unwrap();
            assert!(name.starts_with("Progressive "), "{name}");
            for level in l {
                assert_eq!(item(level.0, true).unwrap(), name);
            }
        }
        let nuts = item(item::NUT_BAG_SMALL, true).unwrap();
        assert_eq!(nuts, "Progressive Deku Nut Bag");
    }

    #[test]
    fn a_pack_s_name_counts_only_where_the_sizes_are_the_game_s() {
        needs_names!();
        let modes = KeyModes::fixed(DungeonKeys::Anywhere);
        let named = |a, sizes| dealt(a, false, &modes, sizes).unwrap();
        for ammo in &AMMO {
            let counted = named(ammo.pack, Sizes::Vanilla);
            assert_eq!(counted, item(ammo.pack, false).unwrap());
            for sizes in [
                Sizes::Sparse,
                Sizes::Normal,
                Sizes::Plentiful,
                Sizes::Custom,
            ] {
                let name = named(ammo.pack, sizes);
                assert!(name.ends_with(" Pack"), "{counted} is {name}");
            }
        }
        // A loose one is no pack, whatever the sizes.
        assert_eq!(named(item::OBJ_BOMB, Sizes::Normal), "Bomb");
    }

    #[test]
    fn a_ring_copy_goes_by_its_ring_s_name_only_where_its_keys_come_as_a_ring() {
        needs_names!();
        let forest = Dungeon::ForestTemple;
        let (ring, boss) = (crate::keys::ring(forest), crate::keys::boss_copy(forest));
        let dealt = |a: &ItemName, keys| dealt(a, false, &keys, Sizes::Vanilla).unwrap();
        let singles = KeyModes::fixed(DungeonKeys::Anywhere);
        assert_eq!(dealt(&ring, KeyModes::ringed()), "Forest Temple Key Ring");
        assert_eq!(dealt(&ring, singles), "Forest Temple Small Key");
        assert_eq!(item(&ring, false).unwrap(), "Forest Temple Small Key");
        // A boss key goes by one name either way.
        assert_eq!(ring_name(&boss), None);
        assert_eq!(dealt(&boss, KeyModes::ringed()), "Forest Temple Boss Key");
        let fortress = crate::keys::fortress();
        assert_eq!(
            item(&fortress, false).unwrap(),
            "Gerudo's Fortress Small Key"
        );
        assert_eq!(ring_name(&fortress), Some("Gerudo's Fortress Key Ring"));
    }

    #[test]
    fn each_puzzle_s_silver_rupee_and_pouch_go_by_its_dungeon_and_name() {
        let names: BTreeSet<&str> = (silver::numbered())
            .flat_map(|(nn, _)| [silver::rupee(nn), silver::pouch(nn)])
            .map(|copy| item(&copy, false).unwrap())
            .collect();
        assert_eq!(names.len(), 2 * silver::PUZZLES.len());
        let (nn, puzzle) = silver::numbered().next().unwrap();
        let dungeon = area(&puzzle.area()).unwrap();
        assert_eq!(
            item(&silver::pouch(nn), false).unwrap(),
            format!("{dungeon} Silver Rupee Pouch ({})", puzzle.name)
        );
    }

    #[test]
    fn the_running_man_s_purple_rupee_is_a_chest_s_to_ap() {
        let race = item(item::OBJ_RUPEE_PURPLE, false).unwrap();
        assert_eq!(race, item(item::T_BOX_RUPEE_PURPLE, false).unwrap());
        assert_eq!(same(item::OBJ_RUPEE_PURPLE), item::T_BOX_RUPEE_PURPLE);
    }
}
