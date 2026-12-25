//! The time a wait for the game goes by. In a test a [`sleep`] costs
//! nothing: it puts the thread's own [`now`] ahead by as much, so a limit
//! of seconds is reached at once. Only for a loop whose game answers on its
//! own thread, as the tests' fakes do.

use std::time::{Duration, Instant};

#[cfg(test)]
thread_local! {
    /// How far this thread's sleeps have put its clock ahead.
    static AHEAD: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

pub(crate) fn now() -> Instant {
    #[cfg(test)]
    return Instant::now() + AHEAD.get();
    #[cfg(not(test))]
    Instant::now()
}

pub(crate) fn sleep(d: Duration) {
    #[cfg(test)]
    AHEAD.set(AHEAD.get() + d);
    #[cfg(not(test))]
    std::thread::sleep(d);
}

/// How long it has been since `start`, a [`now`] of this thread.
pub(crate) fn since(start: Instant) -> Duration {
    now().duration_since(start)
}
