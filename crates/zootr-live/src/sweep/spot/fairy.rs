//! Taking a fairy by walking into it, and turning a butterfly with a stick.

use std::thread::sleep;
use std::time::Duration;

use anyhow::Result;

use super::{BEAT, Sweeper};
use crate::dev::collect::collect;
use crate::dev::{evidence, poll};
use crate::live::{self, actors::Hidden};
use crate::nav::here;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::Planned;
use crate::sweep::verdict::Evidence;
use crate::sweep::wield;
use zootr_edits::fairies::{self, Fairy};
use zootr_game::checks::copies;

/// How long a fairy gets to show: a map still streams in as Link lands.
const SHOWS: Duration = Duration::from_secs(10);
/// How many times Link tries A by a fairy that circles.
const TOUCHES: usize = 12;
/// How many of them he tries from one side of a sprout.
const A_SIDE: usize = 3;
/// How far from a sprout Link takes its fairy, in m: it circles about 2 m
/// out, and beside the sprout every A reads the sprout.
const ASIDE: f32 = 2.0;
/// How long a take gets to set the fairy's Touched flag.
const TAKES: Duration = Duration::from_secs(2);
/// How long a touched fairy gets to give: its event waits until Link has
/// been free for 3 s, and any A he presses meanwhile can start that over.
const GIVES: Duration = Duration::from_secs(12);
/// How long a butterfly gets to turn on a stick held by it. One took about
/// 7 s (played, 2026-12-19).
const TURNS: Duration = Duration::from_secs(15);

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Take the fairy of the placement `hash`, or one of its flock, each
    /// dealt its item, and wait, hands off, for the event that gives it.
    pub(super) fn touch(&mut self, hash: u64, evidence: &mut Evidence) -> Result<()> {
        let fairies = fairies::find(self.romfs)?;
        self.reach_for(&fairies, hash, evidence)?;
        let flags = (fairies.iter())
            .flat_map(|f| [f.touched(), f.got()])
            .map(|name| live::hash(&name))
            .collect::<Result<Vec<_>>>()?;
        let due = || {
            let on = live::bools(self.dev.game(), self.dev.global(), &flags)?;
            Ok::<_, anyhow::Error>(on.chunks(2).any(|f| f[0] && !f[1]))
        };
        if poll(TAKES, BEAT / 4, due)? && !poll(GIVES, BEAT / 4, || Ok(!due()?))? {
            evidence
                .notes
                .push("touched, and its event never ran".into());
        }
        Ok(())
    }

    /// A at "Touch" where Link stands, else a walk into it.
    fn reach_for(&mut self, fairies: &[Fairy], hash: u64, evidence: &mut Evidence) -> Result<()> {
        if let Some(called) = fairies.iter().find(|f| f.hash == hash && f.is_called()) {
            return self.catch(called);
        }
        let copies = copies(hash);
        let mut found = None;
        poll(SHOWS, BEAT / 2, || {
            found = (evidence::scene(self.dev)?.into_iter())
                .find(|a| a.hidden == Hidden::Shown && a.hash.is_some_and(|h| copies.contains(&h)));
            Ok(found.is_some())
        })?;
        // The warp beside it may have been enough.
        if self.dev.state()?.event {
            return Ok(());
        }
        let Some(found) = found else {
            evidence.notes.push("no fairy shows at its spot".into());
            return Ok(());
        };
        // Before he moves: closer in, a stone's "Check" takes the A.
        self.input.press("A")?;
        if poll(BEAT * 4, BEAT / 4, || Ok(self.dev.state()?.event))? {
            return Ok(());
        }
        let took = collect(self.dev, self.gd, &mut *self.input, &(&found).into())?;
        evidence.notes.push(took.to_string());
        Ok(())
    }

    /// Take the fairy a song called up. It circles, so "Touch" turns to the
    /// stone's own "Check" and back: an A that only opened Navi's word on
    /// the stone is tried again.
    fn catch(&mut self, fairy: &Fairy) -> Result<()> {
        let touched = fairy.touched();
        let mut sides = Vec::new();
        if fairy.soil.is_some() {
            let level = here::level(self.dev, self.romfs)?;
            sides = wield::around(&level.graph(), fairy.pos, ASIDE);
        }
        for i in 0..TOUCHES {
            if let Some(&side) = sides.get(i / A_SIDE).filter(|_| i % A_SIDE == 0) {
                self.calmly(|dev| dev.warp(side))?;
            }
            self.input.press("A")?;
            poll(BEAT * 4, BEAT / 4, || Ok(self.dev.state()?.event))?;
            if self.dev.flag(&touched)? || self.finish("A", None)? {
                return Ok(());
            }
            sleep(BEAT);
        }
        anyhow::bail!("Link never touched it")
    }

    /// Hold the stick [`Sweeper::arm`] put on ZR still by `p`'s butterfly,
    /// placed at `face`, until it turns.
    pub(super) fn lure(
        &mut self,
        p: &Planned,
        face: [f32; 3],
        name: &str,
        evidence: &mut Evidence,
    ) -> Result<()> {
        let beside = wield::beside(face, self.dev.link()?);
        self.calmly(|dev| dev.warp(beside))?;
        // A second press takes it out again, had the first put it away.
        for _ in 0..2 {
            self.input.press("ZR")?;
            self.shot(p, name, "stick", evidence);
            let turned = poll(TURNS, BEAT / 4, || {
                let lies = self.lies(&p.spot, face, super::drop::DROPPED)?;
                Ok(lies.is_some() || self.dev.state()?.event)
            })?;
            if turned {
                return Ok(());
            }
        }
        // One already taken turns into a plain fairy, and drops nothing.
        evidence
            .notes
            .push("a stick held by it brought no item".into());
        Ok(())
    }
}
