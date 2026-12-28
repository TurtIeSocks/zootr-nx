//! A seed dealt: its doors rolled and its checks filled, with logic where
//! it fills, before its spots are named or its mod written.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ounce_romfs::Romfs;

use super::{Report, Rolled};
use crate::checks::ItemCheck;
use crate::entrances::{Entrances, Shuffle, SpawnPool, Spawns, Table, Warps, leaves};
use crate::logic::scope::Inside;
use crate::logic::{Data, World, held};
use crate::narrowing::Let;
use crate::progress::{Run, Step};
use crate::rng::Rng;
use crate::rules::{Book, Ctx};
use crate::settings::NewGame;
use crate::shuffle::{self, Fixed, Placement};
use crate::{fill, ice_traps, layouts};

/// How many door layouts a seed tries before it gives up.
pub const DOOR_TRIES: u32 = 200;

/// How many of those are rolled blind. A mix blind rolls rarely beat, like
/// dungeon doors behind a closed Door of Time (`probe entrances` counts
/// them), places its exits one at a time after that.
const BLIND_TRIES: u32 = 20;

/// A seed dealt: its doors rolled and its checks filled, before its spots
/// are named or its mod written.
pub(super) struct Dealt<'a> {
    pub(super) table: Table,
    /// `new_game` with the seed and the doors and starts it rolled.
    pub(super) new_game: Rolled,
    pub(super) placements: Vec<Placement<'a>>,
    /// The world and the fill, for a seed whose fill reads logic.
    pub(super) filled: Option<(World, fill::Filled<'a>)>,
    /// The seed's own copy of the rule book, where it lays keys
    /// ([`layouts`]): what that world was built from.
    pub(super) laid: Option<Arc<Book>>,
    pub(super) started: shuffle::Started,
    pub(super) kept: Vec<u64>,
    pub(super) impossible: HashSet<u64>,
    /// The checks of the exclusion list this seed dealt, which hold filler
    /// only.
    pub(super) excluded: BTreeSet<u64>,
}

/// Roll seed `seed`'s doors and deal `checks` around `fixed`, with logic
/// from `book` where `new_game` fills, else at random, or with `frozen` as
/// its report says.
#[allow(clippy::too_many_arguments)]
pub(super) fn deal<'a>(
    romfs: &Romfs,
    checks: &'a [ItemCheck],
    seed: u64,
    fixed: &'a Fixed,
    new_game: &Rolled,
    frozen: Option<&'a Report>,
    book: &Book,
    run: &Run,
) -> Result<Dealt<'a>> {
    let mut new_game = new_game.clone();
    new_game.seed = seed;
    // A report says what its seed started with (`frozen::pin`).
    if frozen.is_none() {
        shuffle::make_room(romfs, book, checks, fixed, &mut new_game)?;
    }
    let new_game = &new_game;
    let mut doors = Rng::new(seed.rotate_left(29));
    let table = Table::read(romfs)?;
    let shuffles = Shuffle::of(new_game);
    let starts = match shuffles.spawns || shuffles.warps() {
        true => Some(SpawnPool::read(romfs, &table, book)?),
        false => None,
    };
    let logic = new_game.fills();
    // What logic reads, once: a seed whose fill reads logic measures each
    // start with it too.
    let mut data = match logic {
        true => Some(Data::read(romfs, checks)?),
        false => None,
    };
    // Starts roll after the doors, from the same RNG, so a seed with them
    // off rolls the doors it always did. A seed whose fill reads logic
    // rolls only a start Link leaves on its doors ([`leaves`]).
    // Warps roll last, from the same RNG, or come from a replayed report
    // or an Archipelago world.
    let warps = |pool: &SpawnPool, rng: &mut Rng, spawns: Option<&Spawns>| match &new_game.warp_pins
    {
        Some(pins) => Warps::pinned(pool, &shuffles, pins),
        None => Ok(Warps::roll(pool, rng, &shuffles, spawns)),
    };
    let spawned = |mut entrances: Entrances, rng: &mut Rng, data: Option<&mut Data>| {
        let Some(pool) = &starts else {
            return Ok(entrances);
        };
        if !shuffles.spawns {
            entrances.warps = warps(pool, rng, None)?;
            return Ok(entrances);
        }
        entrances.spawns = match (&new_game.spawn_pins, data) {
            (Some(pins), _) => pool.pinned(pins)?,
            (None, None) => pool.roll(rng, &|_| true),
            (None, Some(data)) => {
                let reaches = pool.reaches(data, book, checks, new_game, &entrances)?;
                let keep = |i: usize| reaches[i].as_ref().is_some_and(leaves);
                pool.roll(rng, &keep)
            }
        };
        entrances.warps = warps(pool, rng, Some(&entrances.spawns))?;
        Ok::<_, anyhow::Error>(entrances)
    };
    let roll = |rng: &mut Rng, data: Option<&mut Data>| {
        let doors = Entrances::roll(&table, shuffles, &new_game.door_pins, rng)?;
        spawned(doors, rng, data)
    };
    let mut new_game = Rolled {
        entrances: roll(&mut doors, data.as_mut())?,
        ..new_game.clone()
    };
    let mut laid = None;
    let (placements, filled, started, kept, impossible, excluded) = match (frozen, logic) {
        (Some(report), _) => {
            run.step(Step::Placing)?;
            let (placements, kept, impossible) =
                super::frozen::placements(checks, report, &new_game, |i| {
                    crate::ice_traps::is_junk(romfs, i)
                })?;
            let filled = match logic {
                true => {
                    let start = held::start(&new_game);
                    let (world, book, filled) =
                        super::frozen::played(romfs, book, checks, &placements, &new_game, &start)?;
                    laid = book;
                    Some((world, filled))
                }
                false => None,
            };
            let excluded = (report.excluded.iter())
                .filter_map(|n| crate::check_names::named(n))
                .collect();
            (placements, filled, Vec::new(), kept, impossible, excluded)
        }
        (None, true) => {
            let shuffles = shuffles.rolls();
            let start = held::start(&new_game);
            let data = data.as_mut().context("logic reads its data")?;
            // From the world of the layout tried before, once there is one.
            let build =
                |data: &mut Data, new_game: &NewGame, entrances: &Entrances, was: Option<World>| {
                    let ctx = Ctx::new(new_game, entrances);
                    let world = match was {
                        Some(was) => was.led(data, book, &ctx, checks)?,
                        None => World::from_data(data, book, &ctx, checks)?,
                    };
                    let deal = shuffle::deal(checks, fixed, new_game)?;
                    // A check no item reaches leaves the shuffle with its own
                    // item, before fill and the beatable check.
                    let gone = fill::impossible(&world, checks, &deal, &start);
                    let deal = shuffle::deal_keeping(checks, fixed, new_game, &gone)?;
                    Ok::<_, anyhow::Error>((world, deal, gone))
                };
            // Whether vanilla doors leave the seed beatable, asked once.
            let mut vanilla = None;
            let mut tries = 1;
            let mut was = None;
            // Every layout tried is one step, however many it takes.
            run.step(Step::Logic)?;
            loop {
                let (world, deal, gone) = build(data, &new_game, &new_game.entrances, was.take())?;
                let mut reroll = shuffles && !fill::beatable(&world, checks, &deal, &start);
                if reroll && vanilla.is_none() {
                    let doors = Entrances::default();
                    let (world, deal, _) = build(data, &new_game, &doors, None)?;
                    vanilla = Some(fill::beatable(&world, checks, &deal, &start));
                }
                reroll &= vanilla == Some(true);
                let filled = match reroll {
                    true => None,
                    false => {
                        run.step(Step::Placing)?;
                        let ctx = new_game.ctx();
                        let fill = layouts::Fill {
                            data: &mut *data,
                            book,
                            ctx: &ctx,
                            checks,
                            world: &world,
                            sim: None,
                            fixed,
                            gone: &gone,
                            new_game: &new_game,
                            run,
                        };
                        let traps = |world: &World, deal: &mut shuffle::Deal| {
                            let (needed, traps) = (world.items(), new_game.ice_traps);
                            ice_traps::swap(romfs, &mut deal.items, &needed, traps, seed)
                        };
                        match fill.fill(deal, seed, traps) {
                            Ok(filled) => Some(filled),
                            Err(e) if !shuffles || tries == DOOR_TRIES => return Err(e),
                            Err(_) => None,
                        }
                    }
                };
                if let Some(layouts::Filled {
                    filled,
                    started,
                    kept,
                    laid: own,
                }) = filled
                {
                    let excluded = filled.excluded.iter().map(|c| c.hash).collect();
                    // A seed that lays keys plays in a world of its own.
                    let world = match own {
                        Some((world, book)) => {
                            laid = Some(book);
                            world
                        }
                        None => world,
                    };
                    break (
                        filled.placements.clone(),
                        Some((world, filled)),
                        started,
                        kept,
                        gone,
                        excluded,
                    );
                }
                // A layout logic can't beat, like the Water Temple behind
                // Jabu-Jabu's child-only door, rolls new doors.
                ensure!(
                    shuffles && tries < DOOR_TRIES,
                    "no door layout logic can beat in {DOOR_TRIES} tries"
                );
                was = Some(world);
                run.resume(Step::Logic)?;
                tries += 1;
                run.detail(format!("door layout {tries}"));
                new_game.entrances = match tries <= BLIND_TRIES {
                    true => roll(&mut doors, Some(data))?,
                    false => {
                        let beatable = |entrances: &Entrances| {
                            run.check()?;
                            let (world, deal, _) = build(data, &new_game, entrances, was.take())?;
                            let beatable = fill::beatable(&world, checks, &deal, &start);
                            was = Some(world);
                            Ok(beatable)
                        };
                        let placed = Entrances::place(
                            &table,
                            Shuffle::of(&new_game),
                            &new_game.door_pins,
                            &mut doors,
                            beatable,
                        )?;
                        match placed {
                            Some(placed) => spawned(placed, &mut doors, Some(data))?,
                            None => roll(&mut doors, Some(data))?,
                        }
                    }
                };
            }
        }
        (None, false) => {
            run.step(Step::Placing)?;
            let mut deal = shuffle::deal(checks, fixed, &new_game)?;
            let none = BTreeSet::new();
            ice_traps::swap(romfs, &mut deal.items, &none, new_game.ice_traps, seed)?;
            let (started, kept) = (deal.started.clone(), deal.kept.clone());
            let free: HashSet<u64> = match new_game.vanilla {
                true => HashSet::new(),
                false => deal.free.iter().map(|c| c.hash).collect(),
            };
            let listed = new_game.excluded.iter().copied();
            let excluded: BTreeSet<u64> = listed.filter(|h| free.contains(h)).collect();
            // Read for these alone: which dungeon a check is inside, where
            // a pick keeps a copy to a region, and what's filler, which is
            // what no rule asks for.
            let pins = !new_game.vanilla && Let::of(&new_game).pins_any();
            let world = match pins || !excluded.is_empty() {
                true => {
                    let ctx = Ctx::new(&new_game, &new_game.entrances);
                    let data = &mut Data::read(romfs, checks)?;
                    Some(World::from_data(data, book, &ctx, checks)?)
                }
                false => None,
            };
            let inside = world.as_ref().map(|w| Inside::of(w, checks));
            let inside = inside.unwrap_or_default();
            let mut placements = shuffle::scatter(deal, seed, &new_game, &inside)?;
            if let Some(world) = world.as_ref().filter(|_| !excluded.is_empty()) {
                shuffle::keep_off(&mut placements, &free, &world.items(), &new_game, &inside)?;
            }
            (placements, None, started, kept, HashSet::new(), excluded)
        }
    };
    Ok(Dealt {
        table,
        new_game,
        placements,
        filled,
        laid,
        started,
        kept,
        impossible,
        excluded,
    })
}
