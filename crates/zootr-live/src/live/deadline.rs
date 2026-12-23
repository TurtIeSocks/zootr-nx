//! A deadline on the connection to the running game, shared by every handle
//! made from one, so another thread can end a wait in progress.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::Unanswered;

/// What a verb with a budget of its own gets on top of it.
pub const GRACE: Duration = Duration::from_secs(5);

/// When talking to the game must end. Clones share one deadline; unset by
/// default, so nothing waits less than it did.
#[derive(Clone, Debug, Default)]
pub struct Deadline(Arc<Mutex<Option<Instant>>>);

impl Deadline {
    /// End at `at`, or never with `None`.
    pub fn set(&self, at: Option<Instant>) {
        *self.0.lock().unwrap() = at;
    }

    /// End `d` from now.
    pub fn within(&self, d: Duration) {
        self.set(Instant::now().checked_add(d));
    }

    /// End now: a cancel.
    pub fn now(&self) {
        self.set(Some(Instant::now()));
    }

    /// The time left, `None` while unset, or [`OutOfTime`] once it has passed.
    pub fn left(&self) -> Result<Option<Duration>, OutOfTime> {
        let Some(at) = *self.0.lock().unwrap() else {
            return Ok(None);
        };
        match at.checked_duration_since(Instant::now()) {
            Some(left) if !left.is_zero() => Ok(Some(left)),
            _ => Err(OutOfTime),
        }
    }
}

/// The deadline passed before the game answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfTime;

impl std::fmt::Display for OutOfTime {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("out of time")
    }
}

impl std::error::Error for OutOfTime {}

/// Whether `err` ends this call's talk with the game: out of time, or a
/// request the game never answered ([`Unanswered`]).
pub fn is_final(err: &anyhow::Error) -> bool {
    err.chain()
        .any(|e| e.is::<OutOfTime>() || e.is::<Unanswered>())
}

/// A read that may find nothing mapped: `None` for one that failed, unless
/// the game is out of time or answers no more ([`is_final`]).
pub(super) fn or_none<T>(read: anyhow::Result<T>) -> anyhow::Result<Option<T>> {
    match read {
        Ok(got) => Ok(Some(got)),
        Err(e) if is_final(&e) => Err(e),
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;

    #[test]
    fn clones_share_one_deadline_unset_until_set() {
        let (a, b) = (Deadline::default(), Deadline::default());
        let shared = a.clone();
        assert_eq!(a.left(), Ok(None));
        shared.within(Duration::from_secs(60));
        assert!(a.left().unwrap().unwrap() > Duration::from_secs(59));
        shared.now();
        assert_eq!(a.left(), Err(OutOfTime));
        assert_eq!(b.left(), Ok(None));
        a.set(None);
        assert_eq!(shared.left(), Ok(None));
    }

    #[test]
    fn a_final_error_is_found_under_context() {
        let err = Err::<(), _>(OutOfTime).context("reading Link").unwrap_err();
        assert!(is_final(&err));
        assert_eq!(format!("{err:#}"), "reading Link: out of time");
        let hung = Unanswered {
            cmd: "mem_read".into(),
            within: Duration::from_secs(30),
        };
        let err = Err::<(), _>(hung).context("reading Link").unwrap_err();
        assert!(is_final(&err));
        assert!(!is_final(&anyhow::anyhow!("the game refused it")));
    }
}
