//! The signs, plaques, tablets and stones Link can read, each placement one
//! check, and the `EventSetting` row each reads by: the one its placement
//! names, or its pack's. Goron City's cut-the-right-signs puzzle isn't among
//! them, nor are the royal family's headstone, whose read opens their tomb,
//! and the poem in it, Sun's Song's own check. What a dealt sign's read runs
//! instead is `signs`'.

use anyhow::{Context, Result};
use oot_api::Placement;
use ounce_formats::{Byml, Fields};
use ounce_romfs::{ActorPack, Romfs};

use crate::checks::{
    self, DYNAMIC, Filler, GYAML, ItemCheck, actors, area_of, bancs, hash_of, is_child, room_of,
    str_field,
};
use crate::known::{ActorName, AreaName, FlowName, ItemName, Name, actor, field, flow, item};
use crate::per_dump::PerDump;
use crate::world::{Presence, presence_of};

/// Every sign actor Link can read.
pub const SIGNS: [&ActorName; 42] = [
    actor::LAND_HRL_CITY_SHOP_SIGN_A_01,
    actor::LAND_KAKARIKO_SHOP_SIGN_A_02,
    actor::LAND_LON_LON_DOOR_SIGN_A_01,
    actor::LAND_ZORA_RIVER_ALTAR_A_02,
    actor::OBJ_DEATH_MT_CRATER_SIGNBOARD_A_01,
    actor::OBJ_DEATH_MT_TRAIL_SIGNBOARD_A_01,
    actor::OBJ_DODONGO_CAVE_STONE_TABLET_A_01,
    actor::OBJ_DODONGO_CAVE_STONE_TABLET_A_02,
    actor::OBJ_GERUDO_STONE_TABLET_A_01,
    actor::OBJ_GRAVEYARD_MONUMENT_A_01,
    actor::OBJ_GUIDE_POST_A_01,
    actor::OBJ_GUIDE_POST_A_02,
    actor::OBJ_HRL_CITY_SIGN_BOARD_A_01,
    actor::OBJ_HRL_FIELD_STONE_SIGN_BOARD_A_01,
    actor::OBJ_HRL_FIELD_STONE_SIGN_BOARD_A_02,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_01,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_02,
    actor::OBJ_KOKIRI_SIGNBOARD_A_01,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_02,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_03,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_04,
    actor::OBJ_LAKE_HRL_SIGN_BOARD_A_01,
    actor::OBJ_LAKE_HRL_STONE_TABLET_A_01,
    actor::OBJ_SHADOW_TEMPLE_AREA_START_A_01,
    actor::OBJ_SHADOW_TEMPLE_AREA_START_A_02,
    actor::OBJ_SHADOW_TEMPLE_STATUE_A_01,
    actor::OBJ_SHOP_SIGN_BOARD_A_01,
    actor::OBJ_SHOP_SIGN_BOARD_A_02,
    actor::OBJ_SIGN_BOARD_A_01,
    actor::OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_01,
    actor::OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_02,
    actor::OBJ_TIME_TEMPLE_SPIRIT_STONE_BASE_A_01,
    actor::OBJ_TOMBSTONE_A_02,
    actor::OBJ_WELL_MONUMENT_A_02,
    actor::OBJ_WELL_MONUMENT_A_03,
    actor::OBJ_WELL_MONUMENT_A_03_B,
    actor::OBJ_WELL_MONUMENT_A_04,
    actor::OBJ_WELL_MONUMENT_A_05,
    actor::OBJ_WELL_MONUMENT_A_06,
    actor::OBJ_ZORA_GUIDE_POST_A_01,
    actor::OBJ_ZORA_GUIDE_POST_A_02,
    actor::OBJ_ZORA_SIGN_BOARD_A_01,
];

/// The signs a sword cuts down.
const CUT: [&ActorName; 10] = [
    actor::OBJ_GUIDE_POST_A_01,
    actor::OBJ_GUIDE_POST_A_02,
    actor::OBJ_KOKIRI_SIGNBOARD_A_01,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_02,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_03,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_04,
    actor::OBJ_SIGN_BOARD_A_01,
    actor::OBJ_ZORA_GUIDE_POST_A_01,
    actor::OBJ_ZORA_GUIDE_POST_A_02,
    actor::OBJ_ZORA_SIGN_BOARD_A_01,
];

/// What a sign brings to the pool.
pub const VANILLA: &ItemName = item::OBJ_RUPEE_GREEN;
/// The row Goron City's puzzle signs read by, which stay as they are.
pub const PUZZLE: &FlowName = flow::SIGNBOARD_CHECK_GORON_CITY_SECRET_HOLE_00;
/// A placement's own row, and the switch saying it's used.
pub const OWN_ROW: &Name = field::EVENT_NAME_FROM_INSTANCE_PARAM;
pub const USE_OWN: &Name = field::IS_USE_EVENT_NAME_INSTANCE_PARAM;
/// The signs that never move but aren't marked [`checks::BAKED`]: their
/// maps' tiles hold their solid parts all the same.
const STILL: [&ActorName; 3] = [
    actor::OBJ_GERUDO_STONE_TABLET_A_01,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_01,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_02,
];
/// The pack component naming a sign's row.
const PARAM: &Name = field::SIGN_BOARD_PARAM;

/// One readable sign's placement.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub actor: String,
    /// The Banc file, its child map's when both maps place it.
    pub file: String,
    pub hash: u64,
    /// The check it counts as, whose Bool it sets (`links`).
    pub check: u64,
    pub room: Option<u32>,
    /// The `EventSetting` row its read runs in the vanilla game.
    pub row: String,
    /// The quest flag it stands by in the vanilla game, if any.
    pub gate: Option<Presence>,
    /// Whether it stands for good on a solid part its map's tiles hold.
    pub still: bool,
}

impl Sign {
    /// The GameData Bool set once its read gives its item.
    pub fn flag(&self) -> String {
        flag_name(self.check)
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

/// Whether `holder` is a sign a sword cuts down.
pub fn is_cut(holder: &str) -> bool {
    CUT.iter().any(|s| *s == holder)
}

/// Whether `check` is a sign's.
pub fn is_sign(check: &ItemCheck) -> bool {
    is_holder(&check.holder)
}

/// The Bools the signs add, one a check.
pub fn flags(signs: &[Sign]) -> impl Iterator<Item = String> {
    signs.iter().filter(|s| s.check == s.hash).map(Sign::flag)
}

/// The Bool the sign `holder` placed as `hash` sets once read.
pub fn flag_at(holder: &str, hash: u64) -> Option<String> {
    is_holder(holder).then(|| flag_name(hash))
}

/// A placement's own row, when it reads by one.
fn own_row(actor: &Byml) -> Option<&str> {
    let dynamic = actor.look(DYNAMIC)?;
    let used = dynamic.look(USE_OWN);
    (used == Some(&Byml::Bool(true)))
        .then(|| str_field(dynamic, OWN_ROW))
        .flatten()
}

/// Every readable sign the game places but the puzzle's and a loose copy of
/// the Temple of Time's altar, once per hash.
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
                        let row = crate::actors::event_in(&pack, PARAM)?;
                        packs.insert(name.to_owned(), row.clone());
                        row
                    }
                },
            };
            let hash = hash_of(a).context("a sign without a hash")?;
            if row == **PUZZLE || Placement::HFLooseTempleOfTimeAltar == hash {
                continue;
            }
            let gate = presence_of(a);
            let baked = a.look(checks::BAKED).is_some();
            let sign = Sign {
                still: gate.is_none() && (baked || STILL.iter().any(|s| **s == name)),
                actor: name.to_owned(),
                file: file.clone(),
                hash,
                check: hash,
                room: room_of(a),
                row,
                gate,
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
            ..checks::event_check(
                s.file.clone(),
                &AreaName::of(area_of(&s.file)),
                s.hash,
                s.actor.clone(),
                VANILLA,
            )
        })
        .collect()
}

/// The signs among `dealt`.
pub fn of(romfs: &Romfs, dealt: &[ItemCheck]) -> Result<Vec<Sign>> {
    let hashes: std::collections::HashSet<u64> = dealt
        .iter()
        .filter(|c| is_sign(c))
        .map(ItemCheck::placement)
        .collect();
    let all = find(romfs)?.into_iter();
    Ok(all.filter(|s| hashes.contains(&s.hash)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    fn signs() -> Option<Vec<Sign>> {
        Some(find(&dev_dump()?).unwrap())
    }

    #[test]
    fn every_readable_sign_but_the_puzzle_s_is_a_check() {
        let Some(signs) = signs() else { return };
        assert_eq!(
            signs.len(),
            147,
            "160 readable placements, less the puzzle's 12 and a loose altar"
        );
        assert!(signs.iter().all(|s| s.row != **PUZZLE));
        let hashes: std::collections::BTreeSet<u64> = signs.iter().map(|s| s.hash).collect();
        assert_eq!(hashes.len(), signs.len(), "one check per hash");
        // Every sign actor is placed somewhere readable.
        for a in SIGNS {
            assert!(signs.iter().any(|s| s.actor == *a), "{a}");
        }
        assert_eq!(checks(&signs).len(), signs.len());
    }

    /// A pack says it's cut by the graph that watches for the blow.
    #[test]
    fn the_signs_a_sword_cuts_run_its_graph() {
        let Some(romfs) = dev_dump() else { return };
        let cut = |name: &ActorName| {
            let pack = ActorPack::load(&romfs, name).unwrap();
            let graph = |file: &String| file.starts_with("AI/CuttableSignboard");
            pack.files().iter().any(graph)
        };
        let cuts: Vec<_> = SIGNS.into_iter().filter(|s| cut(s)).collect();
        assert_eq!(cuts, CUT);
    }

    #[test]
    fn the_setting_off_deals_no_sign() {
        let Some(romfs) = dev_dump() else { return };
        let new_game = crate::settings::NewGame::default();
        let dealt = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        assert!(of(&romfs, &dealt).unwrap().is_empty());
    }

    #[test]
    fn every_sign_has_an_optional_logic_rule() {
        let Some(signs) = signs() else { return };
        let book = crate::rules::Book::built_in().unwrap();
        let missing: Vec<String> = (signs.iter())
            .filter(|s| book.check(s.hash).is_none_or(|r| !r.optional))
            .map(|s| format!("{} ({}, room {:?})", s.hash, s.file, s.room))
            .collect();
        assert!(missing.is_empty(), "no optional rule: {missing:?}");
    }
}
