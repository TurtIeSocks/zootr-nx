//! What logic's whole world says of the game's own places, whatever a seed
//! deals into it. What one rule asks and what one search does are tested
//! beside them.

mod added;
mod app_reads;
mod dogs;
mod doorways;
mod drawn;
mod exits;
mod goal;
mod grottos;
mod houses;
mod locations;
mod played;
mod reviewed;
mod rides;
mod rooms;
mod rules;
mod scope;
mod silver;
#[cfg(feature = "developer")]
mod skulltulas;
mod souls;
mod sources;
mod spend;
mod start;
mod tricks;
mod water;
mod worst;

use ounce_romfs::Romfs;
use zootr_game::checks::ItemCheck;
use zootr_game::game::{dev_dump, no_names};
use zootr_game::world::Era;
use zootr_ids::settings::{At, NewGame, Words};
use zootr_logic::entrances::{Entrances, Table};
use zootr_logic::holders::{pickups, roster};
use zootr_logic::keys;
use zootr_logic::logic::{Data, Edge, World, held};
use zootr_logic::rules::{Book, Ctx, Have};

use crate::written::Shared;

/// The game every world here is read from.
fn dump() -> &'static Romfs {
    static DUMP: Shared<Romfs> = Shared::new();
    DUMP.get(dev_dump).expect("a test asks only with a dump")
}

fn table() -> &'static Table {
    static TABLE: Shared<Table> = Shared::new();
    TABLE.get(|| Table::read(dump()).ok()).unwrap()
}

/// What a world of `checks` reads from the game, read once for them all.
fn data(checks: &[ItemCheck]) -> Data<'_> {
    static DATA: Shared<Data> = Shared::new();
    let data = DATA.get(|| Data::every(dump()).ok()).unwrap();
    data.only(checks)
}

/// The world `ctx`'s seed gets with `checks`, by `book`'s rules.
fn built_by(book: &Book, ctx: &Ctx, checks: &[ItemCheck]) -> World {
    World::from_data(&mut data(checks), book, ctx, checks).unwrap()
}

fn built(ctx: &Ctx, checks: &[ItemCheck]) -> World {
    built_by(Book::built_in().unwrap(), ctx, checks)
}

/// The checks `new_game` deals.
fn dealt(new_game: &NewGame) -> Vec<ItemCheck> {
    roster::dealt(dump(), new_game).unwrap()
}

/// Every check there is, whatever a game deals.
fn every_check() -> &'static [ItemCheck] {
    static EVERY: Shared<Vec<ItemCheck>> = Shared::new();
    let read = || -> Option<Vec<ItemCheck>> {
        let mut every = roster::all(dump()).ok()?;
        every.extend(pickups::every(dump()).ok()?);
        Some(every)
    };
    EVERY.get(read).unwrap()
}

/// What a new game holds with the item of every one of `checks` on top.
fn all_of<'a>(new_game: &NewGame, checks: impl IntoIterator<Item = &'a ItemCheck>) -> Have {
    let items = checks.into_iter().map(keys::held);
    held::everything(&held::start(new_game), items)
}

/// `new_game`'s world, each door leading where `doors` says.
fn world_led(new_game: &NewGame, doors: &Entrances) -> World {
    built(&Ctx::new(new_game, doors), &dealt(new_game))
}

fn world_of(new_game: &NewGame) -> World {
    world_led(new_game, &Entrances::default())
}

/// The vanilla world with `on` set.
fn world(on: &[At]) -> World {
    world_of(&NewGame {
        on: Words::of(on.iter().copied()),
        ..Default::default()
    })
}

/// Whether `place` stands in `map`: the map itself, or one of its rooms.
fn in_map(place: &str, map: &str) -> bool {
    place == map || place.strip_prefix(map).is_some_and(|r| r.starts_with('#'))
}

/// The edges from `from` to `to`, both as adult Link.
fn adult_edges<'a>(world: &'a World, from: &impl ToString, to: &impl ToString) -> Vec<&'a Edge> {
    let at = |node: String| (world.places.iter()).position(|p| p.0 == node && p.1 == Era::Adult);
    let (from, to) = (at(from.to_string()), at(to.to_string()));
    (world.edges.iter())
        .filter(|e| e.from == from && Some(e.to) == to)
        .collect()
}
