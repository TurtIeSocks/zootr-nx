//! The bench seed: one shuffled in memory with the draft settings and
//! never installed, for the dev map. One is held at a time, its version
//! bumped on each shuffle.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use anyhow::{Context, anyhow};
use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use zootr_game::progress;
use zootr_ids::settings::Settings;
use zootr_logic::logic::opened::{self, Dependence, Opened, Opener};
use zootr_logic::rules::kept::Loaded;
use zootr_seed::generate::{self, Bench};
use zootr_seed::standing::{CheckStatus, Details, Standing};
use zootr_seed::tracker::Row;
use zootr_services::config::Config;
use zootr_services::history::Summary;

use crate::live_tab::Live;
use crate::map_dev::DevLogics;
use crate::{Res, blocking, text};

/// A bench seed and what it was shuffled with.
pub(crate) struct Benched {
    pub(crate) version: u32,
    pub(crate) bench: Bench,
    pub(crate) settings: Settings,
    extras: generate::Extras,
    millis: u32,
    /// The logic it was shuffled with, whatever the files say since.
    logic: Arc<Loaded>,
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
                let romfs = config.romfs()?;
                let gd = app.state::<Live>().gamedata(&config)?;
                let (bench, book) = (&self.bench, &self.logic.book);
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
}

/// `bench`'s checks as the Checks tab's rows, none checked: in logic where
/// the playthrough reaches them. A check generation left impossible is no
/// row.
pub(crate) fn rows(bench: &Bench) -> Vec<Row> {
    let row = |spot: &generate::Spot| {
        let status = match bench.reached.contains(&spot.hash) {
            true => CheckStatus::InLogic,
            false => CheckStatus::Unknown,
        };
        Row::untracked(spot.clone(), status)
    };
    let shown = bench.spots.iter().filter(|s| !s.impossible);
    shown.map(row).collect()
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
        let romfs = config.romfs()?;
        let (settings, extras) = (config.draft.settings.clone(), config.extras());
        let seed = seed.unwrap_or_else(zootr_game::rng::time_seed);
        let logic = app.state::<DevLogics>().book()?;
        let began = Instant::now();
        let bench = generate::bench(&romfs, seed, &settings, &extras, &logic.book)?;
        let millis = u32::try_from(began.elapsed().as_millis()).unwrap_or(u32::MAX);
        let mut kept = self.0.lock().unwrap();
        // Held while this one was shuffled: the seed held stays.
        if kept.hold
            && let Some(held) = &kept.held
        {
            return Ok(held.clone());
        }
        kept.version += 1;
        let benched = Arc::new(Benched {
            version: kept.version,
            bench,
            settings,
            extras,
            millis,
            logic,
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
        let hash = crate::check_hash(&hash)?;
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
    let hash = crate::check_hash(&hash).map_err(text)?;
    let held = app.state::<Benches>().held();
    let held = held.ok_or("Shuffle a bench seed first")?;
    let chain = opened::chain(&held.bench.opened, hash);
    Ok(chain.into_iter().map(opened_by).collect())
}

/// `o` as the dev map reads it.
fn opened_by(o: &Opened) -> OpenedBy {
    let arrow = |(opener, need): &(Opener, Dependence)| {
        let from = match opener {
            Opener::Check(h) => BenchOpener::Check(h.to_string()),
            Opener::Event(name) => BenchOpener::Event(name.clone()),
            Opener::Start => BenchOpener::Start,
        };
        let need = match need {
            Dependence::All => BenchNeed::All,
            Dependence::Any => BenchNeed::Any,
        };
        (from, need)
    };
    OpenedBy {
        check: o.check.to_string(),
        by: o.by.iter().map(arrow).collect(),
    }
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

    fn opened(check: u64, by: &[(Opener, Dependence)]) -> Opened {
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
        let bench = Bench {
            seed: 7,
            spots: vec![spot(1, false), spot(2, false), spot(3, true)],
            events: vec![],
            rounds: 1,
            reached: HashSet::from([1]),
            opened: vec![],
            new_game: Default::default(),
        };
        let rows: Vec<(u64, CheckStatus)> = (rows(&bench).into_iter())
            .map(|r| (r.spot.hash, r.status))
            .collect();
        assert_eq!(
            rows,
            [(1, CheckStatus::InLogic), (2, CheckStatus::Unknown)],
            "an impossible check is no row"
        );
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
            opened(1, &[(Opener::Start, Dependence::All)]),
            opened(2, &[(Opener::Check(1), Dependence::All)]),
            opened(
                3,
                &[
                    (Opener::Check(1), Dependence::Any),
                    (Opener::Event("Fake Gate".into()), Dependence::Any),
                ],
            ),
            opened(4, &[(Opener::Check(2), Dependence::All)]),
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
