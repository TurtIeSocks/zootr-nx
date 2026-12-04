//! How long each phase of a teleport or warp took, on stderr when
//! `ZOOTR_DEV_TIMINGS` is set: the dev commands and the app's warps alike.

use std::sync::LazyLock;
use std::time::Instant;

static ON: LazyLock<bool> = LazyLock::new(|| std::env::var_os("ZOOTR_DEV_TIMINGS").is_some());

/// Run `f`, noting how long `phase` took.
pub fn timed<T>(phase: &str, f: impl FnOnce() -> T) -> T {
    if !*ON {
        return f();
    }
    let start = Instant::now();
    let out = f();
    eprintln!("timing {phase}: {} ms", start.elapsed().as_millis());
    out
}
