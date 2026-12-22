//! The bench seed: one shuffled in memory with the draft settings and
//! never installed, for the dev map. One is held at a time, its version
//! bumped on each shuffle.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use anyhow::{Context, anyhow};
use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::generate::{self, Bench};
use zootr::history::Summary;
use zootr::logic::opened::{Need, Opened, Opener};
use zootr::progress;
use zootr::settings::Settings;
use zootr::standing::{CheckStatus, Details, Standing};
use zootr::tracker::{Got, Row};

use crate::live_tab::Live;
use crate::map_dev::DevLogics;
use crate::{Res, blocking, romfs};

/// A bench seed and what it was shuffled with.
pub(crate) struct Benched {
    pub(crate) version: u32,
    pub(crate) bench: Bench,
    settings: Settings,
    extras: generate::Extras,
    millis: u32,
    /// Its logic standing, built for the first card that asks: each card's
    /// way in, as a playthrough's card reads it.
    standing: OnceLock<Result<Standing, String>>,
}

impl Benched {
    /// What check `hash` takes: the way into its area, the steps inside
    /// it, then its own rule, Link holding nothing.
    fn details(&self, app: &AppHandle, hash: u64) -> anyhow::Result<Details> {
        let standing = self.standing.get_or_init(|| {
            (|| {
                let config = Config::load()?;
                let romfs = romfs(&config)?;
                let gd = app.state::<Live>().gamedata(&config)?;
                let logic = app.state::<DevLogics>().book()?;
                let (bench, book) = (&self.bench, logic.book());
                Standing::dealt(&romfs, book, &bench.new_game, &bench.spots, &gd)
            })()
            .map_err(|e: anyhow::Error| format!("{e:#}"))
        });
        match standing {
            Ok(s) => Ok(s.details(hash)),
            Err(e) => Err(anyhow!("{e}")),
        }
    }

    fn info(&self) -> BenchInfo {
        BenchInfo {
            version: self.version,
            seed: self.bench.seed.to_string(),
            rounds: self.bench.rounds,
            millis: self.millis,
        }
    }

    /// Its checks as the Checks tab's rows, none checked: in logic where
    /// the playthrough reaches them. A check generation left impossible is
    /// no row.
    pub(crate) fn rows(&self) -> Vec<Row> {
        let row = |spot: &generate::Spot| Row {
            spot: spot.clone(),
            checked: false,
            known: false,
            tracked: false,
            flag: None,
            label: None,
            mark: None,
            status: match self.bench.reached.contains(&spot.hash) {
                true => CheckStatus::InLogic,
                false => CheckStatus::Unknown,
            },
            age: None,
            first: None,
            by: None,
            ticked: None,
            hint: None,
            got: Got::of(&spot.item),
        };
        let shown = self.bench.spots.iter().filter(|s| !s.impossible);
        shown.map(row).collect()
    }
}

/// The bench seed held, if one was shuffled, and whether it's held still.
#[derive(Default)]
pub(crate) struct Benches(Mutex<Kept>);

#[derive(Default)]
struct Kept {
    version: u32,
    hold: bool,
    held: Option<Arc<Benched>>,
}

impl Benches {
    /// The bench seed, once one was shuffled.
    pub(crate) fn held(&self) -> Option<Arc<Benched>> {
        self.0.lock().unwrap().held.clone()
    }

    /// Shuffle seed `seed`, or a new one, with the draft settings and the
    /// logic on disk ([`DevLogics`]). While held, the seed held stays.
    fn shuffle(&self, app: &AppHandle, seed: Option<u64>) -> anyhow::Result<Arc<Benched>> {
        {
            let kept = self.0.lock().unwrap();
            if kept.hold
                && let Some(held) = &kept.held
            {
                return Ok(held.clone());
            }
        }
        let config = Config::load()?;
        let romfs = romfs(&config)?;
        let (settings, extras) = (config.draft.settings.clone(), config.extras());
        let seed = seed.unwrap_or_else(zootr::rng::time_seed);
        let logic = app.state::<DevLogics>().book()?;
        let began = Instant::now();
        let bench = generate::bench(&romfs, seed, &settings, &extras, logic.book())?;
        let millis = u32::try_from(began.elapsed().as_millis()).unwrap_or(u32::MAX);
        let mut kept = self.0.lock().unwrap();
        kept.version += 1;
        let benched = Arc::new(Benched {
            version: kept.version,
            bench,
            settings,
            extras,
            millis,
            standing: OnceLock::new(),
        });
        kept.held = Some(benched.clone());
        Ok(benched)
    }
}

/// A bench seed, as the dev map keys on it.
#[derive(Serialize, Type)]
pub(crate) struct BenchInfo {
    /// Bumped on each shuffle.
    version: u32,
    seed: String,
    /// How many rounds its playthrough numbers.
    rounds: u16,
    /// How long the shuffle took.
    millis: u32,
}

/// Shuffles a bench seed with the draft settings: seed `seed`, or a new
/// one with none. While held, gives the seed held.
#[tauri::command]
#[specta::specta]
pub(crate) async fn bench_shuffle(app: AppHandle, seed: Option<String>) -> Res<BenchInfo> {
    blocking(move || {
        let seed = (seed.as_deref().map(str::trim))
            .map(|s| s.parse().map_err(|_| anyhow!("A seed is a whole number")))
            .transpose()?;
        Ok(app.state::<Benches>().shuffle(&app, seed)?.info())
    })
    .await
}

/// What a check of the bench seed takes, its way in and its own rule.
#[tauri::command]
#[specta::specta]
pub(crate) async fn bench_details(app: AppHandle, hash: String) -> Res<Details> {
    blocking(move || {
        let hash: u64 = hash.parse().map_err(|_| anyhow!("{hash} isn't a check"))?;
        let held = app.state::<Benches>().held();
        let held = held.ok_or_else(|| anyhow!("Shuffle a bench seed first"))?;
        held.details(&app, hash)
    })
    .await
}

/// Holds the bench seed, so a shuffle keeps it, or lets it go.
#[tauri::command]
#[specta::specta]
pub(crate) fn bench_hold(app: AppHandle, on: bool) {
    app.state::<Benches>().0.lock().unwrap().hold = on;
}

/// Generates and installs the bench seed, its seed and settings, as
/// Generate does: the same placements.
#[tauri::command]
#[specta::specta]
pub(crate) async fn bench_install(
    app: AppHandle,
    steps: Channel<progress::StepEvent>,
) -> Res<Summary> {
    blocking(move || {
        let held = app.state::<Benches>().held();
        let held = held.context("Shuffle a bench seed first")?;
        let seed = held.bench.seed;
        let extras = held.extras.clone().styled(Config::load()?.drafts(), seed)?;
        crate::seeds::record(&app, steps, seed, held.settings.clone(), extras, true)
    })
    .await
}

/// What opened a check on the bench seed.
#[derive(Clone, Serialize, Type)]
pub(crate) enum BenchOpener {
    /// The check whose item did, by hash.
    Check(String),
    /// An item or flag Link gets outside the shuffle.
    Event(String),
    Start,
}

/// How a check needs what opened it: `All` where it can't do without it,
/// `Any` for one of several alternatives.
#[derive(Clone, Copy, Serialize, Type)]
pub(crate) enum BenchNeed {
    All,
    Any,
}

/// One check of a chain and what opened it.
#[derive(Serialize, Type)]
pub(crate) struct OpenedBy {
    check: String,
    by: Vec<(BenchOpener, BenchNeed)>,
}

/// The chain back to the start from check `hash` on the bench seed: the
/// check, then each check that opened one before it, each once.
#[tauri::command]
#[specta::specta]
pub(crate) fn bench_opened(app: AppHandle, hash: String) -> Res<Vec<OpenedBy>> {
    let hash: u64 = hash.parse().map_err(|_| format!("{hash} isn't a check"))?;
    let held = app.state::<Benches>().held();
    let held = held.ok_or("Shuffle a bench seed first")?;
    Ok(chain(&held.bench.opened, hash))
}

/// `o` as the dev map reads it.
fn opened_by(o: &Opened) -> OpenedBy {
    let arrow = |(opener, need): &(Opener, Need)| {
        let from = match opener {
            Opener::Check(h) => BenchOpener::Check(h.to_string()),
            Opener::Event(name) => BenchOpener::Event(name.clone()),
            Opener::Start => BenchOpener::Start,
        };
        let need = match need {
            Need::All => BenchNeed::All,
            Need::Any => BenchNeed::Any,
        };
        (from, need)
    };
    OpenedBy {
        check: o.check.to_string(),
        by: o.by.iter().map(arrow).collect(),
    }
}

/// `hash` and every check that opened it, back to the start, by `opened`.
fn chain(opened: &[Opened], hash: u64) -> Vec<OpenedBy> {
    let by: HashMap<u64, &Opened> = opened.iter().map(|o| (o.check, o)).collect();
    let (mut todo, mut seen) = (VecDeque::from([hash]), HashSet::from([hash]));
    let mut out = Vec::new();
    while let Some(check) = todo.pop_front() {
        let Some(o) = by.get(&check) else { continue };
        for (opener, _) in &o.by {
            if let Opener::Check(h) = opener
                && seen.insert(*h)
            {
                todo.push_back(*h);
            }
        }
        out.push(opened_by(o));
    }
    out
}

/// What opened each check `spots` has in `round`, and no check before it.
fn of_round(spots: &[generate::Spot], opened: &[Opened], round: u16) -> Vec<OpenedBy> {
    let hashes: HashSet<u64> = (spots.iter())
        .filter(|s| s.round == Some(round))
        .map(|s| s.hash)
        .collect();
    let in_round = opened.iter().filter(|o| hashes.contains(&o.check));
    in_round.map(opened_by).collect()
}

/// What opened each check the playthrough collects in round `round`: one
/// step of the slider, and no chain back to the start.
#[tauri::command]
#[specta::specta]
pub(crate) fn bench_opened_round(app: AppHandle, round: u16) -> Res<Vec<OpenedBy>> {
    let held = app.state::<Benches>().held();
    let held = held.ok_or("Shuffle a bench seed first")?;
    Ok(of_round(&held.bench.spots, &held.bench.opened, round))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(check: u64, by: &[(Opener, Need)]) -> Opened {
        Opened {
            check,
            by: by.to_vec(),
        }
    }

    #[test]
    fn a_bench_row_is_in_logic_where_the_playthrough_reaches_it() {
        let spot = |hash, impossible| generate::Spot {
            hash,
            item: "FakeItem".into(),
            impossible,
            ..Default::default()
        };
        let benched = Benched {
            version: 1,
            bench: Bench {
                seed: 7,
                spots: vec![spot(1, false), spot(2, false), spot(3, true)],
                events: vec![],
                rounds: 1,
                reached: HashSet::from([1]),
                opened: vec![],
                new_game: Default::default(),
            },
            settings: Settings::new(),
            extras: generate::Extras::default(),
            millis: 0,
            standing: OnceLock::new(),
        };
        let rows: Vec<(u64, CheckStatus)> = (benched.rows().into_iter())
            .map(|r| (r.spot.hash, r.status))
            .collect();
        assert_eq!(
            rows,
            [(1, CheckStatus::InLogic), (2, CheckStatus::Unknown)],
            "an impossible check is no row"
        );
    }

    #[test]
    fn a_chain_runs_back_to_the_start_each_check_once() {
        let all = [
            opened(1, &[(Opener::Start, Need::All)]),
            opened(2, &[(Opener::Check(1), Need::All)]),
            opened(3, &[(Opener::Check(1), Need::Any)]),
            opened(
                4,
                &[(Opener::Check(2), Need::Any), (Opener::Check(3), Need::Any)],
            ),
            opened(5, &[(Opener::Event("Fake Gate".into()), Need::All)]),
        ];
        let checks: Vec<String> = chain(&all, 4).into_iter().map(|o| o.check).collect();
        assert_eq!(checks, ["4", "2", "3", "1"]);
        assert!(chain(&all, 9).is_empty(), "not a check the bench reached");
    }

    #[test]
    fn a_round_has_what_opened_its_checks_and_nothing_further_back() {
        let spot = |hash, round| generate::Spot {
            hash,
            round,
            ..Default::default()
        };
        let spots = [
            spot(1, Some(1)),
            spot(2, Some(2)),
            spot(3, Some(2)),
            spot(4, None),
        ];
        let all = [
            opened(1, &[(Opener::Start, Need::All)]),
            opened(2, &[(Opener::Check(1), Need::All)]),
            opened(
                3,
                &[
                    (Opener::Check(1), Need::Any),
                    (Opener::Event("Fake Gate".into()), Need::Any),
                ],
            ),
            opened(4, &[(Opener::Check(2), Need::All)]),
        ];
        let rows: Vec<(String, usize)> = of_round(&spots, &all, 2)
            .into_iter()
            .map(|o| (o.check, o.by.len()))
            .collect();
        assert_eq!(rows, [("2".to_string(), 1), ("3".to_string(), 2)]);
        assert!(
            of_round(&spots, &all, 3).is_empty(),
            "a round with no checks"
        );
    }
}
