//! Builds in the turn queue. A heavy build on a game machine takes as
//! much memory as a game, so it counts as one of the machine's games:
//! never more games and builds at once than the machine has games. A
//! build waits for room like a game does, and while it waits, freed
//! games go to it before any waiting session.

use std::process::Command;
use std::sync::mpsc;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use super::queue::{Game, Queue, machine};
use super::remote::{Ask, BUILD_RENEW, TurnConfig};

/// Seconds a build lasts with no word from its runner, which renews it
/// every [`BUILD_RENEW`].
pub const BUILD_LEASE: i64 = 120;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Build {
    pub name: String,
    /// The machine it runs on (`other`), not one of its games.
    pub machine: String,
    pub note: String,
    pub since: i64,
    /// Its last word: the lease runs from here.
    pub seen: i64,
    /// Running, or still waiting for room.
    pub running: bool,
}

impl Queue {
    /// How many games `m` runs.
    pub(super) fn slots(&self, m: &str) -> usize {
        (self.games.iter())
            .filter(|g| machine(&g.name) == m)
            .count()
    }

    /// What `m` runs or has promised, but game `except`: games played,
    /// `claimed` or swept, and builds (only running ones with `running`).
    pub(super) fn load(
        &self,
        m: &str,
        claimed: &[bool],
        except: Option<usize>,
        running: bool,
    ) -> usize {
        let busy = |(j, g): &(usize, &Game)| {
            machine(&g.name) == m
                && except != Some(*j)
                && (claimed.get(*j) == Some(&true)
                    || g.holder.is_some()
                    || g.maintainer
                    || g.sweep.is_some())
        };
        let games = self.games.iter().enumerate().filter(busy).count();
        let builds = (self.builds.iter())
            .filter(|b| b.machine == m && (b.running || !running))
            .count();
        games + builds
    }

    /// Build `name` asks to run on machine `m`: yes once the machine's
    /// games and running builds leave it room, and no build waits ahead
    /// of it. Until then it waits, and holds back games from waiters.
    pub fn build_start(&mut self, name: &str, m: &str, note: &str, now: i64) -> Result<bool> {
        ensure!(!name.is_empty(), "name the build with --session");
        let slots = self.slots(m);
        ensure!(slots > 0, "no game runs on {m}, so it takes no builds");
        let i = match self.builds.iter().position(|b| b.name == name) {
            Some(i) => i,
            None => {
                self.builds.push(Build {
                    name: name.into(),
                    machine: m.into(),
                    note: note.into(),
                    since: now,
                    seen: now,
                    running: false,
                });
                self.builds.len() - 1
            }
        };
        self.builds[i].seen = now;
        if self.builds[i].running {
            return Ok(true);
        }
        let first = (self.builds.iter()).find(|b| b.machine == m && !b.running);
        if first.is_some_and(|b| b.name != name) || self.load(m, &[], None, true) >= slots {
            return Ok(false);
        }
        self.builds[i].running = true;
        Ok(true)
    }

    /// Build `name` is still running.
    pub fn build_renew(&mut self, name: &str, now: i64) -> Result<()> {
        match self.builds.iter_mut().find(|b| b.name == name) {
            Some(b) => b.seen = now,
            None => bail!("the build {name} lapsed"),
        }
        Ok(())
    }

    /// Build `name` stopped, or gave up waiting.
    pub fn build_done(&mut self, name: &str) {
        self.builds.retain(|b| b.name != name);
    }

    /// Builds with no word past [`BUILD_LEASE`] are gone.
    pub(super) fn lapse_builds(&mut self, now: i64) {
        self.builds.retain(|b| now - b.seen < BUILD_LEASE);
    }
}

/// Run `cmd` as build `name` on machine `m`: wait for room, keep the
/// build renewed while it runs, then let the queue know it stopped.
/// Returns its exit code. A queue that can't be reached doesn't stop it.
pub fn run(turn: &TurnConfig, name: &str, m: &str, note: &str, cmd: &[String]) -> Result<i32> {
    let (program, args) = cmd.split_first().context("name the command after `--`")?;
    let start = || {
        turn.ask(Ask::BuildStart {
            name: name.into(),
            machine: m.into(),
            note: note.into(),
        })
    };
    let mut told = false;
    let queued = loop {
        match start() {
            Ok(a) if a.yes == Some(true) => break true,
            Ok(_) if !told => {
                eprintln!("waiting for room on {m}: its games and builds fill it");
                told = true;
            }
            Ok(_) => {}
            Err(e) if super::unreachable(&e) => {
                eprintln!("building anyway: {e:#}");
                break false;
            }
            Err(e) => return Err(e),
        }
        std::thread::sleep(BUILD_RENEW);
    };
    let (stop, stopped) = mpsc::channel::<()>();
    let renewer = queued.then(|| {
        let (turn, name) = (turn.clone(), name.to_owned());
        std::thread::spawn(move || {
            while stopped.recv_timeout(BUILD_RENEW) == Err(mpsc::RecvTimeoutError::Timeout) {
                let ask = Ask::BuildRenew { name: name.clone() };
                if let Err(e) = turn.ask(ask) {
                    eprintln!("renewing the build: {e:#}");
                }
            }
        })
    });
    let status = Command::new(program).args(args).status();
    drop(stop);
    if let Some(r) = renewer {
        let _ = r.join();
    }
    if queued && let Err(e) = turn.ask(Ask::BuildDone { name: name.into() }) {
        eprintln!("telling the queue the build stopped: {e:#}");
    }
    let status = status.with_context(|| format!("running {program}"))?;
    Ok(status.code().unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEASE: i64 = 900;
    const CAP: i64 = 180;

    /// A machine of three slots, as `other` is.
    fn slots() -> Queue {
        Queue::new(&["other".into(), "other-2".into(), "other-3".into()])
    }

    fn holding(q: &mut Queue, sessions: &[&str], now: i64) {
        for s in sessions {
            q.join(s, "", false, false, None, now).unwrap();
        }
        assert_eq!(q.tick(now, LEASE, CAP).len(), sessions.len());
    }

    #[test]
    fn a_build_waits_while_every_game_is_played_and_runs_once_one_frees() {
        let mut q = slots();
        holding(&mut q, &["a", "b", "c"], 0);
        assert!(!q.build_start("dk", "other", "tests", 1).unwrap());
        assert!(q.free("b"));
        q.tick(2, LEASE, CAP);
        assert!(q.build_start("dk", "other", "tests", 3).unwrap());
    }

    #[test]
    fn a_waiting_build_gets_a_freed_game_before_a_waiting_session() {
        let mut q = slots();
        holding(&mut q, &["a", "b", "c"], 0);
        assert!(!q.build_start("dk", "other", "", 1).unwrap());
        q.join("d", "", false, false, None, 1).unwrap();
        assert!(q.free("a"));
        assert!(q.tick(2, LEASE, CAP).is_empty(), "the build's room");
        assert!(q.build_start("dk", "other", "", 3).unwrap());
        q.build_done("dk");
        let grants = q.tick(4, LEASE, CAP);
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].session, "d");
    }

    #[test]
    fn while_a_build_runs_the_machine_hands_out_one_game_fewer() {
        let mut q = slots();
        assert!(q.build_start("dk", "other", "", 0).unwrap());
        for s in ["a", "b", "c"] {
            q.join(s, "", false, false, None, 0).unwrap();
        }
        assert_eq!(q.tick(1, LEASE, CAP).len(), 2);
        assert_eq!(q.waiting.len(), 1);
    }

    #[test]
    fn builds_start_in_the_order_they_asked() {
        let mut q = slots();
        holding(&mut q, &["a", "b", "c"], 0);
        assert!(!q.build_start("first", "other", "", 1).unwrap());
        assert!(!q.build_start("second", "other", "", 1).unwrap());
        q.free("a");
        q.tick(2, LEASE, CAP);
        assert!(!q.build_start("second", "other", "", 3).unwrap());
        assert!(q.build_start("first", "other", "", 3).unwrap());
    }

    #[test]
    fn a_build_with_no_word_lapses_and_frees_its_room() {
        let mut q = slots();
        assert!(q.build_start("dk", "other", "", 0).unwrap());
        q.build_renew("dk", BUILD_LEASE - 1).unwrap();
        q.tick(BUILD_LEASE, LEASE, CAP);
        assert_eq!(q.builds.len(), 1, "renewed, so still running");
        q.tick(2 * BUILD_LEASE, LEASE, CAP);
        assert!(q.builds.is_empty());
        assert!(q.build_renew("dk", 2 * BUILD_LEASE).is_err());
    }

    #[test]
    fn a_sweep_does_not_start_where_games_and_builds_fill_the_machine() {
        let mut q = slots();
        holding(&mut q, &["a"], 0);
        assert!(q.build_start("dk", "other", "", 0).unwrap());
        assert!(q.build_start("dk-2", "other", "", 0).unwrap());
        assert!(!q.sweep_start("other-3", "night", 1).unwrap());
        q.build_done("dk");
        assert!(q.sweep_start("other-3", "night", 2).unwrap());
    }

    #[test]
    fn a_build_needs_a_machine_with_games() {
        let mut q = slots();
        assert!(q.build_start("dk", "mac", "", 0).is_err());
        assert!(q.build_start("", "other", "", 0).is_err());
    }
}
