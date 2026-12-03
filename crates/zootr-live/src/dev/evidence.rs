//! What an action changed in the game, as the verbs `aim`, `act` and
//! `collect` report it: the GameData values and placement flags that
//! changed across it, less those that change on their own (clocks, Link's
//! position), and whether a placement's live actor is still there.

use std::collections::HashSet;
use std::fmt;
use std::time::Duration;

use anyhow::Result;

use super::Dev;
use crate::gamedata::GameData;
use crate::live::actors::{self, Actor};
use crate::live::{Memory, Poll};
use crate::savefile::Change;

/// How long values are watched before the action, to learn which change
/// on their own.
const QUIET: Duration = Duration::from_millis(600);

/// Values read before an action, to say after it what changed.
pub struct Watch<'a, M: Memory> {
    poll: Poll<&'a M>,
    gd: &'a GameData,
    /// The values that changed with nothing done.
    noise: HashSet<u32>,
}

impl<'a, M: Memory> Watch<'a, M> {
    /// Start watching: read every value, wait [`QUIET`], and note what
    /// changed in that time as noise.
    pub fn start(dev: &'a Dev<M>, gd: &'a GameData) -> Result<Self> {
        let mut poll = Poll::over(dev.game(), dev.global())?;
        std::thread::sleep(QUIET);
        let (moved, _) = poll.next(gd, true, |_| true)?;
        let noise = moved.iter().map(|c| c.hash).filter(|&h| h != 0).collect();
        Ok(Self { poll, gd, noise })
    }

    /// What changed since the start (or the last call), noise left out.
    pub fn changes(&mut self) -> Result<Vec<Change>> {
        let noise = &self.noise;
        Ok(self.poll.next(self.gd, true, |h| !noise.contains(&h))?.0)
    }
}

/// The flags among `changes`: a Bool or a placement's own flag that went
/// on or off. What a switch, a pickup or an opened thing sets.
pub fn flags(changes: &[Change]) -> Vec<&Change> {
    (changes.iter())
        .filter(|c| c.turned_on().is_some())
        .collect()
}

/// Each change as a line: its name (and label) and `a -> b`.
pub fn lines<'a>(changes: impl IntoIterator<Item = &'a Change>) -> Vec<String> {
    (changes.into_iter())
        .map(|c| match &c.label {
            Some(label) => format!("{} ({label}) {}", c.name, c.change),
            None => format!("{} {}", c.name, c.change),
        })
        .collect()
}

/// `changes` as lines: the [`flags`] first, then the rest.
pub fn split(changes: &[Change]) -> (Vec<String>, Vec<String>) {
    let others = changes.iter().filter(|c| c.turned_on().is_none());
    (lines(flags(changes)), lines(others))
}

/// How far a placed actor must move to count as moved, and the most: a
/// rock rolling past goes farther than any shutter or platform, in m.
const MOVED: f32 = 0.2;
const MOST: f32 = 10.0;

/// A placed actor that moved, and how far.
#[derive(Clone, Debug, PartialEq)]
pub struct Moved {
    pub name: String,
    pub hash: u64,
    pub by: f32,
}

impl fmt::Display for Moved {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {} moved {:.1} m", self.name, self.hash, self.by)
    }
}

/// The placed actors within `within` of `near` that moved from `before`
/// to `after` (the same actors, found by address): a shutter a switch
/// opened, a platform a hook target moved. Those no placement made (Link's
/// own, a shot) are left out.
pub fn moved(before: &[Actor], after: &[Actor], near: [f32; 3], within: f32) -> Vec<Moved> {
    (after.iter())
        .filter(|a| super::distance(a.pos, near) <= within)
        .filter_map(|a| {
            let was = before.iter().find(|b| b.at == a.at && b.name == a.name)?;
            let (by, hash) = (super::distance(was.pos, a.pos), a.hash?);
            (MOVED..=MOST).contains(&by).then(|| Moved {
                name: a.name.clone(),
                hash,
                by,
            })
        })
        .collect()
}

/// Every live actor now.
pub fn scene<M: Memory>(dev: &Dev<M>) -> Result<Vec<Actor>> {
    actors::actors(dev.game(), dev.main)
}

/// The live actor of placement `hash`, if it's there now.
pub fn live<M: Memory>(dev: &Dev<M>, hash: u64) -> Result<Option<Actor>> {
    Ok(scene(dev)?.into_iter().find(|a| a.hash == Some(hash)))
}

/// The first live actor named `name`.
pub fn named<M: Memory>(dev: &Dev<M>, name: &str) -> Result<Option<Actor>> {
    Ok(scene(dev)?.into_iter().find(|a| a.name == name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(name: &str, kind: &str, change: &str) -> Change {
        Change {
            hash: 1,
            name: name.into(),
            label: None,
            kind: kind.into(),
            change: change.into(),
        }
    }

    #[test]
    fn only_flags_count_as_flags() {
        let all = [
            change("FakeSwitch_On", "Bool", "false -> true"),
            change("FakeShots", "Int64", "40 -> 41"),
            Change::keyed(77, true),
        ];
        let names: Vec<_> = flags(&all).iter().map(|c| c.name.clone()).collect();
        assert_eq!(names, ["FakeSwitch_On", "77"]);
        assert_eq!(lines(&all[1..2]), ["FakeShots 40 -> 41"]);
        let (on, rest) = split(&all);
        assert_eq!(on, ["FakeSwitch_On false -> true", "77 false -> true"]);
        assert_eq!(rest, ["FakeShots 40 -> 41"]);
    }

    fn actor(at: u64, hash: Option<u64>, pos: [f32; 3]) -> Actor {
        Actor {
            at,
            name: "Obj_FakeShutter".into(),
            pos,
            hash,
            model: None,
            hidden: Default::default(),
        }
    }

    #[test]
    fn only_placed_actors_near_the_target_that_moved_are_named() {
        let before = [
            actor(1, Some(11), [0.0, 0.0, 0.0]),
            actor(2, Some(22), [1.0, 0.0, 0.0]),
            actor(3, None, [0.0, 0.0, 1.0]),
            actor(4, Some(44), [40.0, 0.0, 0.0]),
            // A rock rolling past.
            actor(6, Some(66), [-20.0, 0.0, 0.0]),
        ];
        let after = [
            actor(1, Some(11), [0.0, 3.0, 0.0]),
            actor(2, Some(22), [1.0, 0.1, 0.0]),
            actor(3, None, [0.0, 5.0, 1.0]),
            actor(4, Some(44), [40.0, 9.0, 0.0]),
            actor(5, Some(55), [0.0, 0.0, 0.0]),
            actor(6, Some(66), [5.0, 0.0, 0.0]),
        ];
        let moved = moved(&before, &after, [0.0; 3], 15.0);
        let lines: Vec<_> = moved.iter().map(Moved::to_string).collect();
        assert_eq!(lines, ["Obj_FakeShutter 11 moved 3.0 m"]);
    }
}
