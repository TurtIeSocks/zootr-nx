//! Locked overworld doors (locked overworld doors spec): with the setting
//! on, each shop and house door of the overworld opens from outside only
//! once Link holds its building's key, an item of our own in the pool. A
//! key is the small key in brass, its copy made as a map's is, under its
//! own name, so the game counts nothing. Its `IsGet`, which the game's own
//! grant sets, says Link holds it, and the doors' level logic reads that.

use anyhow::Result;
use ounce_formats::{Byml, Texture, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::Tables;
use crate::buildings::{ACTORS, BUILDINGS, is_key, need};
use crate::copies::{self, AnswersTo};
use crate::gamedata;
use crate::key_tints::SMALL_LOOK;
use crate::keys::SMALL;
use crate::known::ItemName;
use crate::made::Made;
use crate::paint::{self, Color, Host, Look};
use crate::placed::Placement;
use crate::rsdb::Tags;
use crate::settings::{NewGame, Setting};
use crate::text::{Copies, CopyLine, Says};

mod files;
mod front;
mod kokiri;
pub mod lines;
mod locks;
mod logic;

/// Every key's model: the small key's, in brass.
pub(crate) static LOOK: Look = Look {
    copy: "Obj_Rando_DoorKey_",
    ..SMALL_LOOK
};
const BRASS: Color = [200, 150, 70];

/// Whether `new_game` locks the doors.
pub fn locked(new_game: &NewGame) -> bool {
    new_game.on.has(Setting::LockOverworldDoors)
}

/// The keys `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<> {
    let on = locked(new_game);
    ACTORS.into_iter().filter(move |_| on)
}

/// The keys `new_game` has no door for.
pub fn lacked(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<> {
    let off = !locked(new_game);
    ACTORS.into_iter().filter(move |_| off)
}

/// The keys a seed writes: all with the doors locked, and any among
/// `items`, what its checks give or show.
fn made(new_game: &NewGame, items: &[ItemName]) -> Vec<ItemName> {
    let on = locked(new_game);
    (ACTORS.into_iter().copied())
        .filter(|key| on || items.contains(key))
        .collect()
}

/// `item`'s pack, if it's a building's key, built as [`write()`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    if !is_key(item) {
        return Ok(None);
    }
    let key = ActorPack::load(romfs, SMALL)?;
    copies::own_pack(&key, item, &LOOK.name(1)).map(Some)
}

/// Writes the model, and the pack and rows of each of `keys`.
fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    keys: &[ItemName],
) -> Result<()> {
    let model = Host::read(romfs, &LOOK)?.paint(builder, 1, BRASS)?;
    let key = ActorPack::load(romfs, SMALL)?;
    for item in keys {
        copies::copy(builder, tables, &key, item, &model, AnswersTo::Itself)?;
    }
    tables.plain_deal(keys)
}

/// Each of `keys`, saved as a small key's copy is: its `IsGet`.
fn game_data(root: &mut Byml, keys: &[ItemName]) -> Result<()> {
    gamedata::join_structs(root, SMALL, keys)
}

/// Every key's icon: the small key's, in brass.
fn icon(romfs: &Romfs) -> Result<Texture> {
    let path = crate::paths::icon_path(SMALL);
    let mut small = top_level(&romfs.read(&path)?)?;
    paint::tint(&mut small.rgba, BRASS);
    Ok(small)
}

/// Writes the doors' level logic, with the doors locked.
pub fn write_logic(romfs: &Romfs, builder: &mut ModBuilder, new_game: &NewGame) -> Result<()> {
    if locked(new_game) {
        logic::write(romfs, builder)?;
    }
    Ok(())
}

/// Writes the lockable doors, with the doors locked.
pub fn write_doors(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    tags: &mut Tags,
    new_game: &NewGame,
) -> Result<()> {
    if locked(new_game) {
        locks::write(romfs, builder, tables, tags)?;
        front::clear(builder)?;
    }
    Ok(())
}

/// Locks the building doors in `root`, the map `rel`, with the doors
/// locked. Returns whether it changed.
pub fn place(romfs: &Romfs, rel: &str, root: &mut Byml, new_game: &NewGame) -> Result<bool> {
    Ok(locked(new_game) && locks::place(romfs, rel, root)?)
}

/// The doors a key locks among `placed`, a map's placements as the game has
/// them, each posed as a seed hangs it, and the ones a seed adds.
pub fn hung(placed: &[Placement]) -> Vec<Placement> {
    let mut doors: Vec<Placement> = (placed.iter())
        .filter(|p| p.hash.is_some_and(|h| need(h).is_some()))
        .cloned()
        .collect();
    kokiri::shut(&mut doors, placed);
    doors.extend(front::door(placed));
    doors
}

/// The text each of `keys` shows, in the small key's lines' places.
fn captions(keys: &[ItemName]) -> Copies<'static> {
    let buildings = BUILDINGS.iter().filter(|b| keys.contains(b.actor));
    let new = buildings.flat_map(|b| {
        let lines = [
            b.english.to_owned(),
            format!("You got {}!", b.called()),
            format!("It unlocks {}.", b.unlocks),
        ];
        CopyLine::get_text(b.actor, SMALL, lines.map(Says::Text))
    });
    Copies::of_items(new)
}

/// The buildings' keys.
pub static OURS: Made = Made {
    items: || ACTORS.map(|key| *key).to_vec(),
    in_seed: made,
    pack: |romfs, item, _| copy_pack(romfs, item),
    write,
    game_data: Some(game_data),
    captions: Some(|_, keys| captions(keys)),
    icon: Some(|romfs, _| icon(romfs)),
    models: None,
    looks: &[(&LOOK, None)],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::MODEL;
    use crate::buildings::COUNT;
    use crate::copies::MADE;
    use crate::game::dev_dump;
    use crate::known::is_ours;
    use crate::made::made_pack;
    use crate::settings::Settings;

    fn game(on: bool) -> NewGame {
        let settings = Settings::from([(Setting::LockOverworldDoors, on.into())]);
        NewGame::from_settings(&settings).unwrap()
    }

    /// A seed writes the keys it deals, and one a plando placed or another
    /// player's item shows.
    #[test]
    fn a_seed_writes_only_the_keys_it_has() {
        needs_names!();
        let off = game(false);
        assert!((OURS.in_seed)(&off, &[]).is_empty());
        let key = *ACTORS[3];
        let placed = (OURS.in_seed)(&off, &[key, ItemName::of("Item_Fake")]);
        assert_eq!(placed, [key]);
        assert_eq!((OURS.in_seed)(&game(true), &[key]).len(), COUNT);
    }

    #[test]
    fn every_key_is_ours_and_its_model_as_long_as_the_small_keys() {
        needs_names!();
        for key in ACTORS {
            assert!(is_ours(key) && key.starts_with(MADE));
        }
        assert_eq!(LOOK.name(1).len(), LOOK.host.get().len());
    }

    #[test]
    fn every_key_writes_its_pack_in_brass() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-door-keys");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables, &(OURS.items)()).unwrap();
        builder.finish().unwrap();
        for name in ACTORS {
            let pack = made_pack(&romfs, name, &Default::default()).unwrap();
            let pack = pack.unwrap_or_else(|| panic!("no pack for {name}"));
            let path = crate::actors::path_of(&pack, MODEL).unwrap();
            let info = crate::actors::resolved(&pack, &path).unwrap();
            let shown = info.get(crate::known::field::FMDB_NAME.get()).unwrap();
            assert_eq!(*shown.as_string().unwrap(), LOOK.name(1));
        }
    }
}
