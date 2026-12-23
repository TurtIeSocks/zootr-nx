//! A rescue as the app reports it: followed through the live game's
//! changes, kept on its seed's History entry (the save never has it: the
//! frozen game can't autosave), with the exit that led to the stuck
//! arrival and the issue to file about it.

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use crate::entrances::Table;
use crate::saved::{FAILED_MAP, FAILED_SPOT, RESCUED_CHILD, RESCUES};
use crate::savefile::Change;
use crate::spots::Door;
use crate::world::Era;

/// Where Link got stuck: the arrival's map and point, and his age.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stuck {
    pub map: String,
    pub spot: String,
    pub child: bool,
}

impl Stuck {
    /// `MAP/SPOT`, or a stand-in when the change that named it was missed.
    pub fn place(&self) -> String {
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
}

/// A rescue the app saw, kept on its seed's History entry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rescue {
    /// Unix seconds.
    pub time: u32,
    #[serde(flatten)]
    pub at: Stuck,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<String>,
}

impl Rescue {
    /// The app log's line about it, for the seed `called`.
    pub fn line(&self, called: &str) -> String {
        format!(
            "Black screen rescue in {called}: {} got stuck at {}{}. \
             Report it from the installed seed on Play.",
            self.at.age(),
            self.at.place(),
            self.through(),
        )
    }

    /// What the installed seed shows, with the issue to file for the
    /// seed `called` and its settings string `share`.
    pub fn note(&self, called: &str, share: &str) -> Note {
        let place = self.at.place();
        let body = [
            format!("Seed: {called}"),
            format!("Settings: {share}"),
            format!("Stuck at: {place}"),
            format!("Age: {}", self.at.age()),
            format!(
                "Exit taken: {}",
                self.exit.as_deref().unwrap_or("none found")
            ),
        ];
        Note {
            time: self.time,
            says: format!(
                "Link got stuck at {place} as {}{}.",
                self.at.age(),
                self.through()
            ),
            issue: Issue {
                title: format!("Black screen: {place}"),
                body: body.join("\n"),
            },
        }
    }

    fn through(&self) -> String {
        (self.exit.as_ref()).map_or_else(String::new, |e| format!(", through {e}"))
    }
}

/// A kept rescue as the app shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "RescueNote")]
pub struct Note {
    pub time: u32,
    pub says: String,
    pub issue: Issue,
}

/// A new issue's title and body. The app adds its version.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "RescueIssue")]
pub struct Issue {
    pub title: String,
    pub body: String,
}

/// The rescue as the live game's changes leave it.
#[derive(Debug, Default)]
pub struct Follow {
    count: Option<i32>,
    at: Stuck,
}

impl Follow {
    /// Takes one change. True when it's a new rescue: the count went up.
    /// The last one's arrival is then forgotten. This one's changes in the
    /// same frame, but may arrive after.
    pub fn take(&mut self, c: &Change) -> bool {
        let at = &mut self.at;
        match c.hash {
            h if h == RESCUES.id() => {
                let Some(n) = c.value() else { return false };
                let was = self.count.replace(n);
                let new = was.is_none_or(|w| n > w) && n > 0;
                if new {
                    at.map.clear();
                    at.spot.clear();
                }
                return new;
            }
            h if h == RESCUED_CHILD.id() => at.child = c.value() == Some(1),
            h if h == FAILED_MAP.id() => at.map = text(c),
            h if h == FAILED_SPOT.id() => at.spot = text(c),
            _ => {}
        }
        false
    }

    pub fn at(&self) -> &Stuck {
        &self.at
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
    use crate::saved::Saved;

    fn change<K>(id: Saved<K>, change: &str) -> Change {
        Change {
            hash: id.id(),
            name: format!("{id:?}"),
            label: None,
            kind: "Int".into(),
            change: change.into(),
        }
    }

    fn stuck() -> Stuck {
        Stuck {
            map: "FakeCastle".into(),
            spot: "FakeEntrance".into(),
            child: true,
        }
    }

    #[test]
    fn a_rescue_is_new_once_its_count_goes_up_and_carries_the_spot_after_it() {
        let mut f = Follow::default();
        assert!(f.take(&change(RESCUES, "0 -> 1")));
        assert!(!f.take(&change(RESCUED_CHILD, "false -> true")));
        assert!(!f.take(&change(FAILED_MAP, "\"\" -> \"FakeCastle\"")));
        assert!(!f.take(&change(FAILED_SPOT, "\"\" -> \"FakeEntrance\"")));
        assert_eq!(f.at(), &stuck());
        assert!(!f.take(&change(RESCUES, "1 -> 1")));
        assert!(f.take(&change(RESCUES, "1 -> 2")));
        // A new file, or the restart back to the save, starts at 0.
        assert!(!f.take(&change(RESCUES, "2 -> 0")));
        assert!(f.take(&change(RESCUES, "0 -> 1")));
    }

    #[test]
    fn the_log_line_and_the_note_name_the_seed_the_spot_and_the_exit() {
        let r = Rescue {
            time: 100,
            at: stuck(),
            exit: Some("Fake Village to Fake Castle".into()),
        };
        assert_eq!(
            r.line("#66 \"fake run\""),
            "Black screen rescue in #66 \"fake run\": child got stuck at \
             FakeCastle/FakeEntrance, through Fake Village to Fake Castle. \
             Report it from the installed seed on Play."
        );
        let note = Rescue { exit: None, ..r }.note("#66", "FAKE-SHARE");
        assert_eq!(
            note.says,
            "Link got stuck at FakeCastle/FakeEntrance as child."
        );
        assert_eq!(note.issue.title, "Black screen: FakeCastle/FakeEntrance");
        assert!(note.issue.body.contains("Settings: FAKE-SHARE\n"));
        assert!(note.issue.body.ends_with("Exit taken: none found"));
    }

    #[test]
    fn a_kept_rescue_reads_back_as_it_was() {
        let r = Rescue {
            time: 100,
            at: stuck(),
            exit: None,
        };
        let json = serde_json::to_value(&r).unwrap();
        assert_eq!(json["map"], "FakeCastle");
        assert!(json.get("exit").is_none());
        assert_eq!(serde_json::from_value::<Rescue>(json).unwrap(), r);
    }

    #[test]
    fn the_exit_is_the_one_whose_arrival_stuck_else_none() {
        use crate::known::{field, map};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let r = Stuck {
            map: map::KOKIRI_FOREST_CHILD.to_string(),
            spot: field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD.to_string(),
            child: true,
        };
        let exit = r.exit_in(&table, &[]).expect("an exit lands there");
        assert!(exit.contains(">kokiri-forest"), "{exit}");
        let door = Door {
            dungeon: exit.clone(),
            area: "Fake Village".into(),
            ..Door::default()
        };
        assert_ne!(r.exit_in(&table, &[door]), Some(exit));
        let nowhere = Stuck {
            spot: "FakeNowhere".into(),
            ..r
        };
        assert_eq!(nowhere.exit_in(&table, &[]), None);
    }

    #[test]
    fn a_missed_spot_reads_as_unseen() {
        assert_eq!(Stuck::default().place(), "an arrival the app didn't see");
    }

    #[test]
    fn a_second_rescue_forgets_where_the_first_stuck() {
        let mut f = Follow::default();
        f.take(&change(RESCUES, "0 -> 1"));
        f.take(&change(RESCUED_CHILD, "false -> true"));
        f.take(&change(FAILED_MAP, "\"\" -> \"FakeCastle\""));
        f.take(&change(FAILED_SPOT, "\"\" -> \"FakeEntrance\""));
        assert!(f.take(&change(RESCUES, "1 -> 2")));
        // His age is as it was: no row says it again.
        let unseen = Stuck {
            child: true,
            ..Stuck::default()
        };
        assert_eq!(f.at(), &unseen);
    }
}
