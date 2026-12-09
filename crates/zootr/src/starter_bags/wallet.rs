//! The Kokiri Wallet shuffled (starting abilities spec): a new game holds
//! no wallet, and the wallet is an item of our own, dealt like any other.
//!
//! With the rupee slot empty, rupees cap at the game's Kokiri Wallet row,
//! and that wallet's get never fills the slot (live, 2026-11-29). So the
//! opening empties the slot, the game's row holds nothing, and the item is
//! a copy of the Adult's Wallet showing the Kokiri Wallet: its get names
//! the copy in the slot, as the Adult's Wallet's names itself, and the
//! copy's row holds 200.

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, Byml, BymlDoc, BymlMap, ModBuilder, Romfs, Value};

use crate::copies::{self, Shows};
use crate::flows::{self, Rewrites};
use crate::game::POUCH_TABLE;
use crate::gamedata;
use crate::known::{Name, field, flag, flow, hash, item};
use crate::standins::{
    COMPONENTS, TABLE, Tables, clone_pack, component, components, doc, path_of, raw, reference,
    renamed, with_ref, write_clone,
};
use crate::text::{CopyLine, Says};
use crate::{spawn, starting};

pub const NAME: &str = "Item_Rando_KokiriWallet";
pub const WALLET: &Name = &Name(hash(NAME));

/// The wallet whose pack, rows and get the copy takes.
const LIKE: &Name = item::WALLET_MEDIUM;
/// The game's Kokiri Wallet: the model, icon and row the copy shows, and
/// the save entries a new game fills.
const SHOWS: &Name = item::WALLET_SMALL;

/// The pouch slot rupees are capped by.
pub const SLOT: &str = "Rupee";
/// What the Kokiri Wallet holds.
pub const CAP: i32 = 200;

/// The save entry naming the wallet Link holds.
pub fn slot_entry() -> String {
    format!("CurrentExpansionActor_{SLOT}")
}

/// The save entry counting the game's Kokiri Wallet.
fn stock_entry() -> String {
    format!("PouchData.{SHOWS}.{}", field::STOCK_NUM)
}

/// The opening's writes: the rupee slot emptied, the Kokiri Wallet's
/// count zeroed, and the rupees set to the start's `rupees`. A new game
/// is given the Kokiri Wallet before the opening, and with Full Wallets
/// the hook fills its 200 then (live, 2026-12-09).
fn opening_writes(rupees: i32) -> [(&'static str, String, Value); 3] {
    let int = flow::EVENT_TRIGGER_SET_GAME_DATA_INT.get();
    [
        (
            flow::EVENT_TRIGGER_SET_GAME_DATA_STRING64.get(),
            slot_entry(),
            flows::string(""),
        ),
        (int, stock_entry(), Value::Int(vec![0])),
        (
            int,
            flag::PLAYER_STATUS_CURRENT_RUPEE.get().into(),
            Value::Int(vec![rupees]),
        ),
    ]
}

/// Before the opening's autosave, empty the rupee slot and the Kokiri
/// Wallet's count a new game starts with, and set the start's `rupees`
/// back. Each is a copy of the gear timeline's String64 write, with its
/// action, name and value swapped.
pub fn take_in_opening(romfs: &Romfs, rewrites: &mut Rewrites, rupees: i32) -> Result<()> {
    let gear = flows::timeline(romfs, spawn::GEAR)?;
    let (actor, _, params) = spawn::event(
        &gear,
        flow::EVENT_TRIGGER_SET_GAME_DATA_STRING64,
        (
            field::GAME_DATA_NAME,
            flag::PLAYER_STATUS_ANOTHER_ERA_EQUIP_WEAPON.get(),
        ),
    )?;
    let events = (opening_writes(rupees).into_iter())
        .map(|(action, name, value)| {
            let mut p = params.clone();
            flows::set(&mut p, field::GAME_DATA_NAME, flows::string(&name))?;
            flows::set(&mut p, field::VALUE, value)?;
            Ok((actor, action, p))
        })
        .collect::<Result<_>>()?;
    flows::edit(romfs, rewrites, starting::OPENING, |flow| {
        starting::before_save(flow, events)
    })
}

/// The Kokiri Wallet's model, and its row's model facts.
fn shows() -> Shows<'static> {
    Shows {
        like: SHOWS.get(),
        project: SHOWS.get().into(),
        fmdb: SHOWS.get().into(),
        poses: None,
    }
}

/// The copy's files over the Adult's Wallet's pack: its own actor, model
/// info and pouch content, as [`copies::copied_showing`] makes them, and a
/// GameParameterTable naming an expansion of its own that holds 200.
fn files(medium: &ActorPack) -> Result<Vec<(String, BymlDoc, String)>> {
    let mut files = copies::copied_showing(medium, NAME, &shows())?;
    let parse = |at: &str| -> Result<(BymlDoc, BymlMap)> {
        let d = BymlDoc::parse(&raw(medium, at)?)?;
        let m = d.root.as_map()?.clone();
        Ok((d, m))
    };
    let table_like = path_of(medium, TABLE)?;
    let (table_doc, mut table) = parse(&table_like)?;
    let cap_like = expansion(&table)?;
    let (cap_doc, mut cap) = parse(&cap_like)?;
    cap.insert(field::MAX_NUM.get().into(), Byml::I32(CAP));
    let cap_at = renamed(&cap_like, NAME);
    let mut refs = components(&table)?;
    refs.insert(
        field::EXPANSION_MAX_NUM_ACTOR.get().into(),
        reference(&cap_at),
    );
    table.insert(COMPONENTS.into(), Byml::Map(refs));
    let table_at = renamed(&table_like, NAME);
    let (_, actor, _) = files.first_mut().context("no actor")?;
    *actor = doc(with_ref(actor.root.as_map()?, TABLE, &table_at)?, actor);
    files.extend([
        (cap_at, doc(cap, &cap_doc), cap_like),
        (table_at, doc(table, &table_doc), table_like),
    ]);
    Ok(files)
}

/// The ExpansionMaxNumActor file a GameParameterTable `table` names.
fn expansion(table: &BymlMap) -> Result<String> {
    let r = component(table, field::EXPANSION_MAX_NUM_ACTOR.get());
    Ok(ounce_formats::pack_path(
        &r.context("no ExpansionMaxNumActor")?,
    ))
}

/// Whether `item` is the Kokiri Wallet, whose pack the seed writes.
pub fn is_wallet(item: &str) -> bool {
    item == NAME
}

/// The label naming the Kokiri Wallet: its pack lives only in the seed,
/// and it answers to its own name.
pub fn name_label(item: &str) -> Option<String> {
    is_wallet(item).then(|| copies::label(NAME))
}

/// `item`'s pack if it's the Kokiri Wallet, as [`write`] builds it.
pub fn copy_pack(romfs: &Romfs, item: &str) -> Result<Option<ActorPack>> {
    if !is_wallet(item) {
        return Ok(None);
    }
    let medium = ActorPack::load(romfs, LIKE)?;
    clone_pack(&medium, NAME, files(&medium)?).map(Some)
}

/// Its `IsGet` and pouch count, as the Adult's Wallet's.
pub fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::copy_item(root, LIKE.get(), NAME)
}

/// The icon the copy shows, the Kokiri Wallet's, and where it goes.
fn icons() -> [String; 2] {
    let own = format!("{}{NAME}.bntx.zs", crate::sprites::ICONS);
    [crate::sprites::KOKIRI_WALLET_ICON.into(), own]
}

/// With the wallet shuffled: the copy's pack, rows and icon, and the
/// game's Kokiri Wallet row holding nothing, so an empty slot holds no
/// rupees. The opening's half is [`take_in_opening`].
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let medium = ActorPack::load(romfs, LIKE)?;
    write_clone(builder, &medium, NAME, files(&medium)?)?;
    rows(tables)?;
    let table = copies::with_menu_row(&builder.read(POUCH_TABLE)?, SHOWS.get(), NAME, true, None)?;
    builder.write(POUCH_TABLE, &table)?;
    let [like, own] = icons();
    builder
        .add(&own, &romfs.read(&like)?, &like)
        .context("the Kokiri Wallet's icon")
}

/// The copy's name and pause menu caption: the Kokiri Wallet's own, in
/// every language. Its get lines are `starter_bags`' `GET_TEXT`.
pub fn text() -> [CopyLine; 2] {
    ["_Name", "_Caption"].map(|part| CopyLine {
        label: format!("{NAME}{part}"),
        sources: vec![format!("{SHOWS}{part}")],
        says: Says::Source,
    })
}

/// The copy's rows, the Adult's Wallet's showing the Kokiri Wallet and
/// holding 200, and the game's Kokiri Wallet row holding nothing.
pub fn rows(tables: &mut Tables) -> Result<()> {
    tables.copy_item(NAME, LIKE)?;
    tables.name_itself(NAME)?;
    let shows = shows();
    tables.show_at(NAME, shows.like, &shows.project, &shows.fmdb)?;
    let rows = tables.edit_pouch(|row| {
        let id = row
            .get(crate::rsdb::ROW_ID)
            .and_then(|v| v.as_string().ok());
        let cap = match id.map(|s| s.as_str()) {
            Some(NAME) => CAP,
            Some(id) if id == SHOWS.get() => 0,
            _ => return false,
        };
        row.insert(field::AFTER_EXPANSION_MAX_NUM.get().into(), Byml::I32(cap));
        true
    })?;
    ensure!(rows == 2, "{rows} Kokiri Wallet rows");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::MADE;
    use ounce_formats::murmur3;

    #[test]
    fn the_slot_and_count_are_the_save_entries_a_new_game_fills() {
        needs_names!();
        let hash = |s: &str| murmur3(s.as_bytes());
        // As `zootr save show` reads a fresh save (2026-11-29).
        assert_eq!(hash(&slot_entry()), 0x3e42affa);
        assert_eq!(hash(&stock_entry()), 0x1d74617e);
    }

    #[test]
    fn the_opening_sets_the_start_s_rupees_over_the_wallet_s_fill() {
        let rupees = |n| {
            let writes = opening_writes(n);
            let at = (writes.iter())
                .find(|(_, name, _)| name == flag::PLAYER_STATUS_CURRENT_RUPEE.get());
            at.map(|(action, _, value)| (*action, value.clone()))
        };
        let int = flow::EVENT_TRIGGER_SET_GAME_DATA_INT.get();
        assert_eq!(rupees(0), Some((int, Value::Int(vec![0]))));
        assert_eq!(rupees(500), Some((int, Value::Int(vec![500]))));
    }

    #[test]
    fn the_copy_is_named_as_the_seed_names_its_own() {
        assert!(NAME.starts_with(MADE));
    }

    #[test]
    fn the_wallet_pack_shows_the_kokiri_wallet_and_holds_200() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let wallet = copy_pack(&romfs, NAME).unwrap().unwrap();
        assert!(copy_pack(&romfs, LIKE.get()).unwrap().is_none());
        let info = wallet.resolve(&path_of(&wallet, field::MODEL_INFO_REF).unwrap());
        let info = info.unwrap().unwrap();
        let fmdb =
            (info.get(&**field::FMDB_NAME)).and_then(|f| f.as_string().ok().map(|s| s.as_str()));
        assert_eq!(fmdb, Some(SHOWS.get()));
        let table = wallet.resolve(&path_of(&wallet, TABLE).unwrap());
        let cap_at = expansion(&table.unwrap().unwrap()).unwrap();
        let cap = wallet.resolve(&cap_at).unwrap().unwrap();
        assert_eq!(cap.get(&**field::MAX_NUM), Some(&Byml::I32(CAP)));
        assert!(romfs.read(&icons()[0]).is_ok());
    }

    #[test]
    fn the_pause_menu_lists_the_copy_after_the_kokiri_wallet() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = romfs.read(POUCH_TABLE).unwrap();
        let table = copies::with_menu_row(&table, SHOWS.get(), NAME, true, None).unwrap();
        let mut root = BymlDoc::parse(&table).unwrap().root;
        let rows = crate::ageless::rows(&mut root).unwrap();
        let names: Vec<_> = rows
            .iter()
            .filter_map(|r| crate::ageless::name(r))
            .collect();
        let at = names.iter().position(|n| *n == SHOWS.get()).unwrap();
        assert_eq!(names[at + 1], NAME);
    }
}
