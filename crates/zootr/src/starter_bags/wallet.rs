//! The Kokiri Wallet shuffled (starting abilities spec): a new game holds
//! no wallet, rupees stop falling back to it, and the wallet is an item
//! with a pack and get of its own.
//!
//! A new game names the Kokiri Wallet as its rupee bag, and with none
//! named, each rupee's `SmallBagActor` (the same wallet) still caps it at
//! 200 (live, 2026-11-29). So the opening empties the slot and every
//! rupee loses its `SmallBagActor`.

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, Byml, BymlDoc, BymlMap, ModBuilder, Romfs, Value};

use super::{pouch_param, take_get};
use crate::flows::{self, Rewrites};
use crate::known::{Name, actor, field, flag, flow, item};
use crate::standins::{
    Tables, actor_path, clone_pack, cloned, doc, path_of, raw, reference, renamed, with_ref,
};
use crate::{spawn, starting};

/// The pouch slot rupees are capped by.
pub const SLOT: &str = "Rupee";
/// What the Kokiri Wallet holds.
pub const CAP: i32 = 200;

/// The packs carrying the rupees' pouch param, which names the wallet as
/// their `SmallBagActor`.
const PACKS: [&Name; 11] = [
    actor::OBJ_RUPEE_GREEN,
    actor::OBJ_RUPEE_BLUE,
    actor::OBJ_RUPEE_RED,
    actor::OBJ_RUPEE_PURPLE,
    actor::OBJ_RUPEE_GOLD,
    actor::T_BOX_RUPEE_GREEN,
    actor::T_BOX_RUPEE_BLUE,
    actor::T_BOX_RUPEE_RED,
    actor::T_BOX_RUPEE_PURPLE,
    actor::T_BOX_RUPEE_GOLD,
    actor::OBJ_MINI_GAME_CHOICE_TREASURE_HIT_PRIZE,
];
/// The rupees' shared pouch param.
const PARAM: &str = "RupeeDefault";

/// The save entry naming the wallet Link holds.
pub fn slot_entry() -> String {
    format!("CurrentExpansionActor_{SLOT}")
}

/// The save entry counting the Kokiri Wallet Link holds.
fn stock_entry() -> String {
    format!("PouchData.{}.{}", item::WALLET_SMALL, field::STOCK_NUM)
}

/// Whether `map` is capped by the rupee slot and falls back to a wallet.
fn falls_back(map: &BymlMap) -> bool {
    let slot = map.get(&**field::MAX_NUM_GAME_DATA);
    slot.and_then(|s| s.as_string().ok())
        .is_some_and(|s| s == SLOT)
        && map.contains_key(&**field::SMALL_BAG_ACTOR)
}

/// Every rupee row and param without its fallback wallet.
fn no_fallback(builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let rows = tables.edit_pouch(|row| {
        let hit = falls_back(row);
        if hit {
            row.remove(&**field::SMALL_BAG_ACTOR);
        }
        hit
    })?;
    ensure!(rows > 0, "no rupee row falls back to a wallet");
    let packs: Vec<&str> = PACKS.iter().map(|p| &***p).collect();
    builder.edit_param(&packs, &pouch_param(PARAM), |param| {
        let mut doc = BymlDoc::parse(param)?;
        let map = doc.root.as_mut_map()?;
        ensure!(falls_back(map), "{PARAM} falls back to no wallet");
        map.remove(&**field::SMALL_BAG_ACTOR);
        Ok(doc.to_binary())
    })
}

/// Before the opening's autosave, empty the rupee slot and the Kokiri
/// Wallet's count a new game starts with. Both are copies of the gear
/// timeline's String64 write, the count's turned into an Int write.
pub fn take_in_opening(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let gear = flows::timeline(romfs, spawn::GEAR)?;
    let (actor, action, params) = spawn::event(
        &gear,
        flow::EVENT_TRIGGER_SET_GAME_DATA_STRING64,
        (
            field::GAME_DATA_NAME,
            flag::PLAYER_STATUS_ANOTHER_ERA_EQUIP_WEAPON.get(),
        ),
    )?;
    let set = |name: &str, value: Value| -> Result<_> {
        let mut p = params.clone();
        flows::set(&mut p, field::GAME_DATA_NAME, flows::string(name))?;
        flows::set(&mut p, field::VALUE, value)?;
        Ok(p)
    };
    let events = vec![
        (actor, action, set(&slot_entry(), flows::string(""))?),
        (
            actor,
            flow::EVENT_TRIGGER_SET_GAME_DATA_INT.get(),
            set(&stock_entry(), Value::Int(vec![0]))?,
        ),
    ];
    flows::edit(romfs, rewrites, starting::OPENING, |flow| {
        starting::before_save(flow, events)
    })
}

/// The Adult's Wallet's pack (which carries the Kokiri Wallet's ActorParam
/// as its parent's) as the Kokiri Wallet's, its param spawned like the
/// Adult's Wallet so a chest can hold it. With the param's old and new
/// sizes.
fn base(medium: &ActorPack) -> Result<(ActorPack, [usize; 2])> {
    let name = item::WALLET_SMALL.get();
    let at = actor_path(name);
    let old = raw(medium, &at)?;
    let d = BymlDoc::parse(&old)?;
    let setting = path_of(medium, field::PRE_ACTOR_SETTING_REF)?;
    let actor = with_ref(d.root.as_map()?, field::PRE_ACTOR_SETTING_REF, &setting)?;
    let actor = doc(actor, &d).to_binary();
    let sizes = [old.len(), actor.len()];
    let mut writer = medium.writer();
    writer.add_file(at, actor);
    Ok((ActorPack::from_bytes(name, writer.to_binary())?, sizes))
}

/// The files the Kokiri Wallet's param names and no pack holds, each with
/// the Adult's Wallet's file it copies: its model's info (the Kokiri
/// Wallet's own model, which the game ships), its icon capture, and its
/// cap of 200.
fn files(medium: &ActorPack) -> Result<Vec<(String, BymlDoc, String)>> {
    let name = item::WALLET_SMALL.get();
    let parse = |at: &str| -> Result<(BymlDoc, BymlMap)> {
        let d = BymlDoc::parse(&raw(medium, at)?)?;
        let m = d.root.as_map()?.clone();
        Ok((d, m))
    };
    let mut files = Vec::new();
    let mut add = |like: String, map: BymlMap, like_doc: &BymlDoc| {
        files.push((renamed(&like, name), doc(map, like_doc), like));
    };
    let info_like = path_of(medium, field::MODEL_INFO_REF)?;
    let (info_doc, mut info) = parse(&info_like)?;
    for key in [field::FMDB_NAME, field::MODEL_PROJECT_NAME] {
        info.insert(key.get().into(), Byml::String(name.into()));
    }
    add(info_like, info, &info_doc);
    let capture_like = path_of(medium, field::CAPTURE_REF)?;
    let (capture_doc, capture) = parse(&capture_like)?;
    add(capture_like, capture, &capture_doc);
    let table_like = path_of(medium, field::GAME_PARAMETER_TABLE_REF)?;
    let (table_doc, mut table) = parse(&table_like)?;
    let cap_like = expansion(&table)?;
    let (cap_doc, mut cap) = parse(&cap_like)?;
    cap.insert(field::MAX_NUM.get().into(), Byml::I32(CAP));
    let mut refs = crate::standins::components(&table)?;
    let cap_ref = reference(&renamed(&cap_like, name));
    refs.insert(field::EXPANSION_MAX_NUM_ACTOR.get().into(), cap_ref);
    table.insert(crate::standins::COMPONENTS.into(), Byml::Map(refs));
    add(cap_like, cap, &cap_doc);
    add(table_like, table, &table_doc);
    Ok(files)
}

/// Whether `item` is the Kokiri Wallet, whose pack the seed writes.
pub fn is_wallet(item: &str) -> bool {
    item == item::WALLET_SMALL.get()
}

/// `item`'s pack if it's the Kokiri Wallet, as [`write`] builds it before
/// its get.
pub fn copy_pack(romfs: &Romfs, item: &str) -> Result<Option<ActorPack>> {
    if !is_wallet(item) {
        return Ok(None);
    }
    let medium = ActorPack::load(romfs, item::WALLET_MEDIUM)?;
    let (base, _) = base(&medium)?;
    clone_pack(&base, item, files(&medium)?).map(Some)
}

/// The ExpansionMaxNumActor file a GameParameterTable `table` names.
fn expansion(table: &BymlMap) -> Result<String> {
    let refs = crate::standins::components(table)?;
    let r = refs.get(&**field::EXPANSION_MAX_NUM_ACTOR);
    let r = r
        .and_then(|r| r.as_string().ok())
        .context("no ExpansionMaxNumActor")?;
    Ok(ounce_formats::pack_path(r))
}

/// With the wallet shuffled: rupees need it, a new game lacks it, and it
/// has a pack and get to be dealt like any item.
/// The opening's half is [`take_in_opening`].
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    no_fallback(builder, tables)?;
    let name = item::WALLET_SMALL.get();
    let medium = ActorPack::load(romfs, item::WALLET_MEDIUM)?;
    let large = ActorPack::load(romfs, item::WALLET_LARGE)?;
    let (base, [old, new]) = base(&medium)?;
    let at = actor_path(name);
    builder.resize_like(&at, old, new, &at, old)?;
    let (small, added) = cloned(&base, files(&medium)?)?;
    for (path, like, like_size, size) in &added {
        builder.add_entry(path, like, *like_size, *size)?;
    }
    let small = ActorPack::from_bytes(name, small)?;
    take_get(builder, &small, [&medium, &large], Some(&medium.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slot_and_count_are_the_save_entries_a_new_game_fills() {
        needs_names!();
        let hash = |s: &str| ounce_formats::murmur3(s.as_bytes());
        // As `zootr save show` reads a fresh save (2026-11-29).
        assert_eq!(hash(&slot_entry()), 0x3e42affa);
        assert_eq!(hash(&stock_entry()), 0x1d74617e);
    }

    #[test]
    fn every_rupee_falls_back_to_the_wallet_until_the_seed_strips_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for p in PACKS {
            let pack = ActorPack::load(&romfs, p).unwrap();
            let map = BymlDoc::parse(&raw(&pack, &pouch_param(PARAM)).unwrap())
                .unwrap()
                .root
                .as_map()
                .unwrap()
                .clone();
            assert!(falls_back(&map), "{p}");
        }
    }

    #[test]
    fn the_wallet_pack_shows_its_own_model_and_holds_200() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let small = copy_pack(&romfs, item::WALLET_SMALL).unwrap().unwrap();
        assert!(copy_pack(&romfs, item::WALLET_MEDIUM).unwrap().is_none());
        let info = small.resolve(&path_of(&small, field::MODEL_INFO_REF).unwrap());
        let info = info.unwrap().unwrap();
        let fmdb =
            (info.get(&**field::FMDB_NAME)).and_then(|f| f.as_string().ok().map(|s| s.as_str()));
        assert_eq!(fmdb, Some(item::WALLET_SMALL.get()));
        let table = small.resolve(&path_of(&small, field::GAME_PARAMETER_TABLE_REF).unwrap());
        let cap_at = expansion(&table.unwrap().unwrap()).unwrap();
        let cap = small.resolve(&cap_at).unwrap().unwrap();
        assert_eq!(cap.get(&**field::MAX_NUM), Some(&Byml::I32(CAP)));
    }
}
