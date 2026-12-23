//! Sweeps in the turn queue: a sweep (the night run) takes a game only while
//! no one wants it, and steps aside at its next row boundary once asked.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::queue::{Game, Queue, machine, suits};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sweep {
    pub name: String,
    /// Asked to step aside at its next row boundary, since then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yielding: Option<i64>,
    /// When it last asked anything: one quiet past the lease has died.
    #[serde(default)]
    pub seen: i64,
}

impl Queue {
    /// Sweep `name` asks to run on `game`: yes once no one holds it, the
    /// maintainer isn't playing, and no one waits who could have a game
    /// now, and the machine plays one game at most besides (`Queue::room`). A
    /// `both` waiter counts only once every machine is open to it, an `on`
    /// waiter only for a game it [`suits`]. Another sweep on the game keeps
    /// it until it stops or lapses ([`tick`](Self::tick)); the same sweep
    /// asking again starts afresh, since nothing still wants it to step
    /// aside.
    pub fn sweep_start(&mut self, game: &str, name: &str, now: i64) -> Result<bool> {
        let idle = (self.waiting.iter()).all(|w| {
            (w.both && !self.all_open_to(&w.session))
                || w.on.as_deref().is_some_and(|o| !suits(o, game))
        });
        let unclaimed = vec![false; self.games.len()];
        let m = machine(game);
        let j = self.games.iter().position(|g| g.name == game);
        let full = self.load(m, &unclaimed, j) >= self.slots(m);
        let crowded = self.taken(m, &unclaimed) > 1 || full;
        let g = self.game(game)?;
        let other = g.sweep.as_ref().is_some_and(|s| s.name != name);
        if g.holder.is_some() || g.maintainer || !idle || crowded || other {
            return Ok(false);
        }
        g.sweep = Some(Sweep {
            name: name.into(),
            yielding: None,
            seen: now,
        });
        Ok(true)
    }

    /// Whether sweep `name` must step aside from `game` at this row
    /// boundary: asked to, or already counted as gone. Asking shows it's
    /// still alive.
    pub fn sweep_yields(&mut self, game: &str, name: &str, now: i64) -> bool {
        let sweep = (self.games.iter_mut())
            .find(|g| g.name == game)
            .and_then(|g| g.sweep.as_mut())
            .filter(|s| s.name == name);
        match sweep {
            Some(s) => {
                s.seen = now;
                s.yielding.is_some()
            }
            None => true,
        }
    }

    /// Sweep `name` stopped on `game`.
    pub fn sweep_done(&mut self, game: &str, name: &str) -> Result<()> {
        let g = self.game(game)?;
        if g.sweep.as_ref().is_some_and(|s| s.name == name) {
            g.sweep = None;
        }
        Ok(())
    }
}

impl Game {
    /// Ask its sweep to step aside from `now`, unless asked already.
    /// Whether it has one.
    pub(super) fn ask_aside(&mut self, now: i64) -> bool {
        match self.sweep.as_mut() {
            Some(s) => {
                s.yielding.get_or_insert(now);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::queue::fixtures::*;
    use super::*;

    #[test]
    fn a_sweep_steps_aside_for_a_waiter_then_resumes_once_no_one_wants_the_game() {
        let mut q = Queue::new(&["far".into()]);
        assert!(q.sweep_start("far", "night", 0).unwrap());
        assert!(!q.sweep_yields("far", "night", 0));
        q.join("a", "", false, false, None, 10).unwrap();
        assert!(granted(&mut q, 10).is_empty(), "the sweep goes first");
        assert!(q.sweep_yields("far", "night", 0));
        q.sweep_done("far", "night").unwrap();
        assert_eq!(granted(&mut q, 40), [pair("a", "far")]);
        assert!(!q.sweep_start("far", "night", 0).unwrap(), "held");
        q.free("a");
        assert!(q.sweep_start("far", "night", 0).unwrap());
    }

    #[test]
    fn a_second_sweep_waits_for_the_first_and_leaves_its_step_aside_be() {
        let mut q = Queue::new(&["far".into()]);
        assert!(q.sweep_start("far", "night", 0).unwrap());
        q.take("far", 3).unwrap();
        q.leave("far").unwrap();
        assert!(!q.sweep_start("far", "day", 0).unwrap());
        assert!(
            q.sweep_yields("far", "night", 0),
            "still asked to step aside"
        );
        q.sweep_done("far", "night").unwrap();
        assert!(q.sweep_start("far", "day", 0).unwrap());
    }

    #[test]
    fn a_sweep_that_died_without_a_word_lapses_for_the_next() {
        let mut q = Queue::new(&["far".into()]);
        assert!(q.sweep_start("far", "night", 0).unwrap());
        assert!(!q.sweep_yields("far", "night", 100));
        granted(&mut q, 100 + LEASE - 1);
        assert!(!q.sweep_start("far", "day", 100 + LEASE - 1).unwrap());
        granted(&mut q, 100 + LEASE);
        assert!(q.sweep_start("far", "day", 100 + LEASE).unwrap());
        assert!(
            q.sweep_yields("far", "night", 100 + LEASE),
            "not its game now"
        );
    }

    #[test]
    fn a_sweep_kept_from_before_seen_gets_a_lease_from_the_load() {
        let old = r#"{"games":[{"name":"far","sweep":{"name":"night"}}],"waiting":[]}"#;
        let mut q: Queue = serde_json::from_str(old).unwrap();
        let load = 1_000_000;
        q.loaded(load);
        granted(&mut q, load + 1);
        assert!(!q.sweep_start("far", "day", load + 1).unwrap());
        granted(&mut q, load + LEASE);
        assert!(q.sweep_start("far", "day", load + LEASE).unwrap());
    }

    #[test]
    fn a_sweep_still_mid_row_past_the_cap_counts_as_gone() {
        let mut q = Queue::new(&["far".into()]);
        q.sweep_start("far", "night", 0).unwrap();
        q.join("a", "", false, false, None, 0).unwrap();
        assert!(granted(&mut q, 0).is_empty());
        assert!(granted(&mut q, CAP - 1).is_empty());
        assert_eq!(granted(&mut q, CAP), [pair("a", "far")]);
        assert!(q.sweep_yields("far", "night", 0));
    }

    #[test]
    fn with_the_first_game_held_a_waiter_asks_the_sweep_on_the_next_to_step_aside() {
        let mut q = queue();
        q.join("x", "", false, false, None, 0).unwrap();
        granted(&mut q, 0);
        assert!(q.sweep_start("far", "night", 0).unwrap());
        q.join("a", "", false, false, None, 1).unwrap();
        assert!(granted(&mut q, 1).is_empty());
        assert!(q.sweep_yields("far", "night", 0));
    }

    #[test]
    fn the_maintainer_playing_asks_the_sweep_to_step_aside() {
        let mut q = Queue::new(&["far".into()]);
        q.sweep_start("far", "night", 0).unwrap();
        q.take("far", 3).unwrap();
        assert!(q.sweep_yields("far", "night", 0));
        assert!(!q.sweep_start("far", "night", 0).unwrap());
    }

    #[test]
    fn a_sweep_starts_on_a_game_no_waiter_wants() {
        let mut q = queue();
        q.join("x", "", false, false, None, 0).unwrap();
        granted(&mut q, 0);
        q.join("a", "", false, false, Some("near"), 1).unwrap();
        assert!(q.sweep_start("far", "night", 0).unwrap());
        assert!(!q.sweep_yields("far", "night", 0));
        assert!(granted(&mut q, 2).is_empty());
        assert!(!q.sweep_yields("far", "night", 0), "a wants near only");
    }

    #[test]
    fn a_both_waiter_leaves_a_sweep_be_until_every_other_game_is_free() {
        let mut q = queue();
        q.join("x", "", false, false, None, 0).unwrap();
        granted(&mut q, 0);
        assert!(q.sweep_start("far", "night", 0).unwrap());
        q.join("ab", "", false, true, None, 1).unwrap();
        assert_eq!(granted(&mut q, 1), []);
        assert!(!q.sweep_yields("far", "night", 0), "near is still held");
        q.sweep_done("far", "night").unwrap();
        assert!(
            q.sweep_start("far", "night", 0).unwrap(),
            "ab can't be served yet"
        );
        q.free("x");
        assert_eq!(granted(&mut q, 2), []);
        assert!(q.sweep_yields("far", "night", 0));
        q.join("b", "", false, false, None, 3).unwrap();
        assert_eq!(
            granted(&mut q, 3),
            [],
            "ab claims near while far's sweep steps aside"
        );
        q.sweep_done("far", "night").unwrap();
        assert_eq!(granted(&mut q, 4), [pair("ab", "near"), pair("ab", "far")]);
    }

    #[test]
    fn beside_a_sweep_a_machine_plays_one_game_more_and_leaves_the_sweep_be() {
        let mut q = slots();
        assert!(q.sweep_start("far", "night", 0).unwrap());
        for w in ["a", "b"] {
            q.join(w, "", false, false, Some("far"), 1).unwrap();
        }
        assert_eq!(granted(&mut q, 1), [pair("a", "far-2")]);
        assert!(
            !q.sweep_yields("far", "night", 0),
            "b waits, the sweep runs"
        );
        q.join("c", "", false, false, None, 2).unwrap();
        assert_eq!(granted(&mut q, 2), [pair("c", "near")], "near has no sweep");
        q.sweep_done("far", "night").unwrap();
        assert_eq!(granted(&mut q, 3), [pair("b", "far")]);
    }

    #[test]
    fn a_sweep_waits_while_two_slots_of_its_machine_play() {
        let mut q = slots();
        q.join("a", "", false, false, Some("far-2"), 0).unwrap();
        q.join("b", "", false, false, Some("far-3"), 0).unwrap();
        assert_eq!(granted(&mut q, 0), [pair("a", "far-2"), pair("b", "far-3")]);
        assert!(!q.sweep_start("far", "night", 0).unwrap());
        q.free("b");
        assert!(q.sweep_start("far", "night", 0).unwrap());
    }
}
