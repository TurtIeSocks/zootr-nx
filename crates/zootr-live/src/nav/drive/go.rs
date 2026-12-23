//! `go`: a walk to a placement of Link's map or a drop lying loose there,
//! then its use when asked.

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::Result;
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;

use super::{ARRIVE, Drive};
use crate::dev::Dev;
use crate::live::Memory;
use crate::nav::act;
use crate::nav::breach::{self, Breach};
use crate::nav::here;
use crate::nav::went::{Done, Gone, Reason, Went};
use crate::play::Input;
use crate::target::Picked;
use zootr_derive::nav::graph::Graph;
use zootr_derive::nav::{Level, kinds};
use zootr_game::gamedata::GameData;
use zootr_game::placed::Placement;

/// `went`, then a warp begun at `start` that left Link `left` m off, given
/// up when the game had `thrown` him back.
fn warped(went: Went, start: Instant, left: f32, thrown: bool) -> Went {
    let (result, reason) = match thrown {
        true => (Done::GaveUp, Some(Reason::ThrownBack)),
        false => (Done::Warped, went.reason),
    };
    Went {
        result,
        reason,
        secs: went.secs + start.elapsed().as_secs_f32(),
        left: Some(left),
        ..went
    }
}

/// How `go` goes.
pub struct How {
    /// Then `use` the placement, once there.
    pub then_use: bool,
    /// With no route, break the wall in the way with a bomb and walk on,
    /// else warp instead of giving up.
    pub warp: bool,
    pub budget: Duration,
}

/// Walk Link to `picked` in his map, and then `use` it when asked.
pub fn go<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
    picked: &Picked,
    how: &How,
) -> Result<Gone> {
    let using = |drive: &mut Drive<'_, Dev<M>, I>, graph: &Graph, placement: &Placement, under| {
        let shot = match placement.hash {
            Some(hash) => act::frame(hash)?,
            None => act::frame(&placement.name)?,
        };
        match under {
            false => drive.touch(graph, placement, shot),
            true => {
                let gd = GameData::load(romfs)?;
                crate::nav::sink::touch_under(drive, &gd, graph, placement, shot)
            }
        }
    };
    let warp = || {
        let target = picked.target();
        let warped = crate::dev::stand::warp(dev, romfs, game, &target, Default::default())?;
        let thrown = warped.thrown.is_some();
        Ok((warped, thrown))
    };
    let went = go_using(dev, input, (romfs, game), picked, how, warp, using)?;
    Ok(Gone {
        went: went.went,
        breach: went.breach,
        used: went.used,
        climb: went.climb,
    })
}

/// What [`go_using`] did: the walk, the wall broken or the warp beside the
/// placement when there was no route, and the use once near.
pub struct Walk<W, U> {
    pub went: Went,
    pub breach: Option<Breach>,
    pub warped: Option<W>,
    pub used: Option<U>,
    /// The target is a ladder or a climbable wall.
    pub climb: bool,
}

/// [`go`], the warp beside the placement made by `warp` (no side asked),
/// which says whether the game threw Link back off it, and the use by `using` once Link is near: handed the drive that walked
/// him there, the map's graph, the placement, and whether he is under
/// water.
pub fn go_using<M: Memory, I: Input, W, U>(
    dev: &Dev<M>,
    input: &mut I,
    (romfs, game): (&Romfs, &Path),
    picked: &Picked,
    how: &How,
    warp: impl FnOnce() -> Result<(W, bool)>,
    using: impl FnOnce(&mut Drive<'_, Dev<M>, I>, &Graph, &Placement, bool) -> Result<U>,
) -> Result<Walk<W, U>> {
    // To use it, the walk ends at the spot its kind needs, which for a door
    // is on Link's side.
    let ends = |level: &Level| {
        let placement = picked.placement(level)?;
        match how.then_use {
            true => act::spot(&level.graph(), &placement, dev.link()?),
            false => Ok(placement.pose.at),
        }
    };
    let level = here::routed(dev, romfs, game, ends)?;
    let placement = &picked.placement(&level)?;
    let graph = level.graph();
    let mut goal = ends(&level)?;
    // Under water, Link is warped to the surface over it and sinks there:
    // the harness plays only the last metre to a holder, and the rest of
    // the way is what logic vouches for.
    let over = how.then_use.then(|| graph.above(goal)).flatten();
    let mut drive = Drive::new(dev, input);
    drive.budget = how.budget;
    let mut went = match over {
        Some(top) => {
            let start = Instant::now();
            dev.warp(top)?;
            warped(Went::here(), start, flat(dev.link()?, top), false)
        }
        None => drive.walk(&graph, goal, ARRIVE)?,
    };
    let no_route = |went: &Went| how.warp && went.reason == Some(Reason::NoRoute);
    let mut breach = None;
    if no_route(&went) {
        let start = Instant::now();
        breach = breach::open(dev, &mut *drive.input, (romfs, game), &graph, placement)?;
        if breach.as_ref().is_some_and(Breach::through) {
            goal = ends(&level)?;
            went = drive.walk(&graph, goal, ARRIVE)?;
            went.secs = start.elapsed().as_secs_f32();
        }
    }
    let mut warped_by = None;
    if no_route(&went) {
        let start = Instant::now();
        let (by, thrown) = warp()?;
        warped_by = Some(by);
        went = warped(went, start, flat(dev.link()?, goal), thrown);
    }
    // A block can leave Link already in reach, which `use` judges itself.
    let near =
        matches!(went.result, Done::Arrived | Done::Warped) || went.reason == Some(Reason::Blocked);
    // A warp into water no plane describes (Lake Hylia's) floats him up.
    let under = over.is_some()
        || (went.result == Done::Warped && crate::nav::sink::floated(dev.link()?, goal));
    let used = match how.then_use && near {
        true => Some(using(&mut drive, &graph, placement, under)?),
        false => None,
    };
    Ok(Walk {
        went,
        breach,
        warped: warped_by,
        used,
        climb: kinds::climbs(&placement.name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warp_the_game_threw_back_ends_the_walk_given_up() {
        let no_route = Went {
            result: Done::GaveUp,
            reason: Some(Reason::NoRoute),
            ..Went::here()
        };
        let went = |thrown| warped(no_route, Instant::now(), 40.0, thrown);
        assert_eq!(went(false).result, Done::Warped);
        let back = went(true);
        assert_eq!(
            (back.result, back.reason),
            (Done::GaveUp, Some(Reason::ThrownBack))
        );
    }
}
