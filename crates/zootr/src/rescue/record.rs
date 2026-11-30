//! A rescue's record as the app reports it: read from a save, or followed
//! through the live game's changes, with the exit that led to the stuck
//! arrival and the issue to file about it.

use anyhow::Result;
use ounce_formats::{Romfs, Save};
use serde::Serialize;
use zootr_hook::rescue::{CHILD, COUNT, FAILED};

use crate::entrances::Table;
use crate::generate::Door;
use crate::savefile::Change;
use crate::world::Era;

/// The last rescue, and how many there were.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub count: i32,
    /// The stuck arrival's map and arrival point.
    pub map: String,
    pub spot: String,
    pub child: bool,
}

impl Record {
    /// From a save, `None` on one with no rescue.
    pub fn read(save: &Save) -> Option<Self> {
        let scalar = |hash| save.scalar(save.get(hash)?);
        let text = |hash| save.strings(save.get(hash)?)?.into_iter().next();
        let count = scalar(COUNT)? as i32;
        (count > 0).then(|| Self {
            count,
            map: text(FAILED[0]).unwrap_or_default(),
            spot: text(FAILED[1]).unwrap_or_default(),
            child: scalar(CHILD).is_some_and(|b| b != 0),
        })
    }

    /// `MAP/SPOT`, or a stand-in when the change that named it was missed.
    pub fn stuck(&self) -> String {
        match self.map.is_empty() {
            true => "an arrival the app didn't see".into(),
            false => format!("{}/{}", self.map, self.spot),
        }
    }

    pub fn age(&self) -> &'static str {
        match self.child {
            true => "child",
            false => "adult",
        }
    }

    /// The exit in the seed that leads to the stuck arrival, by name: the
    /// shuffled door whose target it is, else the vanilla exit itself.
    /// `None` when no exit leads there (a dev teleport).
    pub fn exit(&self, romfs: &Romfs, doors: &[Door]) -> Result<Option<String>> {
        Ok(self.exit_in(&Table::read(romfs)?, doors))
    }

    fn exit_in(&self, table: &Table, doors: &[Door]) -> Option<String> {
        let era = if self.child { Era::Child } else { Era::Adult };
        let target = (table.exits().iter())
            .find(|e| e.map(era) == Some(&*self.map) && e.start() == self.spot)?;
        let door = doors.iter().find(|d| d.dungeon == target.id);
        Some(door.map_or_else(|| target.id.clone(), |d| d.name()))
    }

    /// The app log's line about it, for the seed `called`.
    pub fn line(&self, called: &str, exit: Option<&str>) -> String {
        let from = exit.map_or_else(String::new, |e| format!(" through {e}"));
        format!(
            "Black screen rescue in {called}: {} got stuck at {}{from}. \
             Report it from the save editor.",
            self.age(),
            self.stuck(),
        )
    }

    /// A new issue's title and body, for the seed `called` and its
    /// settings string `share`. The app adds its version.
    pub fn issue(&self, called: &str, share: &str, exit: Option<&str>) -> Issue {
        let title = format!("Black screen: {}", self.stuck());
        let body = [
            format!("Seed: {called}"),
            format!("Settings: {share}"),
            format!("Stuck at: {}", self.stuck()),
            format!("Age: {}", self.age()),
            format!("Exit taken: {}", exit.unwrap_or("none found")),
            format!("Rescues in this save: {}", self.count),
        ];
        Issue {
            title,
            body: body.join("\n"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "RescueIssue")]
pub struct Issue {
    pub title: String,
    pub body: String,
}

/// The record as the live game's changes leave it.
#[derive(Debug, Default)]
pub struct Follow {
    count: Option<i32>,
    record: Record,
}

impl Follow {
    /// Takes one change. True when it's a new rescue: the count went up.
    /// The stuck arrival changes in the same frame, but may arrive after.
    pub fn take(&mut self, c: &Change) -> bool {
        let r = &mut self.record;
        match c.hash {
            COUNT => {
                let Some(n) = c.value() else { return false };
                let was = self.count.replace(n);
                r.count = n;
                return was.is_none_or(|w| n > w) && n > 0;
            }
            CHILD => r.child = c.value() == Some(1),
            h if h == FAILED[0] => r.map = text(c),
            h if h == FAILED[1] => r.spot = text(c),
            _ => {}
        }
        false
    }

    pub fn record(&self) -> &Record {
        &self.record
    }
}

/// A string change's new text: `"old" -> "new"` gives `new`.
fn text(c: &Change) -> String {
    let new = c.change.rsplit_once(" -> ").map_or(&*c.change, |(_, n)| n);
    new.trim_matches('"').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(hash: u32, change: &str) -> Change {
        Change {
            hash,
            name: format!("#{hash:08x}"),
            label: None,
            kind: "Int".into(),
            change: change.into(),
        }
    }

    fn stuck() -> Record {
        Record {
            count: 1,
            map: "FakeCastle".into(),
            spot: "FakeEntrance".into(),
            child: true,
        }
    }

    #[test]
    fn a_rescue_is_new_once_its_count_goes_up_and_carries_the_spot_after_it() {
        let mut f = Follow::default();
        assert!(f.take(&change(COUNT, "0 -> 1")));
        assert!(!f.take(&change(CHILD, "false -> true")));
        assert!(!f.take(&change(FAILED[0], "\"\" -> \"FakeCastle\"")));
        assert!(!f.take(&change(FAILED[1], "\"\" -> \"FakeEntrance\"")));
        assert_eq!(f.record(), &stuck());
        assert!(!f.take(&change(COUNT, "1 -> 1")));
        assert!(f.take(&change(COUNT, "1 -> 2")));
        // A new file starts at 0: no rescue.
        assert!(!f.take(&change(COUNT, "2 -> 0")));
    }

    #[test]
    fn the_log_line_and_the_issue_name_the_seed_the_spot_and_the_exit() {
        let r = stuck();
        assert_eq!(
            r.line("#66 \"fake run\"", Some("Fake Village to Fake Castle")),
            "Black screen rescue in #66 \"fake run\": child got stuck at \
             FakeCastle/FakeEntrance through Fake Village to Fake Castle. \
             Report it from the save editor."
        );
        let issue = r.issue("#66", "FAKE-SHARE", None);
        assert_eq!(issue.title, "Black screen: FakeCastle/FakeEntrance");
        assert!(issue.body.contains("Settings: FAKE-SHARE\n"));
        assert!(issue.body.contains("Exit taken: none found\n"));
        assert!(issue.body.ends_with("Rescues in this save: 1"));
    }

    #[test]
    fn the_exit_is_the_one_whose_arrival_stuck_else_none() {
        use crate::known::{field, map};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let r = Record {
            map: map::KOKIRI_FOREST_CHILD.to_string(),
            spot: field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD.to_string(),
            ..stuck()
        };
        let exit = r.exit_in(&table, &[]).expect("an exit lands there");
        assert!(exit.contains(">kokiri-forest"), "{exit}");
        let door = Door {
            dungeon: exit.clone(),
            area: "Fake Village".into(),
            ..Door::default()
        };
        assert_ne!(r.exit_in(&table, &[door]), Some(exit));
        let nowhere = Record {
            spot: "FakeNowhere".into(),
            ..r
        };
        assert_eq!(nowhere.exit_in(&table, &[]), None);
    }

    #[test]
    fn a_missed_spot_reads_as_unseen() {
        let r = Record {
            count: 1,
            ..Record::default()
        };
        assert_eq!(r.stuck(), "an arrival the app didn't see");
    }
}
