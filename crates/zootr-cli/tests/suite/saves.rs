//! Random sequences of what a player and the app do with runs on two swap
//! targets (launch, play, delete a slot, quit with or without the app,
//! reroll, delete, move to the other target, the app's start), checked
//! after every step against a model of each run's newest save: no save is
//! ever lost or shown for the wrong run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use zootr_services::config::{Config, Target};
use zootr_services::history::History;
use zootr_services::playthroughs::{Edit, Kind, Runs};

/// The targets, each with a folder of its own.
const TARGETS: [&str; 2] = ["FakeTarget", "FakeTwin"];

/// The text of the slot in save folder `at`, none for no slot.
fn read(at: &Path) -> Option<String> {
    std::fs::read_to_string(at.join("slot_00/progress.sav")).ok()
}

/// A small seeded generator (xorshift), so a failing sequence replays.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// The world: the runs, and what each run's newest save holds (its slot's
/// text, none for no slot), which the code must keep.
struct World {
    config: Config,
    runs: Runs,
    history: History,
    newest: BTreeMap<String, Option<String>>,
    /// The run playing, and the target it plays on.
    playing: Option<(String, usize)>,
    /// What happened, to print when a check fails.
    log: Vec<String>,
    made: u64,
}

impl World {
    fn new(dir: &Path) -> Self {
        let targets = TARGETS.map(|name| {
            let folder = dir.join(name);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("option.sav"), "options").unwrap();
            Target {
                name: name.into(),
                app: "/a.app".into(),
                mod_dir: format!("/mods/{name}").into(),
                save_dir: Some(folder),
                ..Default::default()
            }
        });
        World {
            config: Config {
                targets: targets.to_vec(),
                ..Default::default()
            },
            runs: Runs::empty(&dir.join("playthroughs")),
            history: History::load_from(dir.join("history")).unwrap(),
            newest: BTreeMap::new(),
            playing: None,
            log: vec![],
            made: 0,
        }
    }

    fn folder(&self, at: usize) -> PathBuf {
        self.config.targets[at].save_dir.clone().unwrap()
    }

    fn on(&self, id: &str) -> usize {
        let name = &self.runs.get(id).unwrap().target;
        TARGETS.iter().position(|t| t == name).unwrap()
    }

    /// Whether `target`'s game runs.
    fn running(&self) -> impl Fn(&Target) -> bool + use<> {
        let at = self.playing.as_ref().map(|(_, at)| TARGETS[*at]);
        move |t: &Target| Some(t.name.as_str()) == at
    }

    /// A run, by its place among them: an ID is random, so one picked by
    /// its ID's place wouldn't be the same when a sequence replays.
    fn pick(&self, dice: &mut Dice) -> Option<String> {
        let mut rows = self.runs.rows(&self.history);
        (!rows.is_empty()).then(|| rows.swap_remove(dice.roll(rows.len())).run.id)
    }

    /// One step, chosen by `dice`.
    fn step(&mut self, dice: &mut Dice) {
        self.made += 1;
        let n = self.made;
        match (dice.roll(10), self.playing.clone()) {
            (0, _) if self.newest.len() < 4 => {
                let on = TARGETS[dice.roll(2)];
                let id = (self.runs.create(&self.config, on, "", "", Kind::Standard))
                    .unwrap()
                    .id
                    .clone();
                self.log.push(format!("create {id} on {on}"));
                self.newest.insert(id, None);
            }
            (1, None) => {
                let Some(id) = self.pick(dice) else { return };
                let at = self.on(&id);
                self.log.push(format!("launch {id} on {}", TARGETS[at]));
                let lent = self
                    .runs
                    .lend(&self.config, &self.history, &id, self.running());
                lent.unwrap();
                self.runs.launched(&id).unwrap();
                self.playing = Some((id.clone(), at));
                assert_eq!(
                    read(&self.folder(at)),
                    self.newest[&id],
                    "{id}'s game opened another save"
                );
            }
            (2 | 3, Some((id, at))) => {
                let text = format!("{id} save {n}");
                self.log.push(format!("play {id}: {text}"));
                let slot = self.folder(at).join("slot_00");
                std::fs::create_dir_all(&slot).unwrap();
                std::fs::write(slot.join("progress.sav"), &text).unwrap();
                self.newest.insert(id, Some(text));
            }
            (4, Some((id, at))) => {
                self.log.push(format!("delete {id}'s slot in game"));
                let _ = std::fs::remove_dir_all(self.folder(at).join("slot_00"));
                self.newest.insert(id, None);
            }
            (5, Some((id, _))) => {
                self.log.push(format!("quit {id}"));
                self.playing = None;
                self.runs
                    .returned(&self.config, &id, self.running())
                    .unwrap();
            }
            (6, Some((id, _))) => {
                self.log
                    .push(format!("quit {id} with the app closed, then start it"));
                self.playing = None;
                self.start();
            }
            (7, None) => {
                let Some(id) = self.pick(dice) else { return };
                self.log.push(format!("reroll {id}"));
                let report = zootr_seed::generate::fixture::report(n);
                let seed = (self.history.add(
                    Default::default(),
                    Default::default(),
                    Default::default(),
                    report,
                ))
                .id;
                (self
                    .runs
                    .rerolled(&self.config, &id, seed, &mut self.history, |_| false))
                .unwrap();
                if let Some(newest) = &self.newest[&id] {
                    let snapshot = &self.runs.snapshots(&id).unwrap()[0];
                    let wiped = self.runs.snapshot_dir(&id, &snapshot.name).unwrap();
                    assert_eq!(read(&wiped).as_ref(), Some(newest), "{id}'s wiped save");
                }
                self.newest.insert(id, None);
            }
            (8, _) => {
                let Some(id) = self.pick(dice) else { return };
                let running = self.running();
                let deleted = (self.runs).delete(&self.config, &id, &mut self.history, running);
                if self.playing.as_ref().is_some_and(|(p, _)| *p == id) {
                    assert!(deleted.is_err(), "{id} deleted while it plays");
                    return;
                }
                self.log.push(format!("delete {id}"));
                deleted.unwrap();
                self.newest.remove(&id);
            }
            (9, _) => {
                let Some(id) = self.pick(dice) else { return };
                let to = TARGETS[1 - self.on(&id)];
                self.log.push(format!("move {id} to {to}"));
                let run = self.runs.get(&id).unwrap().clone();
                let running = self.running();
                let edit = Edit {
                    name: &run.name,
                    target: to,
                    ..Default::default()
                };
                let moved = (self.runs).update(&self.config, &id, edit, running);
                if self.playing.as_ref().is_some_and(|(p, _)| *p == id) {
                    assert!(moved.is_err(), "{id} moved while it plays");
                    return;
                }
                moved.unwrap();
            }
            (_, None) => {
                self.log.push("start the app".into());
                self.start();
            }
            _ => {}
        }
    }

    fn start(&mut self) {
        let running = self.running();
        (self.runs)
            .reconcile(&self.config, &self.history, running)
            .unwrap();
    }

    /// Every run's save, where the app says it is now, is its newest.
    fn check(&self) {
        for (id, newest) in &self.newest {
            let at = self.runs.save_now(&self.config, id).unwrap();
            assert_eq!(&read(&at), newest, "{id}'s save at {}", at.display());
        }
    }
}

#[test]
fn no_sequence_of_plays_swaps_and_rerolls_loses_a_save() {
    for seed in 1..=100u64 {
        let dir = scratch::dir(&format!("suite-saves-{seed}"));
        let mut world = World::new(&dir);
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..60 {
            let stepped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                world.step(&mut dice);
                if world.playing.is_none() {
                    world.check();
                }
            }));
            if let Err(e) = stepped {
                eprintln!("sequence {seed}:\n  {}", world.log.join("\n  "));
                std::panic::resume_unwind(e);
            }
        }
    }
}
