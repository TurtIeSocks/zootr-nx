//! What the player keeps on a seed's checks: marks, door guesses, when
//! each check ticked, the maps Link arrived in, and the hints read.

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Entry, History};
use zootr_edits::rescue::record::Rescue;
use zootr_seed::tracker::hints::{self, HintRead};
use zootr_seed::tracker::{Mark, Noted};

/// A map Link arrived in, and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    /// Unix seconds.
    pub time: u32,
    /// The map Link arrived in.
    pub map: String,
}

impl Entry {
    /// What the tracker's rows show of it.
    pub fn noted(&self) -> Noted<'_> {
        Noted {
            marks: &self.marks,
            picks: &self.picks,
            ticks: &self.ticks,
            read: &self.read,
        }
    }
}

impl History {
    /// Mark a spot, or clear its mark with `None`.
    pub fn mark(&mut self, id: u32, spot: u64, mark: Option<Mark>) -> Result<()> {
        let entry = self.get_mut(id)?;
        match mark {
            Some(m) => entry.marks.insert(spot, m),
            None => entry.marks.remove(&spot),
        };
        Ok(())
    }

    /// Guess the dungeon behind a seed's shuffled door, or clear the guess
    /// with `None`. Both are ids from the seed's entrances.
    pub fn pick(&mut self, id: u32, door: &str, dungeon: Option<&str>) -> Result<()> {
        let entrances = self.report(id)?.entrances;
        let known = |i: &str| entrances.iter().any(|d| d.id == i);
        ensure!(known(door), "{door} isn't a shuffled door of seed {id}");
        if let Some(d) = dungeon {
            ensure!(known(d), "{d} isn't a target of seed {id}");
        }
        let entry = self.get_mut(id)?;
        match dungeon {
            Some(d) => entry.picks.insert(door.into(), d.into()),
            None => entry.picks.remove(door),
        };
        Ok(())
    }

    /// Mark a seed's hint read, or unread, by its stone's or teller's name.
    /// What it says.
    pub fn read_hint(&mut self, id: u32, name: &str, read: bool) -> Result<Vec<HintRead>> {
        let says = hints::says(&self.report(id)?, name);
        let says = says.with_context(|| format!("{name} tells no hint of seed {id}"))?;
        let entry = self.get_mut(id)?;
        match read {
            true => entry.read.insert(name.into()),
            false => entry.read.remove(name),
        };
        Ok(says)
    }

    /// Times the spots `checked` ticked `at`, in Unix seconds, and drops
    /// the times of those `unchecked`.
    pub fn tick(&mut self, id: u32, checked: &[u64], unchecked: &[u64], at: u32) -> Result<()> {
        let ticks = &mut self.get_mut(id)?.ticks;
        ticks.extend(checked.iter().map(|&s| (s, at)));
        for s in unchecked {
            ticks.remove(s);
        }
        Ok(())
    }

    /// Keeps that Link arrived in `map` at `at`, in Unix seconds. The map
    /// name empties during a load and comes back, so no map, or the one
    /// last kept again, is no visit. Whether it kept one.
    pub fn visit(&mut self, id: u32, map: &str, at: u32) -> Result<bool> {
        let visits = &mut self.get_mut(id)?.visits;
        if map.is_empty() || visits.last().is_some_and(|v| v.map == map) {
            return Ok(false);
        }
        visits.push(Visit {
            time: at,
            map: map.into(),
        });
        Ok(true)
    }

    /// Keeps a black screen rescue on seed `id`. One where the last one
    /// was adds nothing to its report (the app seeing the same rescue
    /// again as it reconnects, or the same exit taken after the restart).
    /// Whether it kept it.
    pub fn rescued(&mut self, id: u32, rescue: Rescue) -> Result<bool> {
        let rescues = &mut self.get_mut(id)?.rescues;
        if rescues.last().is_some_and(|r| r.at == rescue.at) {
            return Ok(false);
        }
        rescues.push(rescue);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::history::Label;
    use zootr_ids::settings::Settings;
    use zootr_seed::generate::fixture::report;
    use zootr_seed::generate::{Extras, Report};

    #[test]
    fn marks_are_kept_per_spot_and_cleared() {
        let mut history = History::default();
        history.add(
            Settings::new(),
            Extras::default(),
            Label::default(),
            report(7),
        );
        let json = serde_json::to_value(&history).unwrap();
        assert!(json["entries"][0].get("marks").is_none());
        let note = Mark::Note {
            text: "later".into(),
        };
        history.mark(1, 1, Some(note.clone())).unwrap();
        history.mark(1, 2, Some(Mark::Skipped)).unwrap();
        history.mark(1, 2, None).unwrap();
        assert!(history.mark(2, 1, None).is_err());
        let back = History::parse(&serde_json::to_vec(&history).unwrap()).unwrap();
        assert_eq!(back.entries[0].marks, BTreeMap::from([(1, note)]));
    }

    #[test]
    fn got_round_trips_and_replaces_a_note() {
        let mut history = History::default();
        let none = (Settings::new(), Extras::default(), Label::default());
        history.add(none.0, none.1, none.2, report(7));
        let note = Mark::Note {
            text: "later".into(),
        };
        history.mark(1, 1, Some(note)).unwrap();
        history.mark(1, 1, Some(Mark::Got)).unwrap();
        let json = serde_json::to_value(&history).unwrap();
        assert_eq!(json["entries"][0]["marks"]["1"]["kind"], "Got");
        let back = History::parse(&serde_json::to_vec(&history).unwrap()).unwrap();
        assert_eq!(back.entries[0].marks, BTreeMap::from([(1, Mark::Got)]));
    }

    #[test]
    fn ticks_are_kept_per_spot_and_dropped_on_uncheck() {
        let mut history = History::default();
        let none = (Settings::new(), Extras::default(), Label::default());
        history.add(none.0, none.1, none.2, report(7));
        let json = serde_json::to_value(&history).unwrap();
        assert!(json["entries"][0].get("ticks").is_none());
        history.tick(1, &[1, 2], &[], 100).unwrap();
        history.tick(1, &[3], &[2], 200).unwrap();
        assert!(history.tick(2, &[1], &[], 1).is_err());
        let back = History::parse(&serde_json::to_vec(&history).unwrap()).unwrap();
        assert_eq!(back.entries[0].ticks, BTreeMap::from([(1, 100), (3, 200)]));
    }

    #[test]
    fn a_visit_is_kept_for_a_new_map_only() {
        let mut history = History::default();
        let none = (Settings::new(), Extras::default(), Label::default());
        history.add(none.0, none.1, none.2, report(7));
        let json = serde_json::to_value(&history).unwrap();
        assert!(json["entries"][0].get("visits").is_none());
        assert!(history.visit(1, "FakeHill_Child", 100).unwrap());
        // The name empties during a load, and a load can return where it was.
        assert!(!history.visit(1, "", 110).unwrap());
        assert!(!history.visit(1, "FakeHill_Child", 120).unwrap());
        assert!(history.visit(1, "FakeDale_Child", 130).unwrap());
        assert!(history.visit(1, "FakeHill_Child", 140).unwrap());
        assert!(history.visit(2, "FakeHill_Child", 1).is_err());
        let back = History::parse(&serde_json::to_vec(&history).unwrap()).unwrap();
        let at = |time, map: &str| Visit {
            time,
            map: map.into(),
        };
        assert_eq!(
            back.entries[0].visits,
            [
                at(100, "FakeHill_Child"),
                at(130, "FakeDale_Child"),
                at(140, "FakeHill_Child")
            ]
        );
    }

    #[test]
    fn a_read_stone_round_trips_and_clears() {
        let mut history = History::default();
        let stone = |name: &str| zootr_seed::generate::StoneHint {
            kind: zootr_seed::hints::Kind::Item,
            name: name.into(),
            area: "FakeField".into(),
            area_name: "Fake Field".into(),
            place: String::new(),
            item: "Item_FakeHook".into(),
            item_name: "Fake Hook".into(),
            hash: Some(1),
            way: None,
        };
        let report = Report {
            stones: vec![stone("FakeStone_01"), stone("FakeStone_02")],
            ..report(7)
        };
        history.add(Settings::new(), Extras::default(), Label::default(), report);
        let json = serde_json::to_value(&history).unwrap();
        assert!(json["entries"][0].get("read").is_none());
        assert!(history.read_hint(1, "FakeStone_09", true).is_err());
        history.read_hint(1, "FakeStone_01", true).unwrap();
        history.read_hint(1, "FakeStone_02", true).unwrap();
        history.read_hint(1, "FakeStone_02", false).unwrap();
        let back = History::parse(&serde_json::to_vec(&history).unwrap()).unwrap();
        let read = std::collections::BTreeSet::from(["FakeStone_01".to_string()]);
        assert_eq!(back.entries[0].read, read);
    }

    #[test]
    fn a_pick_names_a_shuffled_door_and_dungeon_and_clears() {
        let mut history = History::default();
        let door = zootr_seed::generate::Door {
            id: "deku-tree".into(),
            area: "FakeArea".into(),
            vanilla: "Deku Tree".into(),
            dungeon: "deku-tree".into(),
            dungeon_name: "Deku Tree".into(),
            ..Default::default()
        };
        let report = Report {
            entrances: vec![door],
            ..report(7)
        };
        history.add(Settings::new(), Extras::default(), Label::default(), report);
        let json = serde_json::to_value(&history).unwrap();
        assert!(json["entries"][0].get("picks").is_none());
        assert!(history.pick(1, "fire-temple", Some("deku-tree")).is_err());
        assert!(history.pick(1, "deku-tree", Some("fire-temple")).is_err());
        history.pick(1, "deku-tree", Some("deku-tree")).unwrap();
        let back = History::parse(&serde_json::to_vec(&history).unwrap()).unwrap();
        let picked = BTreeMap::from([("deku-tree".to_string(), "deku-tree".to_string())]);
        assert_eq!(back.entries[0].picks, picked);
        history.pick(1, "deku-tree", None).unwrap();
        assert!(history.get(1).unwrap().picks.is_empty());
    }

    #[test]
    fn a_rescue_is_kept_once_per_place_in_a_row() {
        use zootr_edits::rescue::record::Stuck;
        let mut history = History::default();
        let none = (Settings::new(), Extras::default(), Label::default());
        history.add(none.0, none.1, none.2, report(7));
        let at = |map: &str| Rescue {
            time: 100,
            at: Stuck {
                map: map.into(),
                spot: "FakeEntrance".into(),
                child: true,
            },
            exit: None,
        };
        assert!(history.rescued(1, at("FakeCastle")).unwrap());
        assert!(!history.rescued(1, at("FakeCastle")).unwrap());
        assert!(history.rescued(1, at("FakeHill")).unwrap());
        assert!(history.rescued(2, at("FakeCastle")).is_err());
        let back = History::parse(&serde_json::to_vec(&history).unwrap()).unwrap();
        assert_eq!(back.entries[0].rescues, [at("FakeCastle"), at("FakeHill")]);
        let note = &back.view().entries[0].rescues[1];
        assert_eq!(note.issue.title, "Black screen: FakeHill/FakeEntrance");
        assert!(note.issue.body.starts_with("Seed: #1\nSettings: "));
    }
}
