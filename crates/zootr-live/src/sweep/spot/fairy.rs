//! Taking a fairy by walking into it, and turning a butterfly with a stick.

use std::thread::sleep;
use std::time::Duration;

use anyhow::Result;
use ounce_formats::vec3::{dist, flat};

use super::{BEAT, Sweeper};
use crate::dev::collect::collect;
use crate::dev::{evidence, poll};
use crate::live;
use crate::live::actors::{Actor, Hidden};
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
/// How far over the floor it may fly for Link to reach it, in m.
const LOW: f32 = 1.8;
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
            found = self.out(&copies)?.into_iter().next();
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

    /// Take the fairy a song called up, from under where it flies now. It
    /// circles, and "Touch" turns to its stone's or sprout's own "Check"
    /// and back: an A that only read that is tried again.
    fn catch(&mut self, fairy: &Fairy) -> Result<()> {
        let touched = fairy.touched();
        // Sheik's scene by the Spirit Temple can start as Link lands here.
        let romfs = self.romfs;
        let level = self.calmly(|dev| here::level(dev, romfs))?;
        let graph = level.graph();
        // Its own placement is the spirit, and one drawing an item in steps
        // stands by all of them: each reads as shown, and one flies.
        let copies = copies(fairy.hash);
        let off = |a: &Actor| dist(a.pos, fairy.called_at());
        // A warp onto a sprout itself put Link out of the Lost Woods (Mac,
        // 2026-12-30). He walks over one unharmed.
        let clear = |at: [f32; 3], link| match fairy.soil {
            Some(_) if flat(at, fairy.pos) < wield::STEP => wield::beside(fairy.pos, link),
            _ => at,
        };
        for _ in 0..TOUCHES {
            let mut under = None;
            poll(BEAT * 4, BEAT / 4, || {
                under = (self.out(&copies[1..])?.into_iter())
                    .max_by(|a, b| off(a).total_cmp(&off(b)))
                    .and_then(|flies| Some(graph.floor_under(flies.pos, LOW, |_| true)?.at));
                Ok(under.is_some())
            })?;
            if let Some(under) = under {
                self.calmly(|dev| dev.warp(clear(under, dev.link()?)))?;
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

    /// Those of `placements` that show.
    fn out(&self, placements: &[u64]) -> Result<Vec<Actor>> {
        Ok((evidence::scene(self.dev)?.into_iter())
            .filter(|a| a.hidden == Hidden::Shown)
            .filter(|a| a.hash.is_some_and(|h| placements.contains(&h)))
            .collect())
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
