//! `dev act slash`: Link's sword at a placed actor, by its placement hash.
//! He turns to it, closes to sword range, locks on with ZL, then swings (Y,
//! the pause menu's controller page: "Attack"). Says what came of it from
//! evidence: the target's Life before and after, whether it's still there,
//! Link's hearts, and the flags and values that changed. A Deku Baba took
//! the adult's Master Sword from Life 2 to 0 (other machine, 2026-12-02).
//!
//! No shield verb yet: locked on to a Deku Baba, ZL with B, R, A or L, and
//! B alone, all left the Hylian Shield on Link's back (same day).

use std::fmt;
use std::path::Path;

use anyhow::Result;
use ounce_formats::vec3::flat;
use serde::Serialize;

use super::Dev;
use super::evidence::{self, Watch};
use super::moves::Move;
use crate::live::Memory;
use crate::nav::drive::Drive;
use crate::nav::trace::{self, Step};
use crate::play::Input;
use ounce_romfs::Romfs;
use zootr_game::gamedata::GameData;

/// How near Link stands for a slash, flat, in m: the Kokiri Sword's reach.
pub const REACH: f32 = 1.2;
/// How long ZL is held to lock on before the swing, in s.
const LOCK: f32 = 0.3;
/// How long to keep reading after the last step, in s.
const SETTLE: f32 = 1.0;

/// A slash's control steps: a lock on with ZL, then Y swings, ZL held
/// throughout.
pub fn steps() -> Vec<Step> {
    let hold = |b: &str, s| Step::Hold(b.into(), s);
    vec![hold("ZL", LOCK), hold("ZL+Y", 0.2), hold("ZL", 0.6)]
}

/// What a slash did.
#[derive(Debug, Serialize)]
pub struct Fought {
    pub r#move: Move,
    pub target: u64,
    /// How far off the target Link stood, flat, in m.
    pub off: f32,
    /// The target's Life left before and after, when it has one.
    pub life: Option<(i32, i32)>,
    /// Whether its live actor was there before the swing, and after.
    pub live: bool,
    /// `None` after a map load, which says nothing of it.
    pub there: Option<bool>,
    /// Why the actors' going says nothing ([`evidence::reloaded`]).
    pub reload: Option<String>,
    /// Link's hearts, in quarters, before and after.
    pub hearts: (i32, i32),
    pub flags: Vec<String>,
    pub changed: Vec<String>,
}

impl Fought {
    /// Whether the target took the hit: it was there to take one, and its
    /// Life dropped, it went, or a flag changed.
    pub fn hit(&self) -> bool {
        let hurt = self.life.is_some_and(|(was, now)| now < was);
        let seen = self.live && self.reload.is_none();
        seen && (hurt || self.there == Some(false) || !self.flags.is_empty())
    }
}

impl fmt::Display for Fought {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = match (self.live, &self.reload, self.hit()) {
            (false, ..) => "no live target before the swing".into(),
            (true, Some(why), _) => format!("{why}, so nothing says it hit"),
            (true, None, true) => "hit".into(),
            (true, None, false) => "no sign of a hit".into(),
        };
        write!(
            f,
            "{:?} at {}: {word}, {:.1} m off",
            self.r#move, self.target, self.off
        )?;
        match self.life {
            Some((was, now)) => write!(f, "\nLife {was} -> {now}")?,
            None => write!(f, "\nno Life to read")?,
        }
        if self.live && self.there == Some(false) {
            write!(f, "\ntarget gone")?;
        }
        let (was, now) = self.hearts;
        write!(f, "\nLink's hearts {was} -> {now} quarters")?;
        for line in &self.flags {
            write!(f, "\nflag {line}")?;
        }
        for line in &self.changed {
            write!(f, "\nchanged {line}")?;
        }
        Ok(())
    }
}

/// The target's Life left now, if it's there and has one.
fn life<M: Memory>(dev: &Dev<M>, hash: u64) -> Result<(bool, Option<i32>)> {
    match evidence::live(dev, hash)? {
        None => Ok((false, None)),
        Some(a) => Ok((true, a.life(dev.game(), dev.main)?.map(|l| l.left))),
    }
}

/// A target's Life before and after: 0 once it isn't there. `None` while
/// it's there with a Life that couldn't be read.
fn lives(was: Option<i32>, there: bool, now: Option<i32>) -> Option<(i32, i32)> {
    was.zip(now.or((!there).then_some(0)))
}

/// Slash at the placed actor `hash`.
pub fn slash<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    (romfs, game): (&Romfs, &Path),
    hash: u64,
) -> Result<Fought> {
    // Where it is now (a scrub pops up off its spot), else its placement.
    let at = match evidence::live(dev, hash)? {
        Some(a) => a.pos,
        None => crate::target::Target::from(hash).spot(dev, romfs, game)?,
    };
    let mut drive = Drive::new(dev, input);
    drive.face(at)?;
    drive.close_in(at, REACH)?;
    let off = flat(dev.link()?, at);
    let (live, was) = life(dev, hash)?;
    let hearts = dev.hearts()?;
    let map = dev.map()?;
    let mut watch = Watch::start(dev, gd)?;
    trace::trace(dev, input, &steps(), SETTLE, None)?;
    let changes = watch.changes()?;
    let (there, now) = life(dev, hash)?;
    let reload = evidence::reloaded(dev, &map)?;
    let flags: Vec<_> = evidence::flags(&changes).into_iter().cloned().collect();
    let others: Vec<_> = (changes.iter())
        .filter(|c| c.turned_on().is_none())
        .cloned()
        .collect();
    Ok(Fought {
        r#move: Move::Slash,
        target: hash,
        off,
        life: lives(was, there, now).filter(|_| reload.is_none()),
        live,
        there: reload.is_none().then_some(there),
        reload,
        hearts: (hearts, dev.hearts()?),
        flags: evidence::lines(&flags),
        changed: evidence::lines(&others),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_life_that_wont_read_is_no_hit() {
        assert_eq!(lives(Some(3), true, Some(2)), Some((3, 2)));
        assert_eq!(lives(Some(3), false, None), Some((3, 0)), "it's gone");
        assert_eq!(lives(Some(3), true, None), None);
    }

    #[test]
    fn a_slash_locks_on_and_swings_y() {
        let lines: Vec<String> = steps().iter().map(Step::to_string).collect();
        assert_eq!(lines, ["ZL~0.3", "ZL+Y~0.2", "ZL~0.6"]);
    }

    #[test]
    fn a_hit_is_lost_life_a_gone_target_or_a_flag() {
        let fought = |life, there| Fought {
            r#move: Move::Slash,
            target: 1,
            off: 1.0,
            life,
            live: true,
            there: Some(there),
            reload: None,
            hearts: (12, 12),
            flags: vec![],
            changed: vec![],
        };
        assert!(fought(Some((3, 2)), true).hit());
        assert!(!fought(Some((3, 3)), true).hit());
        assert!(fought(None, false).hit());
        assert!(!fought(None, true).hit());
        let never = Fought {
            live: false,
            ..fought(None, false)
        };
        assert!(!never.hit(), "a target never there took no hit");
        let left = Fought {
            there: None,
            reload: Some("Link went to FakeHill".into()),
            flags: vec!["FakeFlag false -> true".into()],
            ..fought(None, false)
        };
        assert!(!left.hit(), "a map load is no hit");
        let said = left.to_string();
        assert!(said.contains("Link went to FakeHill"), "{said}");
        assert!(!said.contains("target gone"), "{said}");
    }
}
