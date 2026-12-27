//! A bench seed: one shuffled in memory and never written, so a map can
//! show what Generate would deal without installing it.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::deal::deal;
use super::seed::{Spotted, prepare, spotted, walked};
use super::{Extras, RoundEvent, Spot};
use crate::logic::opened::{Opened, opened};
use crate::progress::Run;
use crate::rules::Book;
use crate::settings::Settings;

/// A seed dealt and played, with no mod written.
pub struct Bench {
    pub seed: u64,
    /// Each check with its item, its round and the Way of the Hero, as
    /// the seed's report would have them.
    pub spots: Vec<Spot>,
    /// The sources each round collects.
    pub events: Vec<RoundEvent>,
    /// How many rounds the playthrough numbers.
    pub rounds: u16,
    /// Every check the playthrough reaches.
    pub reached: HashSet<u64>,
    /// What opened each check reached.
    pub opened: Vec<Opened>,
    /// The game as dealt, its doors and starts rolled: what a card's way
    /// in is read from (`Standing::dealt`).
    pub new_game: super::Rolled,
}

/// Seed `seed` with `settings` and `extras` dealt as [`super::generate`]
/// deals it, logic read from `book`, and played: no mod written.
pub fn bench(
    romfs: &Romfs,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    book: &Arc<Book>,
) -> Result<Bench> {
    let _held = crate::per_seed::hold(romfs);
    let prepared = prepare(romfs, seed, settings, extras, None)?;
    let new_game = &prepared.new_game;
    let checks = crate::holders::roster::dealt(romfs, new_game)?;
    let fixed = prepared.place(extras);
    let run = Run::silent();
    let mut dealt = deal(romfs, &checks, seed, fixed, new_game, None, book, &run)?;
    let Spotted {
        new_game,
        mut spots,
        have,
        ..
    } = spotted(romfs, &mut dealt)?;
    let unfilled;
    let (world, filled) = match &dealt.filled {
        Some((world, filled)) => (world, filled),
        None => {
            let (placed, new_game) = (&dealt.placements, &dealt.new_game);
            unfilled = super::frozen::played(romfs, book, &checks, placed, new_game, &have)?;
            (&unfilled.0, &unfilled.2)
        }
    };
    let events = walked(world, &have, filled, &mut spots);
    // A seed that lays keys words its needs by its own copy of the book.
    let book = dealt.laid.as_ref().unwrap_or(book);
    super::need::worded(romfs, world, &new_game, &mut spots, book)?;
    let rounds = (spots.iter().filter_map(|s| s.round))
        .chain(events.iter().map(|e| e.round))
        .max()
        .unwrap_or(0);
    Ok(Bench {
        seed,
        spots,
        events,
        rounds,
        reached: filled.play.reached.clone(),
        opened: opened(world, &have, &filled.at, &filled.play),
        new_game,
    })
}
