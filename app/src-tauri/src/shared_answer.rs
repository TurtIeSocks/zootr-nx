//! One answer for everyone who asks a slow question at about the same time:
//! the map, the minimap and the Checks page each poll where Link is, and
//! only one of them needs to ask the game.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::anyhow;

/// The last answer, a failure too, and when it came.
pub(crate) struct Shared<T> {
    /// How long an answer stands.
    keep: Duration,
    last: Mutex<Option<(Instant, Result<T, String>)>>,
}

impl<T: Clone> Shared<T> {
    pub(crate) const fn standing(keep: Duration) -> Self {
        Self {
            keep,
            last: Mutex::new(None),
        }
    }

    /// The last answer while it stands, else what `find` answers. Whoever
    /// asks meanwhile waits for that one.
    pub(crate) fn ask(&self, find: impl FnOnce() -> anyhow::Result<T>) -> anyhow::Result<T> {
        let mut last = self.last.lock().unwrap();
        let answer = match last.as_ref() {
            Some((at, answer)) if at.elapsed() < self.keep => answer.clone(),
            _ => {
                let found = find().map_err(|e| format!("{e:#}"));
                *last = Some((Instant::now(), found.clone()));
                found
            }
        };
        answer.map_err(|e| anyhow!(e))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    use super::*;

    #[test]
    fn askers_at_once_share_one_answer_a_failure_too() {
        for ok in [true, false] {
            let shared = Shared::standing(Duration::from_secs(60));
            let asked = AtomicU32::new(0);
            let find = || {
                asked.fetch_add(1, Relaxed);
                std::thread::sleep(Duration::from_millis(20));
                ok.then_some(7).ok_or_else(|| anyhow!("no game"))
            };
            std::thread::scope(|s| {
                for _ in 0..4 {
                    s.spawn(|| {
                        let got = shared.ask(find).map_err(|e| e.to_string());
                        assert_eq!(got, ok.then_some(7).ok_or("no game".into()));
                    });
                }
            });
            assert_eq!(asked.load(Relaxed), 1);
        }
    }

    #[test]
    fn a_stale_answer_is_found_again() {
        let shared = Shared::standing(Duration::ZERO);
        assert_eq!(shared.ask(|| Ok(1)).unwrap(), 1);
        assert_eq!(shared.ask(|| Ok(2)).unwrap(), 2);
    }
}
