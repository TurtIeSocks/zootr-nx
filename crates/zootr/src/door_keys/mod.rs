//! Locked overworld doors (locked overworld doors spec): with the setting
//! on, each shop and house door of the overworld opens from outside only
//! once Link holds its building's key, an item of our own in the pool. A
//! key is the small key in brass, its copy made as a map's is, under its
//! own name, so the game counts nothing. Its `IsGet`, which the game's own
//! grant sets, says Link holds it, and the doors' level logic reads that.

use anyhow::{Result, ensure};
pub use files::FILES;
pub use front::door as front_door;
use ounce_formats::{ActorPack, Byml, ModBuilder, Romfs, Texture};

use crate::colors::paint::{self, Color};
use crate::copies::{self, POUCH_TEXT, TEXT_PARTS};
use crate::gamedata;
use crate::key_tints::SMALL_LOOK;
use crate::key_tints::paint::{Host, Look};
use crate::keys::SMALL;
use crate::known::{Name, hash};
use crate::rsdb::Tags;
use crate::rules::vocab::Item;
use crate::settings::{NewGame, Setting};
use crate::standins::Tables;
use crate::text::{Copies, CopyLine, Says};

pub mod doors;
mod files;
mod front;
pub mod lines;
mod locks;
mod logic;

use doors::{BUILDINGS, Building, COUNT};

static HASHES: [Name; COUNT] = {
    let mut names = [Name(0); COUNT];
    let mut i = 0;
    while i < COUNT {
        names[i] = Name(hash(BUILDINGS[i].actor));
        i += 1;
    }
    names
};

/// Each key's actor, in [`BUILDINGS`]' order.
pub const ACTORS: [&Name; COUNT] = {
    let mut actors = [&HASHES[0]; COUNT];
    let mut i = 0;
    while i < COUNT {
        actors[i] = &HASHES[i];
        i += 1;
    }
    actors
};

/// [`ACTORS`] as each key's only tier.
pub(crate) static TIERS: [[&Name; 1]; COUNT] = {
    let mut tiers = [[ACTORS[0]]; COUNT];
    let mut i = 0;
    while i < COUNT {
        tiers[i] = [ACTORS[i]];
        i += 1;
    }
    tiers
};

/// Each key's actor by name.
pub(crate) const NAMES: [&str; COUNT] = {
    let mut names = [""; COUNT];
    let mut i = 0;
    while i < COUNT {
        names[i] = BUILDINGS[i].actor;
        i += 1;
    }
    names
};

/// The actor of the building's key `item`.
pub(crate) const fn key(item: Item) -> &'static Name {
    let mut i = 0;
    while i < COUNT {
        if BUILDINGS[i].item as usize == item as usize {
            return ACTORS[i];
        }
        i += 1;
    }
    panic!("no building has this key")
}

/// Every key's model: the small key's, in brass.
pub(crate) static LOOK: Look = Look {
    copy: "Obj_Rando_DoorKey_",
    ..SMALL_LOOK
};
const BRASS: Color = [200, 150, 70];

/// The building `item` is the key of.
fn opened_by(item: &str) -> Option<&'static Building> {
    BUILDINGS.iter().find(|b| b.actor == item)
}

/// What the item list calls the building's key `item`.
pub fn english(item: &str) -> Option<&'static str> {
    opened_by(item).map(|b| b.english)
}

/// Whether `item` is a building's key.
pub fn is_key(item: &str) -> bool {
    opened_by(item).is_some()
}

/// The flag that says Link holds the key `actor`.
pub fn flag(actor: &str) -> String {
    format!("{}.{actor}", gamedata::IS_GET)
}

/// Whether `new_game` locks the doors.
pub fn locked(new_game: &NewGame) -> bool {
    new_game.on.contains(Setting::LockOverworldDoors.word())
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
fn made<'a>(new_game: &NewGame, items: impl Iterator<Item = &'a str>) -> Vec<&'static Building> {
    let placed: Vec<&str> = items.filter(|i| is_key(i)).collect();
    (BUILDINGS.iter())
        .filter(|b| locked(new_game) || placed.contains(&b.actor))
        .collect()
}

/// `item`'s pack, if it's a building's key, built as [`write`] writes it.
pub fn copy_pack(romfs: &Romfs, item: &str) -> Result<Option<ActorPack>> {
    if !is_key(item) {
        return Ok(None);
    }
    let key = ActorPack::load(romfs, SMALL)?;
    copies::own_pack(&key, item, &LOOK.name(1)).map(Some)
}

/// Writes the model, and the pack and rows of each key the seed has.
pub fn write<'a>(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    new_game: &NewGame,
    items: impl Iterator<Item = &'a str>,
) -> Result<()> {
    write_each(romfs, builder, tables, &made(new_game, items))
}

/// Writes every key.
pub fn write_all(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    write_each(
        romfs,
        builder,
        tables,
        &BUILDINGS.iter().collect::<Vec<_>>(),
    )
}

fn write_each(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    keys: &[&Building],
) -> Result<()> {
    if keys.is_empty() {
        return Ok(());
    }
    let model = Host::read(romfs, &LOOK)?.paint(builder, 1, BRASS)?;
    let key = ActorPack::load(romfs, SMALL)?;
    for b in keys {
        copies::copy(builder, tables, &key, b.actor, &model, true)?;
    }
    let names = actors(keys);
    let plain = tables.plain_deal(&names)?;
    ensure!(
        plain == names.len(),
        "{plain} door key rows of {}",
        names.len()
    );
    Ok(())
}

fn actors(keys: &[&Building]) -> Vec<String> {
    keys.iter().map(|b| b.actor.to_owned()).collect()
}

/// Each key the seed has, saved as a small key's copy is: its `IsGet`.
pub fn game_data<'a>(
    root: &mut Byml,
    new_game: &NewGame,
    items: impl Iterator<Item = &'a str>,
) -> Result<()> {
    join(root, &actors(&made(new_game, items)))
}

/// [`game_data`] for every key.
pub fn all_game_data(root: &mut Byml) -> Result<()> {
    join(root, &NAMES.map(str::to_owned))
}

fn join(root: &mut Byml, names: &[String]) -> Result<()> {
    match names.is_empty() {
        true => Ok(()),
        false => gamedata::join_structs(root, SMALL.get(), names, &[gamedata::IS_GET]),
    }
}

/// The label naming `item`, if it's a building's key, whose lines
/// [`captions`] writes.
pub fn name_label(item: &str) -> Option<String> {
    is_key(item).then(|| copies::label(item))
}

/// Every key's icon: the small key's, `small`, in brass.
pub(crate) fn icon(mut small: Texture) -> Texture {
    paint::tint(&mut small.rgba, BRASS);
    small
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
    let new = made(new_game, items).into_iter().flat_map(|b| {
        let lines = [
            b.english.to_owned(),
            format!("You got {}!", b.called()),
            format!("It unlocks {}.", b.unlocks),
        ];
        TEXT_PARTS.iter().zip(lines).map(|(part, line)| CopyLine {
            label: format!("{}{part}", b.actor),
            sources: vec![format!("{SMALL}{part}")],
            says: Says::Text(line),
        })
    });
    Copies {
        file: POUCH_TEXT,
        new: new.collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::MADE;
    use crate::game::dev_dump;
    use crate::known::is_ours;
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::{Settings, value_word};
    use crate::standins::{MODEL, made_pack};
    use crate::world::Era;

    fn game(on: bool) -> NewGame {
        let settings = Settings::from([(Setting::LockOverworldDoors, on.into())]);
        NewGame::from_settings(&settings, &[]).unwrap()
    }

    #[test]
    fn the_keys_join_the_pool_only_with_the_doors_locked() {
        needs_names!();
        let keys = |g: &NewGame| {
            let added = crate::starter_bags::added(g);
            added.into_iter().filter(|i| is_key(i)).count()
        };
        let vanilla = NewGame::from_settings(&Settings::default(), &[]).unwrap();
        assert_eq!(keys(&vanilla), 0);
        assert_eq!(keys(&game(false)), 0);
        assert_eq!(keys(&game(true)), COUNT);
        assert!(
            vanilla
                .on
                .contains(&value_word(Setting::LockOverworldDoors, "off"))
        );
    }

    /// A seed writes the keys it deals, and one a plando placed or another
    /// player's item shows.
    #[test]
    fn a_seed_writes_only_the_keys_it_has() {
        needs_names!();
        let off = game(false);
        assert!(made(&off, std::iter::empty()).is_empty());
        let placed = made(&off, [NAMES[3], "Item_Fake"].into_iter());
        assert_eq!(actors(&placed), [NAMES[3]]);
        assert_eq!(made(&game(true), [NAMES[3]].into_iter()).len(), COUNT);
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
                let need = book.resolve(b.word(), &Ctx::new(&game(on))).unwrap();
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
        write_all(&romfs, &mut builder, &mut tables).unwrap();
        builder.finish().unwrap();
        for name in NAMES {
            let pack = made_pack(&romfs, name, &Default::default()).unwrap();
            let pack = pack.unwrap_or_else(|| panic!("no pack for {name}"));
            let path = crate::standins::path_of(&pack, MODEL).unwrap();
            let info = crate::standins::resolved(&pack, &path).unwrap();
            let shown = info.get(crate::known::field::FMDB_NAME.get()).unwrap();
            assert_eq!(*shown.as_string().unwrap(), LOOK.name(1));
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
