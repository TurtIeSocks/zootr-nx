//! Locked overworld doors (locked overworld doors spec): with the setting
//! on, each shop and house door of the overworld opens from outside only
//! once Link holds its building's key, an item of our own in the pool. A
//! key is the small key in brass, its copy made as a map's is, under its
//! own name, so the game counts nothing. Its `IsGet`, which the game's own
//! grant sets, says Link holds it, and the doors' level logic reads that.

use anyhow::Result;
pub use front::door as front_door;
use ounce_formats::{Byml, Texture, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::Tables;
use crate::buildings::{ACTORS, BUILDINGS, Building, NAMES, is_key};
use crate::copies;
use crate::gamedata;
use crate::key_tints::SMALL_LOOK;
use crate::keys::SMALL;
use crate::known::Name;
use crate::made::{Made, owned};
use crate::paint::{self, Color, Host, Look};
use crate::rsdb::Tags;
use crate::settings::{NewGame, Setting};
use crate::text::{Copies, CopyLine, Says};

mod files;
mod front;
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
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = &'static str> + use<> {
    let on = locked(new_game);
    NAMES.into_iter().filter(move |_| on)
}

/// The keys `new_game` has no door for.
pub fn lacked(new_game: &NewGame) -> impl Iterator<Item = &'static Name> + use<> {
    let off = !locked(new_game);
    ACTORS.into_iter().filter(move |_| off)
}

/// The keys a seed writes: all with the doors locked, and any among
/// `items`, what its checks give or show.
fn made(new_game: &NewGame, items: &[&str]) -> Vec<&'static Building> {
    (BUILDINGS.iter())
        .filter(|b| locked(new_game) || items.contains(&b.actor))
        .collect()
}

/// `item`'s pack, if it's a building's key, built as [`write`] writes it.
fn copy_pack(romfs: &Romfs, item: &str) -> Result<Option<ActorPack>> {
    if !is_key(item) {
        return Ok(None);
    }
    let key = ActorPack::load(romfs, SMALL)?;
    copies::own_pack(&key, item, &LOOK.name(1)).map(Some)
}

/// Writes the model, and the pack and rows of each key of `names`.
fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    names: &[&str],
) -> Result<()> {
    let model = Host::read(romfs, &LOOK)?.paint(builder, 1, BRASS)?;
    let key = ActorPack::load(romfs, SMALL)?;
    for name in names {
        copies::copy(builder, tables, &key, name, &model, true)?;
    }
    tables.plain_deal(&owned(names))
}

/// Each key of `names`, saved as a small key's copy is: its `IsGet`.
fn game_data(root: &mut Byml, names: &[&str]) -> Result<()> {
    gamedata::join_structs(root, SMALL.get(), &owned(names))
}

/// Every key's icon: the small key's, in brass.
fn icon(romfs: &Romfs) -> Result<Texture> {
    let path = format!("{}{SMALL}.bntx.zs", crate::sprites::ICONS);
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

/// The text each key the seed has shows, in the small key's lines' places.
pub fn captions<'a>(new_game: &NewGame, items: impl Iterator<Item = &'a str>) -> Copies<'static> {
    let items: Vec<&str> = items.collect();
    let new = made(new_game, &items).into_iter().flat_map(|b| {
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
    names: || NAMES.to_vec(),
    in_seed: |new_game, items| {
        let made = made(new_game, items);
        made.iter().map(|b| b.actor).collect()
    },
    pack: |romfs, item, _| copy_pack(romfs, item),
    write,
    game_data: Some(game_data),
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
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::{At, Settings};
    use crate::world::Era;

    fn game(on: bool) -> NewGame {
        let settings = Settings::from([(Setting::LockOverworldDoors, on.into())]);
        NewGame::from_settings(&settings).unwrap()
    }

    #[test]
    fn the_keys_join_the_pool_only_with_the_doors_locked() {
        needs_names!();
        let keys = |g: &NewGame| {
            let added = crate::starter_bags::added(g);
            added.into_iter().filter(|i| is_key(i)).count()
        };
        let vanilla = NewGame::from_settings(&Settings::default()).unwrap();
        assert_eq!(keys(&vanilla), 0);
        assert_eq!(keys(&game(false)), 0);
        assert_eq!(keys(&game(true)), COUNT);
        assert!(vanilla.on.has(At::Off(Setting::LockOverworldDoors)));
    }

    /// A seed writes the keys it deals, and one a plando placed or another
    /// player's item shows.
    #[test]
    fn a_seed_writes_only_the_keys_it_has() {
        needs_names!();
        let off = game(false);
        assert!((OURS.in_seed)(&off, &[]).is_empty());
        let placed = (OURS.in_seed)(&off, &[NAMES[3], "Item_Fake"]);
        assert_eq!(placed, [NAMES[3]]);
        assert_eq!((OURS.in_seed)(&game(true), &[NAMES[3]]).len(), COUNT);
    }

    #[test]
    fn every_key_is_ours_and_its_model_as_long_as_the_small_keys() {
        needs_names!();
        for (b, actor) in BUILDINGS.iter().zip(ACTORS) {
            assert!(is_ours(b.actor) && b.actor.starts_with(MADE));
            assert_eq!(actor.get(), b.actor);
        }
        assert_eq!(LOOK.name(1).len(), LOOK.host.get().len());
    }

    /// Each door's word is met with the doors unlocked, and with them
    /// locked by its own key alone, at either age.
    #[test]
    fn each_door_asks_its_own_key() {
        needs_names!();
        let book = Book::load().unwrap();
        for b in &BUILDINGS {
            let met = |on: bool, have: &Have, era: Era| {
                let need = book.resolve(b.word(), &Ctx::unrolled(&game(on))).unwrap();
                need.met(have, era)
            };
            let (mut own, mut others) = (Have::default(), Have::default());
            own.add(b.actor);
            (NAMES.iter())
                .filter(|n| **n != b.actor)
                .for_each(|n| others.add(n));
            for era in [Era::Child, Era::Adult] {
                assert!(met(false, &Have::default(), era), "{}", b.item);
                assert!(!met(true, &others, era), "{}", b.item);
                assert!(met(true, &own, era), "{}", b.item);
            }
        }
    }

    #[test]
    fn every_key_writes_its_pack_in_brass() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-door-keys");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables, &NAMES).unwrap();
        builder.finish().unwrap();
        for name in NAMES {
            let pack = made_pack(&romfs, name, &Default::default()).unwrap();
            let pack = pack.unwrap_or_else(|| panic!("no pack for {name}"));
            let path = crate::actors::path_of(&pack, MODEL).unwrap();
            let info = crate::actors::resolved(&pack, &path).unwrap();
            let shown = info.get(crate::known::field::FMDB_NAME.get()).unwrap();
            assert_eq!(*shown.as_string().unwrap(), LOOK.name(1));
        }
    }
}
