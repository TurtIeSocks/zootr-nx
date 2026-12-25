//! What differs between two saves, by the game's names where it has them.
//!
//! `cargo run --bin save -- mine/oot.nup before/progress.sav after/progress.sav`

use std::path::Path;

use anyhow::bail;
use oot_api::gamedata::GameData;
use oot_api::{Game, savefile};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dump, before, after] = &args[..] else {
        bail!("name your dump and two saves");
    };
    let game = Game::open(dump)?;
    // A save holds no names, only their hashes. This finds them in the dump.
    let table = GameData::named(&game)?;
    let before = savefile::load(Path::new(before))?;
    let after = savefile::load(Path::new(after))?;
    for change in savefile::diff(&table, &before, &after, |_| true) {
        println!("{}: {}", change.name, change.change);
    }
    Ok(())
}
