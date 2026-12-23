//! `serve --timings`: each call's milliseconds and its parts', on
//! standard error.

use std::cell::RefCell;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The parts of the call this thread runs, while it's timed.
    static PARTS: RefCell<Option<Vec<(String, u128)>>> = const { RefCell::new(None) };
}

/// Time every call from now on, with the parts `zootr-live` times inside
/// the tools' verbs.
pub fn on() {
    ON.store(true, Ordering::Relaxed);
    zootr_live::dev::timing::noting(noted);
}

/// `work`, as part `name` of the call this thread runs.
pub fn part<T>(name: impl Display, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let done = work();
    noted(&name.to_string(), start.elapsed().as_millis());
    done
}

/// Part `name` of the call this thread runs took `ms`, while it's timed.
fn noted(name: &str, ms: u128) {
    PARTS.with_borrow_mut(|parts| {
        if let Some(parts) = parts {
            parts.push((name.to_owned(), ms));
        }
    });
}

/// `work` as tool `tool`'s call, logged with its parts once timings are on.
pub fn call<T>(tool: &str, work: impl FnOnce() -> T) -> T {
    if !ON.load(Ordering::Relaxed) {
        return work();
    }
    let ((done, parts), took) = timed(work);
    eprintln!("zootr-mcp timings: {}", line(tool, took, &parts));
    done
}

/// `work`, the parts it timed, and its milliseconds.
fn timed<T>(work: impl FnOnce() -> T) -> ((T, Vec<(String, u128)>), u128) {
    PARTS.set(Some(Vec::new()));
    let start = Instant::now();
    let done = work();
    let took = start.elapsed().as_millis();
    ((done, PARTS.take().unwrap_or_default()), took)
}

fn line(tool: &str, took: u128, parts: &[(String, u128)]) -> String {
    let parts: Vec<_> = parts.iter().map(|(p, ms)| format!("{p} {ms}")).collect();
    format!("{tool} {took} ms: {}", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timed_call_keeps_its_parts_in_order_and_an_untimed_one_none() {
        let ((said, parts), _) = timed(|| {
            part("state", || ());
            part("verdict", || {
                std::thread::sleep(std::time::Duration::from_millis(20))
            });
            "read"
        });
        assert_eq!(said, "read");
        let names: Vec<_> = parts.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, ["state", "verdict"]);
        assert!(parts[1].1 >= 20, "{parts:?}");
        part("FakePart", || ());
        assert_eq!(PARTS.take(), None, "kept only while a call is timed");
        let ((_, parts), _) = timed(|| part("FakeVerb", || noted("FakeLevel", 5)));
        let names: Vec<_> = parts.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            names,
            ["FakeLevel", "FakeVerb"],
            "a library's part inside a verb's"
        );
        let parts = [("state".to_owned(), 80), ("verdict".to_owned(), 300)];
        assert_eq!(
            line("state", 400, &parts),
            "state 400 ms: state 80, verdict 300"
        );
    }
}
