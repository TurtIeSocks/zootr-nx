//! A project of its own that reads the game with `oot-api`.
//!
//! `cargo run` does the part that needs no dump, `cargo run -- mine/oot.nup`
//! all of it.

use anyhow::Context;
use oot_api::known::{item, map};
use oot_api::progress::Run;
use oot_api::{Check, game, items, placed};

fn main() -> anyhow::Result<()> {
    let cow = Check::from_name("KF Links House Cow").context("no such check")?;
    println!("{} is in {:?}", cow.name(), cow.area());
    println!("one of {} checks", Check::ALL.len());

    let Some(dump) = std::env::args_os().nth(1) else {
        println!("name your dump's .nup for the rest");
        return Ok(());
    };
    let romfs = game::prepare(dump.as_ref(), None, &Run::silent())?;
    for name in [item::BOMB, item::ANIMAL_FISH_BLUE] {
        let item = items::get(&romfs, name)?.context("no such item")?;
        println!("{name}: {}", item.category());
    }
    let forest = map::KOKIRI_FOREST_CHILD;
    let placed = placed::placements_in(&romfs, forest)?;
    println!("{forest}: {} actors", placed.len());
    Ok(())
}
