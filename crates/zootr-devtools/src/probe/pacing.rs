//! `probe pacing`: the shape of the seeds logic fills, with no mod written.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Result, ensure};
use ounce_formats::par_map;
use ounce_romfs::Romfs;

use zootr_game::progress::Run;
use zootr_ids::settings::Settings;
use zootr_logic::logic::spend::Sim;
use zootr_logic::logic::{Data, Got, World, held};
use zootr_logic::rules::{Book, Ctx};
use zootr_seed::fill::{self, Filled};
use zootr_seed::layouts;
use zootr_seed::shuffle::{self, Fixed};

/// What each number of a [`shape`] counts, in its order.
const COUNTS: [&str; 8] = [
    "checks open from the start",
    "rounds that find an item logic names",
    "% of those items in round 1",
    "% of those items in the biggest round",
    "Way of the Hero items",
    "rounds holding one",
    "areas holding one",
    "% of them in the fullest area",
];

/// Fills seeds 1 to `seeds` with `base` and prints how each count of their
/// shapes spreads.
pub(super) fn pacing(romfs: &Romfs, seeds: u64, base: Settings) -> Result<()> {
    let mut new_game = zootr_edits::start_edits::new_game(&base)?;
    ensure!(new_game.fills(), "logic is off, so no fill runs");
    let checks = zootr_logic::holders::roster::dealt(romfs, &new_game)?;
    let book = Book::load()?;
    super::logic::roomy(romfs, &book, &checks, &mut new_game)?;
    let ctx = Ctx::unrolled(&new_game);
    let data = Data::read(romfs, &checks)?;
    let world = World::from_data(&mut data.clone(), &book, &ctx, &checks)?;
    let sim = Sim::new(&world, &book, &ctx)?;
    let (start, fixed) = (held::start(&new_game), Fixed::new());
    let deal = shuffle::deal(&checks, &fixed, &new_game)?;
    let gone = fill::impossible(&world, &checks, &deal, &start);
    let run = Run::silent();
    let numbers: Vec<u64> = (1..=seeds).collect();
    let shapes = par_map(&numbers, |&seed| -> Result<_> {
        let deal = shuffle::deal_keeping(&checks, &fixed, &new_game, &gone)?;
        // As a seed is made: its keys laid first where a dungeon takes a
        // layout, and played in the world that makes.
        let fill = layouts::Fill {
            data: &mut data.clone(),
            book: &book,
            ctx: &ctx,
            checks: &checks,
            world: &world,
            sim: Some(&sim),
            fixed: &fixed,
            gone: &gone,
            new_game: &new_game,
            run: &run,
        };
        let layouts::Filled { filled, laid, .. } = fill.fill(deal, seed, |_, _| Ok(()))?;
        let world = laid.as_ref().map_or(&world, |(world, _)| world);
        let way = fill::way(world, &start, &filled);
        Ok(shape(world, &filled, &way))
    });
    let shapes: Vec<[usize; 8]> = shapes.into_iter().filter_map(Result::ok).collect();
    ensure!(!shapes.is_empty(), "logic filled none of the {seeds} seeds");
    println!("{}/{seeds} seeds filled", shapes.len());
    println!("  min  p10  p50  p90  max    mean");
    for (i, what) in COUNTS.iter().enumerate() {
        let mut all: Vec<usize> = shapes.iter().map(|s| s[i]).collect();
        all.sort_unstable();
        let at = |percent: usize| all[(all.len() - 1) * percent / 100];
        let mean = all.iter().sum::<usize>() as f64 / all.len() as f64;
        let [min, low, mid, high, max] = [0, 10, 50, 90, 100].map(at);
        println!("{min:>5}{low:>5}{mid:>5}{high:>5}{max:>5}{mean:>8.2}  {what}");
    }
    Ok(())
}

/// One seed's [`COUNTS`], over the checks the fill dealt.
fn shape(world: &World, filled: &Filled, way: &[u64]) -> [usize; 8] {
    let named = world.items();
    let dealt: HashMap<u64, _> = (filled.placements.iter())
        .map(|p| (p.check.hash, p))
        .collect();
    let rounds = filled.play.rounds.iter().map(|round| {
        let found = round.iter().filter_map(|got| match got {
            Got::Check(h) => dealt.get(h).copied(),
            Got::Source(_) => None,
        });
        found.collect::<Vec<_>>()
    });
    let rounds: Vec<Vec<_>> = rounds.collect();
    let items: Vec<usize> = (rounds.iter())
        .map(|r| r.iter().filter(|p| named.contains(p.item.get())).count())
        .collect();
    let needed = |r: &&Vec<_>| {
        r.iter()
            .any(|p: &&shuffle::Placement| way.contains(&p.check.hash))
    };
    let mut areas: BTreeMap<String, usize> = BTreeMap::new();
    for p in way.iter().filter_map(|h| dealt.get(h)) {
        *areas.entry(p.check.area.to_string()).or_default() += 1;
    }
    let share = |n: usize, of: usize| (100 * n).checked_div(of).unwrap_or(0);
    let total = items.iter().sum();
    [
        rounds.first().map_or(0, Vec::len),
        items.iter().filter(|n| **n > 0).count(),
        share(items.first().copied().unwrap_or(0), total),
        share(items.iter().copied().max().unwrap_or(0), total),
        way.len(),
        rounds.iter().filter(needed).count(),
        areas.len(),
        share(areas.values().copied().max().unwrap_or(0), way.len()),
    ]
}
