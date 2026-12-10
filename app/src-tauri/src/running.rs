//! Whether each target's game runs, as the app's reads ask it. A probe
//! spawns a process search per target, and the status poll, the Checks
//! page and the item grid each asked on every read, for each target: tens
//! of milliseconds a read. An answer is kept a second. Launching, quitting
//! and deleting still probe afresh ([`Target::running`]).

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use zootr::config::Target;

/// How long an answer stands.
const KEEP: Duration = Duration::from_secs(1);

/// The last answer for each target, by name, and when it was found.
static SEEN: Mutex<BTreeMap<String, (Instant, bool)>> = Mutex::new(BTreeMap::new());

/// Whether `target`'s game runs, as found within the last second.
pub(crate) fn running(target: &Target) -> bool {
    running_at(target, Instant::now(), Target::running)
}

/// [`running`] at `now`, finding a stale answer with `probe`.
fn running_at(target: &Target, now: Instant, probe: impl Fn(&Target) -> bool) -> bool {
    if let Some((at, up)) = SEEN.lock().unwrap().get(&target.name)
        && now.duration_since(*at) < KEEP
    {
        return *up;
    }
    let up = probe(target);
    SEEN.lock().unwrap().insert(target.name.clone(), (now, up));
    up
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn an_answer_stands_a_second_then_the_game_is_probed_again() {
        let target: Target = serde_json::from_value(serde_json::json!({
            "name": "FakeRunningTarget",
            "app": "/nowhere",
            "mod_dir": "/nowhere",
        }))
        .unwrap();
        let probes = Cell::new(0);
        let probe = |_: &Target| {
            probes.set(probes.get() + 1);
            probes.get() == 1
        };
        let start = Instant::now();
        assert!(running_at(&target, start, probe));
        assert!(running_at(
            &target,
            start + Duration::from_millis(900),
            probe
        ));
        assert_eq!(probes.get(), 1, "one probe within the second");
        assert!(!running_at(
            &target,
            start + Duration::from_millis(1_100),
            probe
        ));
        assert_eq!(probes.get(), 2);
    }
}
