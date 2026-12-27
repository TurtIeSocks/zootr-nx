//! A seed as a run plays it: its checks and doors, what logic makes of
//! them, and the times they ticked. A run playing keeps it current from the
//! game, and any other is read from its last save.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_game::gamedata::GameData;
use zootr_game::savefile::{self, Change};
use zootr_seed::generate::{Report, Spot};
use zootr_seed::map::pins;
use zootr_seed::standing::{CheckStatus, Details, Standing};
use zootr_seed::tracker::{self, DoorRow, Flag, Flips, Noted, Row, Tracker, stones};
use zootr_seed::unshuffled;

use crate::history::{Entry, History, Mark, now};
use crate::playthroughs::Tracked;

/// The game maps logic says Link can't get into with what he holds, for
/// the child, then the adult ([`Standing::unreached`]). None with no
/// logic.
pub type Unreached = [Vec<String>; 2];

/// A seed followed for one run or boot.
pub struct Tracking {
    /// The run's id, or a boot's ([`Tracked::run`]).
    pub run: String,
    /// The seed's History id.
    pub id: u32,
    /// The stamp of the save it was read from, for a run not playing.
    pub from: Option<u64>,
    pub tracker: Tracker,
    pub report: Report,
    /// The Skulltulas and heart pieces it leaves unshuffled, followed by a
    /// tracker of their own: none counts as the seed's.
    beside: Beside,
    /// Where each gossip stone stands, by name.
    pub stands: BTreeMap<String, String>,
    /// None when its logic couldn't be built: every check shows unknown.
    pub standing: Option<Standing>,
    /// The maps out of reach as [`Tracking::update`] last gave them.
    pub unreached: Unreached,
}

/// What a seed leaves [`unshuffled`], and which of it Link has.
struct Beside {
    spots: Vec<Spot>,
    tracker: Tracker,
}

/// What asking logic again changed.
pub struct Moved {
    /// Each check whose standing changed.
    pub statuses: Vec<(u64, CheckStatus)>,
    /// The maps out of reach now.
    pub unreached: Unreached,
}

impl Tracking {
    /// `tracked`'s seed `id`, read from its last save (its stamp `from`),
    /// first finding places for a seed saved before they were kept, which
    /// loads `history` again. `told` gives its tracker what no save holds.
    pub fn new(
        romfs: &Romfs,
        gd: &GameData,
        history: &mut History,
        tracked: &Tracked,
        id: u32,
        from: Option<u64>,
        told: impl FnOnce(&mut Tracker),
    ) -> Result<Self> {
        let mut report = history.report(id)?;
        let unplaced = report.spots.iter().all(|s| s.place.is_empty());
        if unplaced || report.spots.iter().any(|s| s.kind.is_none()) {
            History::edit(|h| h.place(id, romfs))?;
            *history = History::load()?;
            report = history.report(id)?;
        }
        let mut tracker = (Tracker::new(gd, &report.spots)?)
            .with_doors(&report.entrances)
            .with_stones(&report.stones);
        let spots = unshuffled::spots(romfs, &report.spots)?;
        let mut beside = Beside {
            tracker: Tracker::new(gd, &spots)?,
            spots,
        };
        let save = tracked.last_save()?.map(|(_, save)| save);
        if let Some(save) = &save {
            tracker.load(tracker::in_save(save));
            beside.tracker.load(tracker::in_save(save));
        }
        told(&mut tracker);
        let entry = &*tracked.entry(history, id)?;
        let got = entry.marks.iter().filter(|(_, m)| **m == Mark::Got);
        tracker.hand(got.map(|(h, _)| *h), true);
        let stands = match report.stones.is_empty() {
            true => BTreeMap::new(),
            false => stones::stands(&pins::stones(romfs, &HashMap::new())?, &report.spots),
        };
        let mut made = Self {
            run: tracked.run.clone(),
            id,
            from,
            tracker,
            report,
            beside,
            stands,
            standing: None,
            unreached: Unreached::default(),
        };
        let built = made.logic(entry, romfs, gd);
        made.stand(built, |h| {
            save.as_ref().and_then(|save| savefile::in_save(save)(h))
        });
        made.update();
        Ok(made)
    }

    /// Its doors as `entry`'s player knows them now.
    pub fn doors(&self, entry: &Entry) -> Vec<DoorRow> {
        self.tracker.door_rows(&entry.noted(), &self.report)
    }

    /// Its logic for the doors as the player knows them now.
    fn logic(&self, entry: &Entry, romfs: &Romfs, gd: &GameData) -> Result<Standing> {
        let doors = self.doors(entry);
        let known: Vec<(&str, &str)> = (doors.iter())
            .filter_map(|d| Some((d.id.as_str(), d.known()?)))
            .collect();
        Standing::known(
            romfs,
            entry.brief.seed,
            &entry.settings,
            &entry.extras,
            &known,
            &self.report.spawns,
            &self.report.spots,
            gd,
        )
    }

    /// Takes the logic `built`, reading what Link holds from `value`.
    fn stand(&mut self, built: Result<Standing>, value: impl Fn(u32) -> Option<u32>) {
        self.standing = match built {
            Ok(mut s) => {
                s.beside(&self.beside.spots);
                s.load(value);
                Some(s)
            }
            Err(e) => {
                log::warn!("No logic for seed {}: {e:#}", self.id);
                None
            }
        };
    }

    /// Builds its logic again from `game`, the game's files and GameData,
    /// keeping what Link holds.
    pub fn restand(&mut self, entry: &Entry, game: Result<(Romfs, impl AsRef<GameData>)>) {
        let old = self.standing.take();
        let built = game.and_then(|(romfs, gd)| self.logic(entry, &romfs, gd.as_ref()));
        self.stand(built, |h| old.as_ref()?.value(h));
    }

    /// Asks logic again: what changed, if anything did.
    pub fn update(&mut self) -> Option<Moved> {
        let s = self.standing.as_mut()?;
        let beside = self.beside.tracker.checked();
        let checked = self.tracker.checked() | beside;
        let statuses = s.update(&self.report.start.items, &self.report.spots, &checked);
        let unreached = s.unreached();
        if statuses.is_empty() && unreached == self.unreached {
            return None;
        }
        self.unreached = unreached.clone();
        Some(Moved {
            statuses,
            unreached,
        })
    }

    /// Its checks' rows, what's noted in `entry` on them, with `label`
    /// giving each flag's label.
    pub fn rows(&self, entry: &Entry, label: impl Fn(u32) -> Option<String>) -> Vec<Row> {
        self.rows_of(&self.tracker, &self.report.spots, &entry.noted(), label)
    }

    /// The rows of what it leaves unshuffled.
    pub fn unshuffled(&self) -> Vec<Row> {
        let Beside { spots, tracker } = &self.beside;
        let mut rows = self.rows_of(tracker, spots, &Noted::NONE, |_| None);
        for row in &mut rows {
            row.unshuffled = true;
        }
        rows
    }

    fn rows_of(
        &self,
        tracker: &Tracker,
        spots: &[Spot],
        noted: &Noted,
        label: impl Fn(u32) -> Option<String>,
    ) -> Vec<Row> {
        tracker.rows(noted, spots, self.standing.as_ref(), label)
    }

    /// Takes one change the watcher saw into what it leaves unshuffled:
    /// what Link took there, or no longer has.
    pub fn change_unshuffled(&mut self, change: &Change) -> Flips {
        self.beside.tracker.change(change)
    }

    /// [`Tracker::attach`] for what it leaves unshuffled.
    pub fn attach_unshuffled(&mut self, set: impl Fn(Flag) -> bool, in_play: bool) -> Flips {
        self.beside.tracker.attach(set, in_play)
    }

    /// What check `hash` lacks.
    pub fn details(&self, hash: u64) -> Details {
        (self.standing.as_ref())
            .map(|s| s.details(hash))
            .unwrap_or_default()
    }

    /// Whether gossip stone `name` says where a way leads.
    pub fn tells_a_way(&self, name: &str) -> bool {
        (self.report.stones.iter()).any(|s| s.name == name && s.way.is_some())
    }

    /// Keeps when `flips` checked its spots, now, when `live`, and forgets
    /// the times of those it unchecked. The time, when it kept any.
    pub fn tick(&self, flips: &Flips, live: bool) -> Option<u32> {
        if flips.checked.is_empty() && flips.unchecked.is_empty() {
            return None;
        }
        let at = now();
        if let Err(e) = History::edit(|h| tick(h, self.id, flips, live, at)) {
            log::warn!("No tick times for seed {}: {e:#}", self.id);
            return None;
        }
        (live && !flips.checked.is_empty()).then_some(at)
    }
}

/// Stamps the spots `flips` checked `at` in seed `id`'s ticks, when `live`,
/// and forgets those it unchecked. A check an attach found was done while
/// nothing watched, so it has no time to give.
fn tick(h: &mut History, id: u32, flips: &Flips, live: bool, at: u32) -> Result<()> {
    let checked = if live { &flips.checked[..] } else { &[] };
    h.tick(id, checked, &flips.unchecked, at)
}

#[cfg(test)]
mod tests {
    use zootr_ids::settings::Settings;
    use zootr_seed::generate::Extras;

    use super::*;
    use crate::history::Label;

    /// A history holding seed 1, which has no spots.
    fn history() -> History {
        let report = serde_json::json!({
            "seed": "1",
            "spots": [],
            "defaults": [],
            "actors": 0,
            "files": 0,
        });
        let mut history = History::default();
        let report = serde_json::from_value(report).unwrap();
        history.add(Settings::new(), Extras::default(), Label::default(), report);
        history
    }

    #[test]
    fn an_attach_stamps_no_ticks_and_a_live_flip_does() {
        let mut history = history();
        let flips = Flips {
            checked: vec![1, 2],
            ..Default::default()
        };
        tick(&mut history, 1, &flips, false, 100).unwrap();
        assert!(history.get(1).unwrap().ticks.is_empty());
        tick(&mut history, 1, &flips, true, 200).unwrap();
        assert_eq!(
            history.get(1).unwrap().ticks,
            BTreeMap::from([(1, 200), (2, 200)])
        );
        // Either way, an unchecked spot forgets its time.
        let flips = Flips {
            unchecked: vec![1],
            ..Default::default()
        };
        tick(&mut history, 1, &flips, false, 300).unwrap();
        assert_eq!(history.get(1).unwrap().ticks, BTreeMap::from([(2, 200)]));
    }
}
