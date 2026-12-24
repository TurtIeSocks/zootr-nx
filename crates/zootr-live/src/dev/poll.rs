//! Looking until something holds.

use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::Result;

/// Ask `ready` every `tick` until it holds, for at most `limit`: whether it
/// did. It's asked once even with no time at all.
pub(crate) fn poll(
    limit: Duration,
    tick: Duration,
    mut ready: impl FnMut() -> Result<bool>,
) -> Result<bool> {
    let start = Instant::now();
    loop {
        if ready()? {
            return Ok(true);
        }
        if start.elapsed() >= limit {
            return Ok(false);
        }
        sleep(tick);
    }
}
