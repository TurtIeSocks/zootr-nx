//! Which actors of a map are checks, and where each stands.
//!
//! `cargo run --bin placed -- mine/oot.nup`

use anyhow::Context;
use oot_api::known::map;
use oot_api::{Check, Game};

fn main() -> anyhow::Result<()> {
    let dump = std::env::args_os().nth(1).context("name your dump")?;
    let game = Game::open(dump)?;
    for placed in game.map(map::KOKIRI_FOREST_CHILD)?.placements() {
        // Most of what a map places is no check: a tree, a door, a person.
        let Some(check) = placed.hash.and_then(Check::from_hash) else {
            continue;
        };
        println!(
            "{} is a {} at {:.1?}",
            check.name(),
            placed.name,
            placed.pose.at
        );
    }
    Ok(())
}
