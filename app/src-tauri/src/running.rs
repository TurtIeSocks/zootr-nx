//! Whether each target's game runs, as the app's reads ask it. A probe
//! spawns a process search per target, and the status poll, the Checks
//! page and the item grid each asked on every read, for each target: tens
//! of milliseconds a read. An answer is kept a second. Launching, quitting
//! and deleting still probe afresh ([`Target::running`]).

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use zootr_services::config::Target;

/// The last answer to one slow question for each target, by name, and when
/// it was found.
pub(crate) struct Answers {
    /// How long an answer stands.
    keep: Duration,
    seen: Mutex<BTreeMap<String, (Instant, bool)>>,
}

impl Answers {
    pub(crate) const fn standing(keep: Duration) -> Self {
        Self {
            keep,
            seen: Mutex::new(BTreeMap::new()),
        }
    }

    /// `target`'s answer as it stands at `now`, a stale one found again
    /// with `probe`.
    pub(crate) fn at(
        &self,
        target: &Target,
        now: Instant,
        probe: impl Fn(&Target) -> bool,
    ) -> bool {
        if let Some((at, answer)) = self.seen.lock().unwrap().get(&target.name)
            && now.duration_since(*at) < self.keep
        {
            return *answer;
        }
        let answer = probe(target);
        let mut seen = self.seen.lock().unwrap();
        seen.insert(target.name.clone(), (now, answer));
        answer
    }
}

static RUNNING: Answers = Answers::standing(Duration::from_secs(1));

/// Whether `target`'s game runs, as found within the last second.
pub(crate) fn running(target: &Target) -> bool {
    RUNNING.at(target, Instant::now(), Target::running)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn target(name: &str) -> Target {
        let json = serde_json::json!({"name": name, "app": "/nowhere", "mod_dir": "/nowhere"});
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn an_answer_stands_a_second_then_the_game_is_probed_again() {
        let (answers, target) = (
            Answers::standing(Duration::from_secs(1)),
            target("FakeGame"),
        );
        let probes = Cell::new(0);
        let probe = |_: &Target| {
            probes.set(probes.get() + 1);
            probes.get() == 1
        };
        let start = Instant::now();
        let at = |ms| answers.at(&target, start + Duration::from_millis(ms), probe);
        assert!(at(0));
        assert!(at(900));
        assert_eq!(probes.get(), 1, "one probe within the second");
        assert!(!at(1_100));
        assert_eq!(probes.get(), 2);
    }

    /// One picked within two seconds of another used to get the other's
    /// answer to whether the harness runs its game.
    #[test]
    fn each_target_has_its_own_answer() {
        let answers = Answers::standing(Duration::from_secs(1));
        let (now, probe) = (Instant::now(), |t: &Target| t.name == "FakeAgents");
        assert!(answers.at(&target("FakeAgents"), now, probe));
        assert!(!answers.at(&target("FakeHers"), now, probe));
    }
}
