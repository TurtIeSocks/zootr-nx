//! Prints one of the game's flows, or writes a mod that skips one of its events.
//!
//! `cargo run --bin flow -- mine/oot.nup` prints it, each event by its number.
//! `cargo run --bin flow -- mine/oot.nup 3 my-mod` skips event 3.

use std::path::Path;

use anyhow::{Context, bail};
use oot_api::flows::{self, Rewrites};
use oot_api::known::flow;
use oot_api::{Game, ModBuilder};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dump, skip) = match &args[..] {
        [dump] => (dump, None),
        [dump, event, folder] => (dump, Some((event.parse()?, folder))),
        _ => bail!("name your dump, then an event and a folder to write to"),
    };
    let game = Game::open(dump)?;
    let Some((event, folder)) = skip else {
        let gift = game
            .flow(flow::GET_STONE_OF_FIRE)?
            .context("only a timeline")?;
        println!("{}", flows::render(&gift));
        return Ok(());
    };

    let mut edits = Rewrites::new(&game);
    edits.edit(flow::GET_STONE_OF_FIRE, |gift| {
        flows::step_over(gift, event)
    })?;

    let mut out = ModBuilder::new(&game, Path::new(folder))?;
    for (path, bytes) in edits.iter() {
        out.write(path, bytes)?;
    }
    for path in out.finish()? {
        println!("{folder}/romfs/{path}");
    }
    Ok(())
}
