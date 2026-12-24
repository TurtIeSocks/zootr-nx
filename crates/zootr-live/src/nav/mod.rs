//! Getting Link around a map of the running game: walking a route, using
//! what's there, and reading where he is. The map itself, its graph and its
//! routes are [`zootr_derive::nav`].

use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::Result;

pub mod act;
pub mod breach;
pub mod door;
pub mod drive;
pub mod fish;
pub mod here;
pub mod leap;
mod moved;
pub mod plan;
pub mod reach;
pub mod scene;
pub mod shove;
#[cfg(test)]
pub(crate) mod sim;
pub mod sink;
pub mod touched;
pub mod trace;
pub mod went;

/// Read every `tick` until a read is `still` beside the one before it, for
/// at most `limit`: the last read, and whether it was.
fn until_still<T: Copy>(
    mut read: impl FnMut() -> Result<T>,
    still: impl Fn(T, T) -> bool,
    tick: Duration,
    limit: Duration,
) -> Result<(T, bool)> {
    let start = Instant::now();
    let mut was = read()?;
    loop {
        sleep(tick);
        let now = read()?;
        let stopped = still(was, now);
        if stopped || start.elapsed() >= limit {
            return Ok((now, stopped));
        }
        was = now;
    }
}
