//! How long each phase of a teleport or warp took, on stderr when
//! `ZOOTR_DEV_TIMINGS` is set: the dev commands and the app's warps alike.
//! A program that times its own calls takes each phase as it ends too
//! ([`noting`]).

use std::sync::{LazyLock, OnceLock};
use std::time::Instant;

static ON: LazyLock<bool> = LazyLock::new(|| std::env::var_os("ZOOTR_DEV_TIMINGS").is_some());

/// What takes each phase's milliseconds as it ends, once set.
static NOTE: OnceLock<fn(&str, u128)> = OnceLock::new();

/// Hand every phase from now on to `note` as it ends, with its
/// milliseconds. The first one set stays.
pub fn noting(note: fn(&str, u128)) {
    let _ = NOTE.set(note);
}

/// Run `f`, noting how long `phase` took.
pub fn timed<T>(phase: &str, f: impl FnOnce() -> T) -> T {
    let note = NOTE.get();
    if !*ON && note.is_none() {
        return f();
    }
    let start = Instant::now();
    let out = f();
    let took = start.elapsed().as_millis();
    if *ON {
        eprintln!("timing {phase}: {took} ms");
    }
    if let Some(note) = note {
        note(phase, took);
    }
    out
}
