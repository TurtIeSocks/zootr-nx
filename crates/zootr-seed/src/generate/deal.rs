//! A seed dealt: its doors rolled and its checks filled, with logic where
//! it fills, before its spots are named or its mod written.

use std::collections::{BTreeSet, HashSet};

use anyhow::{Context, Result, ensure};
use ounce_romfs::Romfs;

use super::{Report, Rolled};
use crate::checks::ItemCheck;
use crate::entrances::{Entrances, Shuffle, SpawnPool, Spawns, Table, Warps, leaves};
use crate::logic::spend::Sim;
use crate::logic::{Data, World, held};
use crate::progress::{Run, Step};
use crate::rng::Rng;
use crate::rules::{Book, Ctx};
use crate::settings::NewGame;
use crate::shuffle::{self, Fixed, Placement};
use crate::{fill, ice_traps};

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
    new_game.seed = seed;
    let (placements, filled, started, kept, impossible, excluded) = match (frozen, logic) {
        (Some(report), _) => {
            run.step(Step::Placing)?;
            let (placements, kept, impossible) =
                super::frozen::placements(checks, report, &new_game)?;
            let filled = match logic {
                true => Some(super::frozen::played(
                    romfs,
                    book,
                    checks,
                    &placements,
                    &new_game,
                    &held::start(&new_game),
                )?),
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
            let build = |data: &mut Data, new_game: &NewGame, entrances: &Entrances| {
                let world = World::from_data(data, book, &Ctx::new(new_game, entrances), checks)?;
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
            loop {
                run.step(Step::Logic)?;
                let (world, mut deal, gone) = build(data, &new_game, &new_game.entrances)?;
                let mut reroll = shuffles && !fill::beatable(&world, checks, &deal, &start);
                if reroll && vanilla.is_none() {
                    let doors = Entrances::default();
                    let (world, deal, _) = build(data, &new_game, &doors)?;
                    vanilla = Some(fill::beatable(&world, checks, &deal, &start));
                }
                reroll &= vanilla == Some(true);
                run.step(Step::Placing)?;
                let (started, kept) = (deal.started.clone(), deal.kept.clone());
                let filled = match reroll {
                    true => None,
                    false => {
                        let needed = world.items();
                        ice_traps::swap(romfs, &mut deal.items, &needed, new_game.ice_traps, seed)?;
                        let sim = Sim::new(&world, book, &new_game.ctx())?;
                        match fill::fill(&world, Some(&sim), checks, deal, seed, &new_game, run) {
                            Ok(filled) => Some(filled),
                            Err(e) if !shuffles || tries == DOOR_TRIES => return Err(e),
                            Err(_) => None,
                        }
                    }
                };
                if let Some(filled) = filled {
                    let excluded = filled.excluded.iter().map(|c| c.hash).collect();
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
                run.check()?;
                tries += 1;
                new_game.entrances = match tries <= BLIND_TRIES {
                    true => roll(&mut doors, Some(data))?,
                    false => {
                        let beatable = |entrances: &Entrances| {
                            let (world, deal, _) = build(data, &new_game, entrances)?;
                            Ok(fill::beatable(&world, checks, &deal, &start))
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
            let mut placements = shuffle::scatter(deal, seed, &new_game)?;
            if !excluded.is_empty() {
                // Read for this alone: what's filler is what no rule asks for.
                let ctx = Ctx::new(&new_game, &new_game.entrances);
                let world = World::from_data(&mut Data::read(romfs, checks)?, book, &ctx, checks)?;
                shuffle::keep_off(&mut placements, &free, &world.items(), &new_game)?;
            }
            (placements, None, started, kept, HashSet::new(), excluded)
        }
    };
    Ok(Dealt {
        table,
        new_game,
        placements,
        filled,
        started,
        kept,
        impossible,
        excluded,
    })
}
