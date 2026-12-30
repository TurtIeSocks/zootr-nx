//! Where a giver stands when Link talks to them, off their placement.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::vec3::flat;

use super::{BEAT, Sweeper};
use crate::dev::evidence::elsewhere;
use crate::dev::poll;
use crate::live;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::{Halt, Planned, Trigger};
use zootr_derive::nav::graph::Graph;
use zootr_derive::nav::{self as graphs, Level};
use zootr_game::placed::Placement;
use zootr_game::warp::{Side, facing, landing_at};

/// A halted giver as the placement Link talks to: his own, standing at
/// `at`, where his gift puts him, rather than where his track starts.
pub(super) fn stopped_at(level: &Level, halt: &Halt, at: [f32; 3]) -> Result<Placement> {
    let mut him = (level.placed.iter())
        .find(|p| p.name == halt.actor)
        .with_context(|| format!("{} isn't placed in {}", halt.actor, level.map))?
        .clone();
    him.pose.at = at;
    Ok(him)
}

/// How long a rolling giver may take to pass his stopping spot: a lap of
/// the rolling Goron's track is about 19 s (Mac, 2026-11-15).
const LAP: Duration = Duration::from_secs(45);
/// How often his passing is read: he crosses the spot in well under a
/// second.
const PASSING: Duration = Duration::from_millis(20);
/// How long he takes to uncurl and offer his talk once stopped, from about
/// 4 s (other machine, 2026-12-30).
const UNCURLED: Duration = Duration::from_secs(5);
/// How often he's stopped before the sweep gives up.
const HALTS: usize = 4;
/// How long a giver gets to come to a stand: Anju walks to the fence as her
/// map loads, over about 2 s (other machine, 2026-12-30).
const SETTLES: Duration = Duration::from_secs(10);
/// How long a talk takes to open after A.
const OPENS: Duration = Duration::from_secs(2);
/// How little a giver moves in a beat once they stand, in m.
const STOOD: f32 = 0.05;

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// `holder`, a giver `p` talks to from `at`, where they are now and as
    /// they face, with Link's spot in front of them: Richard's owner spends
    /// her evenings 29 m from her placement, the bean salesman sits 2 m from
    /// his, and the rolling Goron stops short of his spot or past it, out of
    /// a talk's reach. What the talk asks is set again first: her map clears
    /// that Richard follows Link as it loads.
    pub(super) fn strayed(
        &mut self,
        p: &Planned,
        graph: &Graph,
        holder: Placement,
        at: [f32; 3],
    ) -> Result<(Placement, [f32; 3])> {
        let Trigger::Talk {
            counter: false,
            halt,
            ..
        } = &p.trigger
        else {
            return Ok((holder, at));
        };
        // The values again would set a halted one going.
        if halt.is_none() {
            // Their actor may not be there until Link is. Their placement can
            // face a wall: the beggar's front is inside a shop's.
            let by = graphs::landing(graph, &holder, at, Side::Front);
            self.calmly(|dev| dev.warp(by))?;
            self.hold(p.trigger.ready())?;
        }
        let Some(now) = self.stood(&holder)? else {
            return Ok((holder, at));
        };
        let off = flat(at, holder.pose.at);
        let at = landing_at(&facing(&now.name, &now.pose), Side::Front, off);
        Ok((now, at))
    }

    /// Whether A opens `p`'s talk where Link stands. A giver's own body can
    /// stop him too far off for a use to press it, with "Talk" up: Medigoron
    /// and the Market beggar (other machine, 2026-12-30).
    pub(super) fn answered(&mut self, p: &Planned) -> Result<bool> {
        if !matches!(p.trigger, Trigger::Talk { .. }) {
            return Ok(false);
        }
        self.input.press("A")?;
        poll(OPENS, BEAT / 4, || Ok(self.dev.state()?.event))
    }

    /// `holder` where they come to a stand, when that's off their placement.
    fn stood(&self, holder: &Placement) -> Result<Option<Placement>> {
        let mut now = elsewhere(self.dev, holder)?;
        poll(SETTLES, BEAT, || {
            let was = std::mem::replace(&mut now, elsewhere(self.dev, holder)?);
            Ok(match (&was, &now) {
                (Some(was), Some(now)) => flat(was.pose.at, now.pose.at) < STOOD,
                (was, now) => was.is_none() && now.is_none(),
            })
        })?;
        Ok(now)
    }

    /// Stop a giver who rolls a track: wait for him to come into the one
    /// spot he can be stopped at, then set what a bomb hit there sets. Again
    /// when he came to rest past the spot.
    pub(super) fn halt(&self, halt: &Halt) -> Result<()> {
        let game = self.dev.game();
        let [passing, hit, rests] =
            [halt.passing, halt.hit, halt.rests].map(|flag| live::hash(flag));
        let (passing, hit, rests) = (passing?, hit?, rests?);
        let turns = |flag, to: &str| -> Result<()> {
            let turned = poll(LAP, PASSING, || Ok(game.get(self.gd, flag)? == to))?;
            ensure!(turned, "{} didn't pass or stop in {LAP:?}", halt.actor);
            Ok(())
        };
        for _ in 0..HALTS {
            turns(passing, "false")?;
            turns(passing, "true")?;
            game.set(hit, "true")?;
            turns(rests, "true")?;
            if game.get(self.gd, passing)? == "true" {
                sleep(UNCURLED);
                return Ok(());
            }
            game.set(hit, "false")?;
            turns(rests, "false")?;
        }
        bail!("{} came to rest past his spot each time", halt.actor)
    }
}
