//! What an action changed in the game, as the verbs `aim`, `act` and
//! `collect` report it: the GameData values and placement flags that
//! changed across it, less those that change on their own (clocks, Link's
//! position), and whether a placement's live actor is still there.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::time::Duration;

use anyhow::Result;
use ounce_formats::vec3::{add, dist};

use super::Dev;
use crate::live::actors::{self, Actor};
use crate::live::{Memory, Poll};
use zootr_game::gamedata::GameData;
use zootr_game::known::MapName;
use zootr_game::placed::{Map, Placement, Shift};
use zootr_game::saved::LOADING;
use zootr_game::savefile::Change;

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
        .filter(|a| dist(a.pos, near) <= within)
        .filter_map(|a| {
            let was = before.iter().find(|b| b.at == a.at && b.name == a.name)?;
            let (by, hash) = (dist(was.pos, a.pos), a.hash?);
            (MOVED..=MOST).contains(&by).then(|| Moved {
                name: a.name.clone(),
                hash,
                by,
            })
        })
        .collect()
}

/// Why an actor missing after an action in `map` says nothing of the
/// action: the old map's actors are all gone once a map loads.
pub fn reloaded<M: Memory>(dev: &Dev<M>, map: &MapName) -> Result<Option<String>> {
    let now = dev.map()?;
    if now != *map {
        return Ok(Some(format!("Link went to {now}")));
    }
    Ok(dev.read(LOADING)?.then(|| "the map reloaded".into()))
}

/// Every live actor now.
pub fn scene<M: Memory>(dev: &Dev<M>) -> Result<Vec<Actor>> {
    actors::actors(dev.game(), dev.main)
}

/// Where each placement's live actor stands now, by its hash.
fn spots<M: Memory>(dev: &Dev<M>) -> Result<HashMap<u64, [f32; 3]>> {
    Ok((scene(dev)?.into_iter())
        .filter_map(|a| Some((a.hash?, a.pos)))
        .collect())
}

/// How far a placement's live actor is from its placed spot before it
/// counts as standing elsewhere, in m.
const ELSEWHERE: f32 = 0.5;

/// `placed` where its live actor stands and as it faces now, when that's
/// elsewhere: the bean salesman sits 2 m from his placed spot, and Link
/// talked to the soil (other machine, 2026-12-30).
pub fn elsewhere<M: Memory>(dev: &Dev<M>, placed: &Placement) -> Result<Option<Placement>> {
    let hash = placed.hash;
    let Some(actor) = scene(dev)?
        .into_iter()
        .find(|a| hash.is_some() && a.hash == hash)
    else {
        return Ok(None);
    };
    let far = dist(actor.pos, placed.pose.at) > ELSEWHERE;
    (far.then(|| Ok(stood(placed, &actors::pose(dev.game(), actor.at)?)))).transpose()
}

/// `placed` at a live actor's `pose`: its position, then its rotation row
/// by row, whose third column is its front.
fn stood(placed: &Placement, pose: &[f32; 12]) -> Placement {
    let (x, z) = (pose[5], pose[11]);
    let mut now = placed.clone();
    now.pose.at = [pose[0], pose[1], pose[2]];
    // Turned as a placement is: its front is x's other way round.
    now.pose.rotate = [0.0, (-x).atan2(z), 0.0];
    now
}

/// `map`'s placements as the game has them now: each where its live
/// actor stands (a block pushed), else where a flag moved it (a platform
/// lowered), else at its placed spot. With them, the hashes of those a flag
/// keeps out of the map.
pub fn now<M: Memory>(dev: &Dev<M>, map: &Map) -> Result<(Vec<Placement>, BTreeSet<u64>)> {
    let set = |flag: &str| dev.flag(flag).ok();
    Ok(standing(map.placements(), &spots(dev)?, &map.shifts(), set))
}

/// [`now`], with `live` where each loaded placement's actor stands, `moved`
/// what a flag moves and `set` what a flag reads, `None` for one with no
/// live value: that keeps nothing out and moves nothing, and neither does a
/// flag once the actor is loaded. What a flag moved may have no actor by its
/// hash: the Spirit Temple's lowered platform has none.
fn standing(
    mut placed: Vec<Placement>,
    live: &HashMap<u64, [f32; 3]>,
    moved: &HashMap<u64, Shift>,
    set: impl Fn(&str) -> Option<bool>,
) -> (Vec<Placement>, BTreeSet<u64>) {
    let mut read: HashMap<String, Option<bool>> = HashMap::new();
    let mut set = |flag: &str| *read.entry(flag.to_owned()).or_insert_with(|| set(flag));
    let mut out = BTreeSet::new();
    for p in &mut placed {
        let Some(hash) = p.hash else { continue };
        if let Some(at) = live.get(&hash) {
            p.pose.at = *at;
            continue;
        }
        if let Some(m) = moved.get(&hash)
            && set(&m.flag) == Some(true)
        {
            p.pose.at = add(p.pose.at, m.by);
        }
        if let Some(presence) = &p.presence
            && set(&presence.flag) == Some(presence.negated)
        {
            out.insert(hash);
        }
    }
    (placed, out)
}

/// What a report calls an actor: its name, and its placement's hash when
/// one made it.
pub fn called(name: &str, hash: Option<u64>) -> String {
    match hash {
        Some(hash) => format!("{name} {hash}"),
        None => name.to_owned(),
    }
}

/// The live actor of placement `hash`, if it's there now.
pub fn live<M: Memory>(dev: &Dev<M>, hash: u64) -> Result<Option<Actor>> {
    Which::Placed(hash).live(dev)
}

/// A live actor to look for again, still there or gone.
#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    /// By its placement's hash.
    Placed(u64),
    /// One no placement made (a pot's drop): by where it lives in memory,
    /// and its name.
    Loose { at: u64, name: String },
}

impl Which {
    /// Its placement's hash, `None` for one no placement made.
    pub fn hash(&self) -> Option<u64> {
        match self {
            Self::Placed(hash) => Some(*hash),
            Self::Loose { .. } => None,
        }
    }

    /// Whether `a` is it.
    pub fn is(&self, a: &Actor) -> bool {
        match self {
            Self::Placed(hash) => a.hash == Some(*hash),
            Self::Loose { at, name } => a.hash.is_none() && a.at == *at && a.name == *name,
        }
    }

    /// Its live actor, if it's there now.
    pub fn live<M: Memory>(&self, dev: &Dev<M>) -> Result<Option<Actor>> {
        Ok(scene(dev)?.into_iter().find(|a| self.is(a)))
    }
}

impl From<u64> for Which {
    fn from(hash: u64) -> Self {
        Self::Placed(hash)
    }
}

impl From<&Actor> for Which {
    fn from(a: &Actor) -> Self {
        match a.hash {
            Some(hash) => Self::Placed(hash),
            None => Self::Loose {
                at: a.at,
                name: a.name.clone(),
            },
        }
    }
}

impl fmt::Display for Which {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Placed(hash) => write!(f, "{hash}"),
            Self::Loose { name, .. } => f.write_str(name),
        }
    }
}

/// The first live actor named `name`.
pub fn named<M: Memory>(dev: &Dev<M>, name: &str) -> Result<Option<Actor>> {
    Ok(scene(dev)?.into_iter().find(|a| a.name == name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::tests::playing;
    use zootr_derive::nav::fixture::placed;
    use zootr_game::warp;
    use zootr_game::world::Presence;

    #[test]
    fn a_moved_thing_stands_where_its_actor_is_and_a_flag_keeps_one_out() {
        let kept = |hash, negated| Placement {
            presence: Some(Presence {
                flag: "FakeFlag_Done".into(),
                negated,
            }),
            ..placed("Obj_FakeBlock", Some(hash), [1.0, 0.0, 0.0])
        };
        let all = || vec![kept(1, false), kept(2, true), kept(3, false)];
        let live = HashMap::from([(3, [6.0, 0.0, 0.0])]);
        let still = HashMap::new();
        let (now, out) = standing(all(), &live, &still, |_| Some(false));
        assert_eq!(now[2].pose.at, [6.0, 0.0, 0.0]);
        assert_eq!(now[0].pose.at, [1.0, 0.0, 0.0]);
        assert_eq!(out, BTreeSet::from([1]), "a loaded one is there");
        let (_, out) = standing(all(), &live, &still, |_| Some(true));
        assert_eq!(out, BTreeSet::from([2]));
        let (_, out) = standing(all(), &live, &still, |_| None);
        assert!(out.is_empty(), "a flag with no value says nothing");
    }

    #[test]
    fn a_person_elsewhere_is_faced_from_the_front_he_has_now() {
        let him = placed("Npc_Fake", Some(1), [0.0; 3]);
        // Facing east at 2, 1, 3.
        let rows = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0];
        let mut pose = [2.0, 1.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        pose[3..].copy_from_slice(&rows);
        let now = stood(&him, &pose);
        assert_eq!(now.pose.at, [2.0, 1.0, 3.0]);
        let [x, _, z] = warp::landing_at(&now.pose, warp::Side::Front, 1.0);
        assert!((x - 3.0).abs() < 1e-5 && (z - 3.0).abs() < 1e-5, "{x} {z}");
    }

    #[test]
    fn a_thing_a_flag_moved_stands_there_though_no_actor_has_its_hash() {
        let up = || vec![placed("Obj_FakePlatform", Some(4), [0.0, 20.0, 0.0])];
        let down = Shift {
            flag: "FakeLift_On".into(),
            by: [0.0, -15.0, 0.0],
        };
        let moved = HashMap::from([(4, down)]);
        let height =
            |live: &HashMap<_, _>, on| standing(up(), live, &moved, |_| on).0[0].pose.at[1];
        let none = HashMap::new();
        assert_eq!(height(&none, Some(true)), 5.0);
        assert_eq!(height(&none, Some(false)), 20.0);
        assert_eq!(height(&none, None), 20.0);
        let halfway = HashMap::from([(4, [0.0, 12.0, 0.0])]);
        assert_eq!(height(&halfway, Some(true)), 12.0, "its actor knows best");
    }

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
    fn a_loose_actor_is_found_again_by_its_address_and_name() {
        let drop = actor(5, None, [0.0; 3]);
        let which = Which::from(&drop);
        assert_eq!((which.hash(), which.to_string()), (None, drop.name.clone()));
        assert!(which.is(&actor(5, None, [3.0, 0.0, 0.0])), "it bounced");
        assert!(!which.is(&actor(6, None, [0.0; 3])), "another of its name");
        assert!(!which.is(&actor(5, Some(1), [0.0; 3])), "a placed one");
        let other = Actor {
            name: "Obj_FakeRock".into(),
            ..drop
        };
        assert!(!which.is(&other), "its place in memory used again");
        let placed = Which::from(&actor(5, Some(1), [0.0; 3]));
        assert_eq!(placed, Which::Placed(1));
        assert!(placed.is(&actor(9, Some(1), [0.0; 3])), "loaded again");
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

    #[test]
    fn a_map_left_or_loading_says_why_a_missing_actor_tells_nothing() {
        let dev = playing("FakeHill", &[]);
        let hill = MapName::of("FakeHill");
        assert_eq!(reloaded(&dev, &hill).unwrap(), None);
        let left = reloaded(&dev, &MapName::of("FakeVillage")).unwrap();
        assert_eq!(left.as_deref(), Some("Link went to FakeHill"));
        dev.write(LOADING, true).unwrap();
        let loading = reloaded(&dev, &hill).unwrap();
        assert_eq!(loading.as_deref(), Some("the map reloaded"));
    }
}
