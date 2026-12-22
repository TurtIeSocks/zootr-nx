//! Signs as checks: the first read of a sign gives the seed's item, then
//! it reads as before.
//!
//! Each placement of a readable sign is its own check, keyed by its hash.
//! Its read runs an `EventSetting` row: the one its placement names, or its
//! pack's. A dealt sign's placement names a row of its own instead, whose
//! entry is a copy of the vanilla one with a grant after each read (`flow`).
//! Goron City's cut-the-right-signs puzzle stays as it is. Until its item
//! is taken, a dealt sign stands as its marked copy, and its vanilla twin
//! from the load after (`place`).

use anyhow::{Context, Result};
use ounce_formats::Byml;
use ounce_romfs::{ActorPack, Romfs};

use crate::checks::Filler;
use crate::checks::{
    DYNAMIC, GYAML, ItemCheck, actors, area_of, bancs, hash_of, is_child, room_of, str_field,
};
use crate::gifts;
use crate::known::{Name, actor, field, flow};
use crate::per_dump::PerDump;

mod event;
mod place;
#[cfg(test)]
mod tests;

pub use event::{give, rows};
pub use place::place;

/// Every sign actor Link can read.
pub const SIGNS: [&Name; 21] = [
    actor::LAND_HRL_CITY_SHOP_SIGN_A_01,
    actor::LAND_KAKARIKO_SHOP_SIGN_A_02,
    actor::LAND_LON_LON_DOOR_SIGN_A_01,
    actor::OBJ_DEATH_MT_CRATER_SIGNBOARD_A_01,
    actor::OBJ_DEATH_MT_TRAIL_SIGNBOARD_A_01,
    actor::OBJ_GUIDE_POST_A_01,
    actor::OBJ_GUIDE_POST_A_02,
    actor::OBJ_HRL_CITY_SIGN_BOARD_A_01,
    actor::OBJ_HRL_FIELD_STONE_SIGN_BOARD_A_01,
    actor::OBJ_HRL_FIELD_STONE_SIGN_BOARD_A_02,
    actor::OBJ_KOKIRI_SIGNBOARD_A_01,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_02,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_03,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_04,
    actor::OBJ_LAKE_HRL_SIGN_BOARD_A_01,
    actor::OBJ_SHOP_SIGN_BOARD_A_01,
    actor::OBJ_SHOP_SIGN_BOARD_A_02,
    actor::OBJ_SIGN_BOARD_A_01,
    actor::OBJ_ZORA_GUIDE_POST_A_01,
    actor::OBJ_ZORA_GUIDE_POST_A_02,
    actor::OBJ_ZORA_SIGN_BOARD_A_01,
];

/// What a sign brings to the pool.
pub const VANILLA: &Name = actor::OBJ_RUPEE_GREEN;
/// The row Goron City's puzzle signs read by, which stay as they are.
const PUZZLE: &Name = flow::SIGNBOARD_CHECK_GORON_CITY_SECRET_HOLE_00;
/// A placement's own row, and the switch saying it's used.
const OWN_ROW: &Name = field::EVENT_NAME_FROM_INSTANCE_PARAM;
const USE_OWN: &Name = field::IS_USE_EVENT_NAME_INSTANCE_PARAM;
/// The pack component naming a sign's row.
const PARAM: &Name = field::SIGN_BOARD_PARAM;

/// One readable sign's placement.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub actor: String,
    /// The Banc file, its child map's when both maps place it.
    pub file: String,
    pub hash: u64,
    pub room: Option<u32>,
    /// The `EventSetting` row its read runs in the vanilla game.
    pub row: String,
}

impl Sign {
    /// The GameData Bool set once its read gives its item.
    pub fn flag(&self) -> String {
        flag_name(self.hash)
    }

    /// The `EventSetting` row, and its entry, a dealt sign's read runs.
    pub fn event(&self) -> String {
        format!("Rando_SignRead_{}", self.hash)
    }
}

fn flag_name(hash: u64) -> String {
    format!("Rando_Sign_{hash}")
}

/// Whether `holder` is a sign's: one of [`SIGNS`].
pub fn is_holder(holder: &str) -> bool {
    SIGNS.iter().any(|s| *s == holder)
}

pub fn is_sign(check: &ItemCheck) -> bool {
    is_holder(&check.holder)
}

/// The Bool the sign `holder` placed as `hash` sets once read.
pub fn flag_at(holder: &str, hash: u64) -> Option<String> {
    is_holder(holder).then(|| flag_name(hash))
}

/// A placement's own row, when it reads by one.
fn own_row(actor: &Byml) -> Option<&str> {
    let dynamic = actor.as_map().ok()?.get(DYNAMIC)?;
    let used = dynamic.as_map().ok()?.get(USE_OWN.get());
    (used == Some(&Byml::Bool(true)))
        .then(|| str_field(dynamic, OWN_ROW))
        .flatten()
}

/// Every readable sign the game places but the puzzle's, once per hash.
/// Kept per dump: finding them reads every map.
pub fn find(romfs: &Romfs) -> Result<Vec<Sign>> {
    static KEPT: PerDump<Vec<Sign>> = PerDump::new();
    KEPT.get(romfs, || read(romfs))
}

fn read(romfs: &Romfs) -> Result<Vec<Sign>> {
    let mut packs = std::collections::HashMap::new();
    let mut signs: Vec<Sign> = Vec::new();
    for (file, doc) in bancs(romfs)? {
        let doc = doc?;
        for a in actors(&doc.root)? {
            let Some(name) = str_field(a, GYAML).filter(|g| is_holder(g)) else {
                continue;
            };
            let row = match own_row(a) {
                Some(row) => row.to_owned(),
                None => match packs.get(name) {
                    Some(row) => String::clone(row),
                    None => {
                        let pack = ActorPack::load(romfs, name)?;
                        let row = crate::standins::event_in(&pack, PARAM)?;
                        packs.insert(name.to_owned(), row.clone());
                        row
                    }
                },
            };
            if row == **PUZZLE {
                continue;
            }
            let sign = Sign {
                actor: name.to_owned(),
                file: file.clone(),
                hash: hash_of(a).context("a sign without a hash")?,
                room: room_of(a),
                row,
            };
            match signs.iter_mut().find(|s| s.hash == sign.hash) {
                Some(s) if is_child(&sign.file) && !is_child(&s.file) => *s = sign,
                Some(_) => {}
                None => signs.push(sign),
            }
        }
    }
    signs.sort_by_key(|s| s.hash);
    Ok(signs)
}

/// One check per sign.
pub fn checks(signs: &[Sign]) -> Vec<ItemCheck> {
    (signs.iter())
        .map(|s| ItemCheck {
            room: s.room,
            filler: Some(Filler::Signs),
            ..gifts::check(
                s.file.clone(),
                area_of(&s.file),
                s.hash,
                s.actor.clone(),
                VANILLA,
            )
        })
        .collect()
}

/// The sign checks a new game deals: all of them with the setting on.
pub fn dealt(romfs: &Romfs, on: bool) -> Result<Vec<ItemCheck>> {
    match on {
        true => Ok(checks(&find(romfs)?)),
        false => Ok(Vec::new()),
    }
}

/// The signs among `dealt`.
pub fn of(romfs: &Romfs, dealt: &[ItemCheck]) -> Result<Vec<Sign>> {
    let hashes: std::collections::HashSet<u64> = dealt
        .iter()
        .filter(|c| is_sign(c))
        .map(|c| c.hash)
        .collect();
    let all = find(romfs)?.into_iter();
    Ok(all.filter(|s| hashes.contains(&s.hash)).collect())
}
