//! Builds in the turn queue. Builds have a pool of their own: at most
//! [`MAX_BUILDS`] run on a machine, whatever its games do, and only while
//! the machine has [`MIN_AVAILABLE_KB`] of memory available (each build
//! runs in a capped memory scope). Builds start in the order they asked.
//! They no longer take a game's room, so freed games go to sessions only.

use std::process::Command;
use std::sync::mpsc;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use super::queue::{Game, Queue, machine};
use super::remote::{Ask, BUILD_RENEW, TurnConfig};

/// Most builds running at once on one machine.
pub const MAX_BUILDS: usize = 3;

/// Memory a machine must have available (`MemAvailable`, in kB) for a
/// build to start: 16 GB.
pub const MIN_AVAILABLE_KB: u64 = 16 * 1024 * 1024;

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
    /// `claimed` or swept.
    pub(super) fn load(&self, m: &str, claimed: &[bool], except: Option<usize>) -> usize {
        let busy = |(j, g): &(usize, &Game)| {
            machine(&g.name) == m
                && except != Some(*j)
                && (claimed.get(*j) == Some(&true)
                    || g.holder.is_some()
                    || g.maintainer
                    || g.sweep.is_some())
        };
        self.games.iter().enumerate().filter(busy).count()
    }

    /// Build `name` asks to run on machine `m`: yes once fewer than
    /// [`MAX_BUILDS`] builds run there, the machine has [`MIN_AVAILABLE_KB`]
    /// available (`available_kb`, `None` when it can't be read, which
    /// doesn't hold a build), and no build waits ahead of it.
    pub fn build_start(
        &mut self,
        name: &str,
        m: &str,
        note: &str,
        now: i64,
        available_kb: Option<u64>,
    ) -> Result<bool> {
        ensure!(!name.is_empty(), "name the build with --session");
        ensure!(
            self.slots(m) > 0,
            "no game runs on {m}, so it takes no builds"
        );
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
        let running = (self.builds.iter())
            .filter(|b| b.machine == m && b.running)
            .count();
        let short = available_kb.is_some_and(|kb| kb < MIN_AVAILABLE_KB);
        if first.is_some_and(|b| b.name != name) || running >= MAX_BUILDS || short {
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
                eprintln!("waiting for room on {m}: its builds or memory fill it");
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

    const PLENTY: Option<u64> = Some(MIN_AVAILABLE_KB);

    fn build(q: &mut Queue, name: &str, now: i64) -> bool {
        q.build_start(name, "other", "", now, PLENTY).unwrap()
    }

    #[test]
    fn three_games_and_a_build_start_together() {
        let mut q = slots();
        holding(&mut q, &["a", "b", "c"], 0);
        assert!(build(&mut q, "dk", 1));
    }

    #[test]
    fn a_fourth_build_waits_until_one_stops() {
        let mut q = slots();
        for n in ["b1", "b2", "b3"] {
            assert!(build(&mut q, n, 0));
        }
        assert!(!build(&mut q, "b4", 1));
        q.build_done("b2");
        assert!(build(&mut q, "b4", 2));
    }

    #[test]
    fn low_memory_holds_the_first_build() {
        let mut q = slots();
        let low = Some(MIN_AVAILABLE_KB - 1);
        assert!(!q.build_start("dk", "other", "", 0, low).unwrap());
        assert!(!q.builds[0].running);
        assert!(q.build_start("dk", "other", "", 1, PLENTY).unwrap());
        assert!(
            q.build_start("dk-2", "other", "", 2, None).unwrap(),
            "unread memory holds nothing"
        );
    }

    #[test]
    fn builds_start_in_the_order_they_asked() {
        let mut q = slots();
        let low = Some(0);
        assert!(!q.build_start("first", "other", "", 1, low).unwrap());
        assert!(!q.build_start("second", "other", "", 1, low).unwrap());
        assert!(!build(&mut q, "second", 3));
        assert!(build(&mut q, "first", 3));
        assert!(build(&mut q, "second", 4));
    }

    #[test]
    fn builds_leave_games_their_slots() {
        let mut q = slots();
        for n in ["b1", "b2", "b3"] {
            assert!(build(&mut q, n, 0));
        }
        holding(&mut q, &["a", "b", "c"], 1);
    }

    #[test]
    fn a_build_with_no_word_lapses_and_frees_its_room() {
        let mut q = slots();
        assert!(build(&mut q, "dk", 0));
        q.build_renew("dk", BUILD_LEASE - 1).unwrap();
        q.tick(BUILD_LEASE, LEASE, CAP);
        assert_eq!(q.builds.len(), 1, "renewed, so still running");
        q.tick(2 * BUILD_LEASE, LEASE, CAP);
        assert!(q.builds.is_empty());
        assert!(q.build_renew("dk", 2 * BUILD_LEASE).is_err());
    }

    #[test]
    fn a_sweep_does_not_start_where_games_fill_the_machine() {
        let mut q = slots();
        holding(&mut q, &["a", "b"], 0);
        assert!(!q.sweep_start("other-3", "night", 1).unwrap());
        q.free("b");
        q.tick(2, LEASE, CAP);
        assert!(q.sweep_start("other-3", "night", 3).unwrap());
    }

    #[test]
    fn a_build_needs_a_machine_with_games() {
        let mut q = slots();
        assert!(q.build_start("dk", "mac", "", 0, PLENTY).is_err());
        assert!(q.build_start("", "other", "", 0, PLENTY).is_err());
    }
}
