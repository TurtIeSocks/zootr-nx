//! A bug report saved in play, by two quick left stick clicks: the presses
//! told from the clicks the hook counts, and what the report says of the
//! game at that moment.

use std::time::{Duration, Instant};

use crate::dev::Dev;
use crate::live::Memory;
use crate::timeline::{Timeline, What};

/// How close two clicks are to ask for a report.
const TOGETHER: Duration = Duration::from_millis(600);
/// How many of the latest checks a report lists.
const LATEST: usize = 10;

/// The left stick's clicks as last read.
#[derive(Debug, Default)]
pub struct Clicks {
    /// None before the first read.
    count: Option<u32>,
    /// When a click with no second one yet was seen.
    first: Option<Instant>,
}

impl Clicks {
    /// Takes in the hook's `count` of clicks, read at `now`. True when two
    /// came together. A count below the last is a new game's, which counts
    /// from 0 again.
    pub fn read(&mut self, count: u32, now: Instant) -> bool {
        let new = (self.count).map_or(0, |was| count.saturating_sub(was));
        self.count = Some(count);
        self.first = self.first.filter(|at| now - *at <= TOGETHER);
        match (new, self.first) {
            (0, _) => false,
            (1, None) => {
                self.first = Some(now);
                false
            }
            _ => {
                self.first = None;
                true
            }
        }
    }
}

/// Where the game is now, a line each. What can't be read says why.
pub fn place<M: Memory>(dev: &Dev<M>) -> Vec<String> {
    let mut lines = match dev.state() {
        Ok(s) => vec![
            format!("Map: {}", s.map),
            format!("Age: {}", if s.child { "child" } else { "adult" }),
            format!("Loading: {}, in an event: {}", s.loading, s.event),
        ],
        Err(e) => vec![format!("The game's state couldn't be read: {e:#}")],
    };
    lines.push(match dev.looking() {
        Ok(l) => {
            let [x, y, z] = l.at;
            let faces = l.faces.to_degrees();
            format!("Link: {x:.2},{y:.2},{z:.2}, facing {faces:.0} degrees")
        }
        Err(e) => format!("Link's spot couldn't be read: {e:#}"),
    });
    lines
}

/// The last checks of `timeline`, newest first, a line each.
pub fn latest(timeline: &Timeline) -> Vec<String> {
    let checks = timeline.moments.iter().rev().filter_map(|m| {
        let What::Check {
            name, item_name, ..
        } = &m.what
        else {
            return None;
        };
        let time = m.time.map_or_else(String::new, clock);
        Some(format!("Check{time}: {name} gave {item_name}"))
    });
    checks.take(LATEST).collect()
}

/// Unix seconds as " at" the local time of day.
fn clock(time: u32) -> String {
    jiff::Timestamp::from_second(time.into()).map_or_else(
        |_| String::new(),
        |t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime(" at %H:%M:%S")
                .to_string()
        },
    )
}

#[cfg(test)]
mod tests {
    use zootr_seed::tracker::Got;

    use super::*;
    use crate::timeline::Moment;

    /// Whether each `(milliseconds, count)` read asks for a report.
    fn asks(reads: &[(u64, u32)]) -> Vec<bool> {
        let start = Instant::now();
        let mut clicks = Clicks::default();
        (reads.iter())
            .map(|&(ms, count)| clicks.read(count, start + Duration::from_millis(ms)))
            .collect()
    }

    #[test]
    fn two_clicks_together_ask_and_two_apart_dont() {
        assert_eq!(asks(&[(0, 5), (100, 6), (400, 7)]), [false, false, true]);
        assert_eq!(asks(&[(0, 5), (100, 6), (900, 7)]), [false; 3]);
        assert_eq!(asks(&[(0, 5), (100, 7)]), [false, true], "between reads");
    }

    #[test]
    fn a_third_click_starts_over_and_a_new_game_counts_afresh() {
        let third = asks(&[(0, 0), (100, 1), (200, 2), (300, 3), (400, 4)]);
        assert_eq!(third, [false, false, true, false, true]);
        assert_eq!(asks(&[(0, 9), (100, 0), (200, 1)]), [false; 3]);
    }

    #[test]
    fn the_latest_checks_come_newest_first_and_areas_stay_out() {
        let check = |n: usize| Moment {
            time: None,
            what: What::Check {
                hash: n as u64,
                name: format!("FakeCheck {n}"),
                area_name: "FakeArea".into(),
                item_name: "FakeItem".into(),
                got: Got::Trap,
            },
        };
        let area = Moment {
            time: None,
            what: What::Area {
                area_name: "FakeArea".into(),
                age: None,
            },
        };
        let moments = (0..12).map(check).chain([area]).collect();
        let lines = latest(&Timeline {
            moments,
            ..Default::default()
        });
        assert_eq!(lines.len(), LATEST);
        assert_eq!(lines[0], "Check: FakeCheck 11 gave FakeItem");
    }
}
