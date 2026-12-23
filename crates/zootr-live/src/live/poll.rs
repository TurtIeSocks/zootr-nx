//! A running game polled for what changed, with the mute for values that
//! change too fast to read.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Instant;

use anyhow::Result;

use super::{BURST, Game, Memory, Value, WINDOW, changes, keys_of, manager, values};
use ounce_formats::murmur3;
use zootr_game::gamedata::GameData;
use zootr_game::known::flag;
use zootr_game::savefile::{self, Change};
use zootr_seed::tracker::{self, Flag};

/// A running game, polled for what changed since the last look.
pub struct Poll<M> {
    mem: M,
    global: u64,
    was: Vec<Value>,
    keys: BTreeSet<u64>,
    noise: Noise,
    muted: HashSet<u32>,
    /// The map name's hash, the value that says a save is in play.
    map: u32,
    /// The last look came as a save came into play: see [`Poll::entered`].
    entered: bool,
}

impl Poll<Game> {
    pub fn new(game: Game) -> Result<Self> {
        let global = game.global;
        Self::over(game, global)
    }
}

impl<M: Memory> Poll<M> {
    pub fn over(mem: M, global: u64) -> Result<Self> {
        let manager = manager(&mem, global)?;
        Ok(Self {
            was: values(&mem, manager)?,
            keys: keys_of(&mem, manager)?,
            mem,
            global,
            noise: Noise::default(),
            muted: HashSet::new(),
            map: murmur3(flag::SEQUENCE_CURRENT_BANC),
            entered: false,
        })
    }

    /// What changed since the last call among values `wanted` keeps, and
    /// the values muted for the first time. `all` mutes nothing.
    pub fn next(
        &mut self,
        gd: &GameData,
        all: bool,
        mut wanted: impl FnMut(u32) -> bool,
    ) -> Result<(Vec<Change>, Vec<u32>)> {
        let manager = manager(&self.mem, self.global)?;
        let now = values(&self.mem, manager)?;
        let keys = keys_of(&self.mem, manager)?;
        let (at, mut muted) = (Instant::now(), Vec::new());
        let keep = |h| {
            if !wanted(h) {
                return false;
            }
            if all || self.noise.allows(h, at) {
                return true;
            }
            if self.muted.insert(h) {
                muted.push(h);
            }
            false
        };
        let mut out = changes(gd, &self.was, &now, keep);
        out.extend(savefile::keyed(&self.keys, &keys));
        self.entered = played(&now, self.map) && !played(&self.was, self.map);
        (self.was, self.keys) = (now, keys);
        Ok((out, muted))
    }

    /// Whether a save came into play at the last look: a new game or a
    /// loaded save left the title screen, or Link arrived in a map, whose
    /// load passes through no map. From then on the game holds that save's
    /// values, which no change reports when they match the title screen's
    /// defaults, as a new game's do.
    pub fn entered(&self) -> bool {
        self.entered
    }

    /// What the game held at the last look: before any change, the values
    /// a session attaches to.
    pub fn baseline(&self) -> Baseline {
        Baseline {
            words: words(&self.was),
            keys: self.keys.clone(),
            in_play: played(&self.was, self.map),
        }
    }
}

/// Each one-word value among `values`, as a save's `scalar` reads it.
pub fn words(values: &[Value]) -> HashMap<u32, u32> {
    (values.iter())
        .filter(|v| matches!(v.kind, "Bool" | "Int" | "UInt" | "Enum" | "Float"))
        .filter_map(|v| Some((v.hash, word(v.items.first()?)?)))
        .collect()
}

/// Each String64 among `values`, up to its first NUL.
pub fn texts(values: &[Value]) -> HashMap<u32, String> {
    (values.iter())
        .filter(|v| v.kind == "String64")
        .filter_map(|v| {
            let b = v.items.first()?;
            let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
            Some((v.hash, String::from_utf8_lossy(&b[..end]).into_owned()))
        })
        .collect()
}

/// Whether `map`, the map name, is set among `values`: a save is in play.
/// The title screen has none, and holds defaults rather than the save.
fn played(values: &[Value], map: u32) -> bool {
    (values.iter().find(|v| v.hash == map))
        .and_then(|v| v.items.first()?.first())
        .is_some_and(|&b| b != 0)
}

/// A one-word value's bytes as the word a save holds.
fn word(b: &[u8]) -> Option<u32> {
    let mut w = [0; 4];
    w.get_mut(..b.len())?.copy_from_slice(b);
    Some(u32::from_le_bytes(w))
}

/// The values a running game held when a session attached to it: what the
/// session's changes start from, so what's already set never comes as one.
#[derive(Debug, Default)]
pub struct Baseline {
    words: HashMap<u32, u32>,
    /// The placement flags set.
    pub keys: BTreeSet<u64>,
    /// A save was in play, so the values are its own, not the title
    /// screen's defaults.
    pub in_play: bool,
}

impl Baseline {
    /// A one-word value, as a save's `scalar` reads it.
    pub fn scalar(&self, hash: u32) -> Option<u32> {
        self.words.get(&hash).copied()
    }

    /// The tracker's flags set among them, as [`tracker::in_save`] reads a
    /// save's.
    pub fn flags(&self) -> impl Fn(Flag) -> bool + '_ {
        tracker::set_in(|h| self.scalar(h), |k| self.keys.contains(&k))
    }
}

/// Mutes values that change too often to read, like Link's position and
/// the play clock. Once muted, a value stays muted.
#[derive(Default)]
pub struct Noise(HashMap<u32, (Instant, u32)>);

impl Noise {
    /// Whether a change to `hash` at `now` should still print.
    pub fn allows(&mut self, hash: u32, now: Instant) -> bool {
        let (start, n) = self.0.entry(hash).or_insert((now, 0));
        if *n <= BURST && now - *start > WINDOW {
            (*start, *n) = (now, 0);
        }
        *n += 1;
        *n <= BURST
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ounce_formats::KEYED;

    use super::super::keys;
    use super::super::tests::{Flip, entry, game, hash, ints, keyed};
    use super::*;

    #[test]
    fn a_poll_reports_a_value_muted_once() {
        let gd = GameData::default();
        let flip = Flip(vec![ints([5, 1]), ints([5, 2])], 0.into());
        let mut poll = Poll::over(flip, 0x1000).unwrap();
        let mut seen = Vec::new();
        for _ in 0..8 {
            let (changes, muted) = poll.next(&gd, false, |_| true).unwrap();
            seen.push((changes.len(), muted));
        }
        let mut expected = vec![(1, vec![]); 5];
        expected.extend([(0, vec![hash(2, 1)]), (0, vec![]), (0, vec![])]);
        assert_eq!(seen, expected);
        assert_eq!(poll.next(&gd, true, |_| true).unwrap().0.len(), 1);
    }

    #[test]
    fn a_poll_reports_each_placement_flag_that_flips() {
        let gd = GameData::default();
        let at = |a, b| keyed(&[], &[], &[(1 << 63, a), (7, b)]);
        let flip = Flip(vec![at(false, true), at(true, false)], 0.into());
        assert_eq!(keys(&flip.0[0], 0x1000).unwrap(), BTreeSet::from([7]));
        let mut poll = Poll::over(flip, 0x1000).unwrap();
        let (changes, _) = poll.next(&gd, false, |_| true).unwrap();
        // A flip lands right after the manager's read, so the first poll
        // reads the second game and the next one the first.
        let shown: Vec<_> = (changes.iter())
            .map(|c| (c.key(), c.kind.as_str(), c.change.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                (Some(7), KEYED, "false -> true"),
                (Some(1 << 63), KEYED, "true -> false"),
            ]
        );
    }

    #[test]
    fn a_baseline_holds_the_first_look() {
        let base = Poll::over(ints([5, 7]), 0x1000).unwrap().baseline();
        assert_eq!(base.scalar(hash(2, 1)), Some(7));
        assert_eq!(base.scalar(hash(2, 9)), None);
        let flags = keyed(&[], &[], &[(7, true), (9, false)]);
        let base = Poll::over(flags, 0x1000).unwrap().baseline();
        assert_eq!(base.keys, BTreeSet::from([7]));
    }

    #[test]
    fn a_save_is_in_play_once_the_game_has_a_map_up() {
        let map = |bytes: &[u8]| Value {
            kind: "String64",
            hash: 7,
            items: vec![bytes.to_vec()],
        };
        assert!(played(&[map(b"FakeHill_Child\0\0")], 7));
        // The title screen: no map yet, the save's values are defaults.
        assert!(!played(&[map(b"\0\0\0\0")], 7));
        assert!(!played(&[map(b"FakeHill_Child\0")], 8));
    }

    #[test]
    fn a_poll_says_each_time_a_save_comes_into_play() {
        let named = |name: &[u8]| game(&[(16, vec![entry(16, &[(0x74, name)])])], &[]);
        let flip = Flip(vec![named(b""), named(b"FakeHill_Child")], 0.into());
        let mut poll = Poll::over(flip, 0x1000).unwrap();
        poll.map = hash(16, 0);
        let gd = GameData::default();
        let entered: Vec<bool> = (0..4)
            .map(|_| {
                poll.next(&gd, true, |_| true).unwrap();
                poll.entered()
            })
            .collect();
        // Attached in play; then the title screen, a new game, the title
        // screen again and a loaded save.
        assert_eq!(entered, [false, true, false, true]);
        assert!(poll.baseline().in_play);
    }

    #[test]
    fn noise_mutes_a_burst_for_good() {
        let (mut noise, start) = (Noise::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        let slow: Vec<bool> = (0..8).map(|k| noise.allows(1, at(k * 4000))).collect();
        assert!(slow.iter().all(|&q| q));
        let fast: Vec<bool> = (0..7).map(|k| noise.allows(2, at(k * 100))).collect();
        assert_eq!(fast, [true, true, true, true, true, false, false]);
        assert!(!noise.allows(2, at(60_000)));
    }
}
