//! A granted game's hold, kept renewed with the queue alone. A renewal
//! that can't reach the queue is tried again sooner; the hold is lost on
//! a refusal, or once its lease has run out with no renewal getting
//! through. The local turn file is never taken for the queue's answer.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};

use super::{Ask, here, unreachable};
use crate::config::Config;

/// How often a kept hold is renewed: well inside the lease.
pub const RENEW: Duration = Duration::from_secs(5 * 60);
/// How soon a renewal that couldn't reach the queue is tried again.
pub const RETRY: Duration = Duration::from_secs(20);
/// How long a hold lasts unrenewed, as the queue keeps it by default.
pub const LEASE: Duration = Duration::from_secs(super::remote::LEASE as u64);

/// What one renewal of a hold found.
#[derive(Debug)]
pub enum Renewed {
    Held,
    /// The queue said no: the hold is gone.
    Refused(anyhow::Error),
    /// The queue couldn't be asked.
    Unreached(anyhow::Error),
}

impl Renewed {
    /// Held, or why not.
    pub fn held(self) -> Result<()> {
        match self {
            Renewed::Held => Ok(()),
            Renewed::Refused(e) | Renewed::Unreached(e) => Err(e),
        }
    }
}

/// Renew `session`'s hold with the queue.
pub fn renewed(session: &str) -> Renewed {
    let turn = match Config::load() {
        Ok(config) => config.turn,
        Err(e) => return Renewed::Unreached(e),
    };
    if !turn.remote() {
        return Renewed::Refused(anyhow!("no turn queue is set: set turn.url in the config"));
    }
    let ask = Ask::Renew {
        session: session.into(),
        here: turn.here.clone(),
        look: false,
    };
    match turn.ask(ask) {
        Ok(held) => match here(&turn, session, held.game.as_deref()) {
            Ok(()) => Renewed::Held,
            Err(e) => Renewed::Refused(e),
        },
        Err(e) if unreachable(&e) => Renewed::Unreached(e),
        Err(e) => Renewed::Refused(e),
    }
}

/// A hold renewed on a thread of its own.
pub struct Kept {
    /// Dropped, the renewals stop.
    pub stop: Sender<()>,
    /// Gets why once the hold is lost, and closes with nothing once
    /// stopped.
    pub lost: Receiver<String>,
}

/// `session`'s hold, renewed with the queue every [`RENEW`].
pub fn queued(session: String) -> Kept {
    keep(RENEW, RETRY, LEASE, move || renewed(&session))
}

/// A hold renewed with `renew` every `every`, or `retry` after a renewal
/// that couldn't reach the queue, until a refusal or `lease` with none
/// getting through.
pub fn keep(
    every: Duration,
    retry: Duration,
    lease: Duration,
    mut renew: impl FnMut() -> Renewed + Send + 'static,
) -> Kept {
    let (stop, stopped) = channel();
    let (lose, lost) = channel();
    std::thread::spawn(move || {
        let mut through = Instant::now();
        let mut wait = every;
        loop {
            if stopped.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) {
                return;
            }
            let why = match renew() {
                Renewed::Held => {
                    (through, wait) = (Instant::now(), every);
                    continue;
                }
                Renewed::Unreached(e) if through.elapsed() < lease => {
                    eprintln!("renewing the hold: {e:#}: trying again");
                    wait = retry;
                    continue;
                }
                Renewed::Unreached(e) => {
                    format!("no renewal reached the queue within the lease: {e:#}")
                }
                Renewed::Refused(e) => format!("{e:#}"),
            };
            let _ = lose.send(why);
            return;
        }
    });
    Kept { stop, lost }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use super::*;

    const TICK: Duration = Duration::from_millis(10);

    /// A hold renewed from `script`, then held.
    fn scripted(
        script: impl IntoIterator<Item = Renewed>,
        lease: Duration,
    ) -> (Kept, Arc<Mutex<u32>>) {
        let script = Mutex::new(VecDeque::from_iter(script));
        let asked = Arc::new(Mutex::new(0));
        let count = asked.clone();
        let renew = move || {
            *count.lock().unwrap() += 1;
            script.lock().unwrap().pop_front().unwrap_or(Renewed::Held)
        };
        (keep(TICK * 5, TICK, lease, renew), asked)
    }

    fn unreached() -> Renewed {
        Renewed::Unreached(anyhow!("the fake queue is down"))
    }

    #[test]
    fn renewals_that_cant_reach_the_queue_are_retried_and_a_refusal_loses_the_hold() {
        let script = [unreached(), unreached(), unreached(), Renewed::Held];
        let (kept, asked) = scripted(script, Duration::from_secs(60));
        std::thread::sleep(TICK * 20);
        assert!(kept.lost.try_recv().is_err(), "still held");
        assert!(*asked.lock().unwrap() >= 5, "retried sooner");
        let refused = Renewed::Refused(anyhow!("FakeOther holds it"));
        let (kept, _) = scripted([unreached(), refused], Duration::from_secs(60));
        let why = kept.lost.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(why.contains("FakeOther holds it"), "{why}");
    }

    #[test]
    fn a_lease_run_out_with_no_renewal_getting_through_loses_the_hold() {
        let (kept, _) = scripted(std::iter::repeat_with(unreached).take(1000), TICK * 8);
        let why = kept.lost.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(why.contains("within the lease"), "{why}");
    }

    #[test]
    fn a_stopped_hold_renews_no_more_and_isnt_lost() {
        let (kept, asked) = scripted([], Duration::from_secs(60));
        drop(kept.stop);
        assert!(
            kept.lost.recv_timeout(Duration::from_secs(5)).is_err(),
            "stopped, not lost"
        );
        let after = *asked.lock().unwrap();
        std::thread::sleep(TICK * 10);
        assert_eq!(*asked.lock().unwrap(), after);
    }
}
