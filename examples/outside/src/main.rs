//! A project of its own that reads the game with `oot-api`.
//!
//! `cargo run` does the part that needs no dump, `cargo run -- mine/oot.nup`
//! all of it.

use anyhow::Context;
use oot_api::known::{item, map};
use oot_api::{Check, Game};

fn main() -> anyhow::Result<()> {
    let cow = Check::from_name("KF Links House Cow").context("no such check")?;
    println!("{} is in {:?}", cow.name(), cow.area());
    println!("it holds {:?}, on {:?}", cow.item(), cow.maps());
    let forest = map::KOKIRI_FOREST_CHILD;
    let here = (Check::ALL.iter()).filter(|check| check.maps().contains(&forest));
    println!("{} of {} checks are on one map", here.count(), Check::ALL.len());

    let Some(dump) = std::env::args_os().nth(1) else {
        println!("name your dump's .nup for the rest");
        return Ok(());
    };
    let game = Game::open(dump)?;
    for name in [item::BOMB, item::ANIMAL_FISH_BLUE] {
        let item = game.item(name)?.context("no such item")?;
        println!("{name}: {}", item.category());
    }
    let placed = game.map(forest)?.placements();
    println!("{forest}: {} actors", placed.len());
    Ok(())
}
