//! A night of rounds on a target with a bridge: shuffle a mix, install it, start
//! the game, sweep every spot, append the results, and go again.

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use ounce_romfs::Romfs;
use serde_json::json;

use super::judge::Judge;
use super::plan::{Planned, Trigger, plan};
use super::resume::{Resume, Yielding};
use super::spot::Sweeper;
use super::verdict::Verdict;
use crate::dev::{self, Dev};
use crate::live::Game;
use crate::play::{Input, Start, boot};
use zootr_game::game::Release;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ItemName, item};
use zootr_game::names::slug;
use zootr_game::progress::Run;
use zootr_game::saved::PLAY_TIME;
use zootr_game::savefile;
use zootr_ids::settings::Settings;
use zootr_seed::generate::{self, Extras, Report};
use zootr_services::config::Target;
use zootr_services::install;

mod known;
mod mixes;

pub use known::holder_kind;
use known::order;
pub(super) use known::{Known, at_known, learn};
pub(super) use mixes::START;
pub use mixes::{BASE, MIXES, mix, pinned};

pub(super) const LOOK: Duration = Duration::from_secs(2);
/// How long an event may hold off a give.
pub(super) const CALM: Duration = Duration::from_secs(60);
/// Heart containers given at each start, for 20 hearts: the harness stands
/// still beside enemies while it presses through a spot and the judge
/// thinks. The health switch refills them, and 20 outlast any one hit.
const CONTAINERS: usize = 17;
/// Given at each start, for adult spots: the saved file is a child's with
/// the Kokiri Sword only, and adult Link swung nothing at a pot (Mac,
/// 2026-11-14).
const ADULT_SWORD: &ItemName = item::WEAPON_SWORD_MASTER;
/// The dev switches held at each start: hearts and magic never run out.
/// Ammo and rupees stay real, so a pickup still shows in their counts.
const SWITCHES: dev::Switches = dev::Switches {
    health: true,
    magic: true,
    resources: false,
};
/// Spots in a row the harness may fail to set up before the game restarts:
/// a menu left open refuses every request after it.
const FAILS: usize = 2;
/// Rounds in a row that may end early before the night does: a seed that
/// won't install or a game that won't start isn't mended by another try.
const ROUNDS: usize = 3;
/// How long the night waits after a round that ended early.
const BACK_OFF: Duration = Duration::from_secs(60);
/// Each night folder's rows, one JSON line a spot.
pub(super) const RESULTS: &str = "results.jsonl";

/// The most play a start adds to the save it loads: 8 s measured (86 over a
/// pristine 78), against 52 s for a save that had one sweep spot played on
/// it (the other machine, 2026-11-17).
const START_PLAY: u32 = 30;

/// The most play time any save under `dir` holds, `None` with no save.
fn played(dir: &Path) -> Result<Option<u32>> {
    let mut most = None;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let time = if path.is_dir() {
            played(&path)?
        } else if path.file_name().is_some_and(|n| n == "progress.sav") {
            savefile::read(&savefile::load(&path)?, PLAY_TIME)
        } else {
            None
        };
        most = most.max(time);
    }
    Ok(most)
}

/// Shuffle `seed` with `settings` and `extras`, install it on `target`
/// the way every seed is installed (so a game that builds the patch in
/// keeps one patch for every seed), and plan each spot, the ones in a map
/// without one of `places` skipped.
pub fn pool(
    romfs: &Romfs,
    target: &Target,
    seed: u64,
    (settings, extras): (&Settings, &Extras),
    places: &BTreeSet<dev::Place>,
) -> Result<Vec<Planned>> {
    let release = Release::of(romfs.root());
    let one = std::slice::from_ref(target);
    let write = roll(romfs, seed, settings, extras);
    let report = install::install(one, release, &Run::silent(), write)?;
    planned(romfs, &report, places)
}

/// What writes `seed` with `settings` and `extras` into a folder, for
/// [`install::install`] or [`generate::throwaway`].
pub fn roll<'a>(
    romfs: &'a Romfs,
    seed: u64,
    settings: &'a Settings,
    extras: &'a Extras,
) -> impl FnOnce(&Path) -> Result<Report> + 'a {
    move |dir| generate::generate(romfs, dir, seed, settings, extras, &Run::silent())
}

/// Each of `report`'s spots planned, the ones in a map without one of
/// `places` skipped.
pub fn planned(
    romfs: &Romfs,
    report: &Report,
    places: &BTreeSet<dev::Place>,
) -> Result<Vec<Planned>> {
    let mut planned = plan(romfs, &report.spots)?;
    skip_unreachable(&mut planned, places);
    Ok(planned)
}

/// One night.
pub struct Night<'a, I, J> {
    pub romfs: &'a Romfs,
    /// The game dump, for each map's navmesh.
    pub game: &'a Path,
    pub gd: &'a GameData,
    pub target: &'a Target,
    pub input: I,
    pub judge: J,
    /// The night's folder: `results.jsonl` and a folder of shots a round.
    pub dir: PathBuf,
    /// A save folder copied over the target's before each start, so every
    /// start is the same game.
    pub pristine: Option<PathBuf>,
    /// With no pristine save, start each game on a new file instead of
    /// the target's own saves.
    pub fresh: bool,
    /// Spots a round at most, for a short run. `None` for all.
    pub limit: Option<usize>,
    /// The mix every round sweeps, by its place in [`MIXES`]. `None` for
    /// each in turn.
    pub mix: Option<usize>,
    /// Only the spots [`picked`] by this text. `None` for all.
    pub only: Option<String>,
    /// The seed every round shuffles. `None` for a new one each round.
    pub seed: Option<u64>,
    /// The turn queue to step aside for between spots. `None` sweeps on
    /// regardless.
    pub yielding: Option<Yielding>,
    /// A photo pass's `photos.jsonl`: the side each holder was seen from,
    /// tried first.
    pub sides: Option<PathBuf>,
}

/// How a round ended.
#[derive(PartialEq)]
enum Ended {
    Swept,
    /// Stepped aside for someone waiting for the game.
    Yielded,
}

impl<I: Input, J: Judge> Night<'_, I, J> {
    /// `rounds` rounds, or no end with 0. An error once any of them ended
    /// early, after the rest ran.
    pub fn run(&mut self, rounds: usize) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let places = dev::places(self.romfs)?;
        let rows = std::fs::read_to_string(self.results()).unwrap_or_default();
        let mut resume = Resume::load(&self.dir).unwrap_or_else(|e| {
            eprintln!("starting a new round: {e:#}");
            None
        });
        resume = resume.filter(|r| {
            let (mix, _) = mix(self.mix.unwrap_or(r.round));
            let fits = r.fits(mix, self.only.as_deref(), self.seed);
            if !fits {
                eprintln!(
                    "round {} stopped in another sweep: a new one starts",
                    r.round
                );
            }
            fits
        });
        let first = resume
            .as_ref()
            .map_or_else(|| next_round(&rows), |r| r.round);
        if let Some(y) = &self.yielding {
            y.start();
        }
        let last = (rounds > 0).then(|| last_round(resume.as_ref(), first, rounds));
        let began = last.map_or(first, |l| l - rounds);
        // Kept, not raised: the queue still hears the sweep stopped.
        let ran = each_round(first, last, BACK_OFF, |round| {
            let ended = self.round(round, &places, resume.take(), (began, rounds));
            if let Err(e) = &ended {
                eprintln!("round {round} ended early: {e:#}");
                if let Err(e) = self.note(round, &format!("{e:#}")) {
                    eprintln!("noting round {round}'s error: {e:#}");
                }
            }
            if !matches!(ended, Ok(Ended::Yielded)) {
                Resume::clear(&self.dir);
            }
            ended
        });
        // Two checks: `stop` borrows the night mutably.
        if self.yielding.is_some() {
            self.stop();
        }
        if let Some(y) = &self.yielding {
            y.done();
        }
        ran
    }

    /// Round `round` of the run that `(began, rounds)` tells, or the rest
    /// of it as `resume` left it.
    fn round(
        &mut self,
        round: usize,
        places: &BTreeSet<dev::Place>,
        resume: Option<Resume>,
        (began, rounds): (usize, usize),
    ) -> Result<Ended> {
        let (mix, settings) = mix(self.mix.unwrap_or(round));
        let seed = (resume.as_ref().map(|r| r.seed).or(self.seed))
            .unwrap_or_else(|| zootr_game::rng::time_seed() % 1_000_000);
        let mut resume = resume.unwrap_or(Resume {
            round,
            seed,
            mix: mix.into(),
            only: self.only.clone(),
            done: Vec::new(),
            ..Resume::default()
        });
        (resume.began, resume.rounds) = (began, rounds);
        match resume.done.len() {
            0 => eprintln!("round {round}: {mix}, seed {seed}"),
            n => eprintln!("round {round}: {mix}, seed {seed}, resumed after {n} spots"),
        }
        // Before quitting the game or installing over it: both are the
        // holder's if someone else has the game.
        if self.step_aside(&resume)? {
            return Ok(Ended::Yielded);
        }
        self.stop();
        let mut planned = pool(
            self.romfs,
            self.target,
            seed,
            (&settings, &Extras::default()),
            places,
        )?;
        planned.retain(|p| self.only.as_deref().is_none_or(|text| picked(p, text)));
        let known = self.known();
        order(&mut planned, &known, seed);
        left(&mut planned, &resume, self.limit, |p| p.spot.hash);
        let shots = self.dir.join(format!("round-{round:03}-{seed}"));
        std::fs::create_dir_all(&shots)?;
        if self.step_aside(&resume)? {
            return Ok(Ended::Yielded);
        }
        let mut live = self.start()?;
        let rows = self.results();
        let at = Round {
            round,
            seed,
            mix,
            places,
            shots: &shots,
            rows: &rows,
        };
        for p in &planned {
            if self.step_aside(&resume)? {
                return Ok(Ended::Yielded);
            }
            let first = at_known(p, &known);
            self.attempt(&mut live, &at, p, &first, &name(p), &json!({}))?;
            resume.done.push(p.spot.hash);
            resume.save(&self.dir)?;
        }
        Ok(Ended::Swept)
    }

    /// Whether the turn queue wants the game back: if so, keep the
    /// round's place in `resume.json`.
    fn step_aside(&self, resume: &Resume) -> Result<bool> {
        if !self.yielding.as_ref().is_some_and(Yielding::asked) {
            return Ok(false);
        }
        let done = resume.done.len();
        eprintln!("round {}: stepping aside after {done} spots", resume.round);
        resume.save(&self.dir)?;
        Ok(true)
    }

    /// Sweep `first`, the spot `p` as earlier nights left it: again after a
    /// restart when the game never took its teleport, and again as the
    /// other age when `p`'s map names none. Restarts the game after a spot
    /// that broke it, or after [`FAILS`] setups in a row failed. `tag` adds
    /// its fields to each row.
    pub(super) fn attempt(
        &mut self,
        live: &mut Live,
        at: &Round,
        p: &Planned,
        first: &Planned,
        name: &str,
        tag: &serde_json::Value,
    ) -> Result<()> {
        let mut verdict = self.spot(&live.dev, at, first, name, tag)?;
        if stuck(&verdict) {
            *live = self.start()?;
            let again = format!("{name} (after a restart)");
            verdict = self.spot(&live.dev, at, first, &again, tag)?;
        }
        // The age is read only for a second try: after a crash the game is
        // gone, and the restart below must still run.
        let child = || live.dev.state().ok().map(|s| s.child);
        if let Some(again) = other_age(p, &verdict, child) {
            let again = Planned {
                side: first.side,
                ..again
            };
            let age = if again.child == Some(true) {
                "child"
            } else {
                "adult"
            };
            let named = format!("{name} (as {age})");
            verdict = self.spot(&live.dev, at, &again, &named, tag)?;
        }
        if live.after(&verdict) {
            *live = self.start()?;
        }
        Ok(())
    }

    /// Sweep one spot and record its row.
    pub(super) fn spot(
        &mut self,
        dev: &Dev,
        at: &Round,
        p: &Planned,
        name: &str,
        tag: &serde_json::Value,
    ) -> Result<Verdict> {
        let started = Instant::now();
        let swept = Sweeper {
            dev,
            romfs: self.romfs,
            game: self.game,
            gd: self.gd,
            input: &mut self.input,
            judge: &mut self.judge,
            places: at.places,
            dir: at.shots,
        }
        .sweep(p, name);
        let mut row = json!({
            "round": at.round, "seed": at.seed, "mix": at.mix, "name": name,
            "spot": p.spot, "trigger": kind(&p.trigger), "child": p.child,
            "secs": started.elapsed().as_secs_f32(), "swept": swept,
        });
        if let (Some(row), Some(tag)) = (row.as_object_mut(), tag.as_object()) {
            row.extend(tag.clone());
        }
        append(at.rows, &row)?;
        let verdict = swept.verdict;
        eprintln!("  {name}: {}", serde_json::to_string(&verdict)?);
        Ok(verdict)
    }

    /// Quit the game if it runs.
    pub(super) fn stop(&mut self) {
        if self.input.running() {
            let _ = self.input.quit();
            sleep(LOOK * 2);
        }
    }

    /// Start the game from the pristine save and play into it.
    pub(super) fn start(&mut self) -> Result<Live> {
        self.stop();
        let save = match &self.pristine {
            Some(p) => Some(boot::prepare(
                &Start::Save(p.clone()),
                &boot::SWEEPS,
                "sweep",
            )?),
            None if self.fresh => Some(boot::prepare(&Start::New, &boot::SWEEPS, "sweep")?),
            None => None,
        };
        let live = self.boot(save)?;
        if let Some(pristine) = &self.pristine {
            self.loaded(&live.dev, pristine)?;
        }
        for _ in 0..CONTAINERS {
            self.give(&live.dev, item::OBJ_HEART_CONTAINER)?;
        }
        self.give(&live.dev, ADULT_SWORD)?;
        Ok(live)
    }

    /// Quit, then Continue a copy of the save `live`'s game last wrote.
    pub(super) fn resume(&mut self, live: &Live) -> Result<Live> {
        let from = (live.save.clone()).context("the game's save folder isn't known")?;
        self.stop();
        let save = boot::prepare(&Start::Save(from), &boot::SWEEPS, "sweep")?;
        self.boot(Some(save))
    }

    /// Start the game on `save` and hold the dev switches.
    fn boot(&mut self, save: Option<PathBuf>) -> Result<Live> {
        boot::boot(&mut self.input, self.target, save.as_deref(), boot::LIMIT)?;
        let dev = Dev::new(Game::attach(self.target)?)?;
        dev.set_switches(SWITCHES)?;
        // A target with no `{save}` line plays in its own save folder.
        let save = match self.target.names_save() {
            true => save,
            false => self.target.save_dir.clone(),
        };
        Ok(Live {
            dev,
            fails: 0,
            save,
        })
    }

    /// Refuse a game that didn't load `pristine`: one played longer than
    /// any of its slots plus a start. A game launched without the data
    /// folder its target's save folder names reads another folder's save,
    /// which keeps every chest an earlier run opened (2026-11-17).
    fn loaded(&self, dev: &Dev, pristine: &Path) -> Result<()> {
        let Some(saved) = played(pristine)? else {
            return Ok(());
        };
        let now = dev.read(PLAY_TIME)?;
        ensure!(
            now <= saved + START_PLAY,
            "the game loaded a save played {now} s, the pristine one {saved} s: \
             is {} the save folder it reads?",
            (self.target.save_dir.as_deref()).map_or("nothing".into(), |d| d.display().to_string())
        );
        Ok(())
    }

    /// One `item`, pressing A through any event that holds it off: a new
    /// file's opening talk begins a moment after play does.
    fn give(&mut self, dev: &Dev, item: &ItemName) -> Result<()> {
        let start = Instant::now();
        loop {
            match dev.give_item(self.gd, item, 1) {
                Ok(()) => return Ok(()),
                Err(_) if start.elapsed() < CALM => {
                    self.input.press("A")?;
                    sleep(LOOK);
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub(super) fn results(&self) -> PathBuf {
        self.dir.join(RESULTS)
    }

    /// What the rows of every night beside this one, oldest first, tell of
    /// each spot.
    pub(super) fn known(&self) -> Known {
        let mut nights: Vec<PathBuf> = (self.dir.parent())
            .and_then(|all| std::fs::read_dir(all).ok())
            .into_iter()
            .flatten()
            .flatten()
            .map(|night| night.path().join(RESULTS))
            .collect();
        nights.sort();
        let mut known = Known::default();
        for rows in nights
            .iter()
            .filter_map(|f| std::fs::read_to_string(f).ok())
        {
            learn(&mut known, &rows);
        }
        if let Some(file) = &self.sides {
            known.seen = super::photo::sides(file);
        }
        known
    }

    fn note(&self, round: usize, error: &str) -> Result<()> {
        append(&self.results(), &json!({"round": round, "error": error}))
    }
}

/// Add `row` to the JSON lines file `rows`.
pub(super) fn append(rows: &Path, row: &serde_json::Value) -> Result<()> {
    let mut file = OpenOptions::new().create(true).append(true).open(rows)?;
    writeln!(file, "{row}")?;
    Ok(())
}

/// The game as a round plays it, and the setups in a row that failed.
pub(super) struct Live {
    pub dev: Dev,
    fails: usize,
    /// The folder the game saves to, when known.
    pub save: Option<PathBuf>,
}

impl Live {
    /// Count `verdict`, a spot's last, and say whether the game needs a
    /// restart before the next one: it broke, or [`FAILS`] setups in a row
    /// failed.
    pub(super) fn after(&mut self, verdict: &Verdict) -> bool {
        self.fails = fails_after(self.fails, verdict);
        verdict.broke() || self.fails >= FAILS
    }
}

/// The setups in a row that failed, once `verdict` follows `fails` of them.
fn fails_after(fails: usize, verdict: &Verdict) -> usize {
    match verdict {
        Verdict::SetupFailed(_) => fails + 1,
        _ => 0,
    }
}

/// Runs `go` on each round from `first` until `last` (none for no end) or
/// one that yields. One that ends early is followed by the next after
/// `back_off`, but [`ROUNDS`] of them in a row end the night. An error
/// when any did, saying the last one's.
fn each_round(
    first: usize,
    last: Option<usize>,
    back_off: Duration,
    mut go: impl FnMut(usize) -> Result<Ended>,
) -> Result<()> {
    let (mut early, mut in_a_row) = (0, 0);
    let mut why = None;
    for round in (first..).take_while(|&r| last.is_none_or(|l| r < l)) {
        if in_a_row > 0 {
            sleep(back_off);
        }
        match go(round) {
            Ok(Ended::Yielded) => break,
            Ok(Ended::Swept) => in_a_row = 0,
            Err(e) => {
                (early, in_a_row) = (early + 1, in_a_row + 1);
                why = Some(e);
                if in_a_row == ROUNDS {
                    break;
                }
            }
        }
    }
    match why {
        Some(e) => Err(e.context(format!("{early} rounds ended early, the last one here"))),
        None => Ok(()),
    }
}

/// The round a run of `rounds` ends before, one that starts at `first`: a
/// run of as many that `resume` stopped in ends where it would have.
fn last_round(resume: Option<&Resume>, first: usize, rounds: usize) -> usize {
    let began = resume.filter(|r| r.rounds == rounds).map(|r| r.began);
    began.unwrap_or(first) + rounds
}

/// The round after the last one `results` records, so a night restarted
/// after a deploy goes on through the mixes instead of starting over.
pub(super) fn next_round(results: &str) -> usize {
    (results.lines())
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()?["round"].as_u64())
        .max()
        .map_or(0, |r| r as usize + 1)
}

/// Whether a spot failed because the game took a teleport and never moved,
/// or never took it: only a restart gets it out, so the spot goes again
/// after one.
pub(super) fn stuck(verdict: &Verdict) -> bool {
    let stuck = |why: &str| {
        [dev::NEVER_LANDED, dev::NOT_TAKEN]
            .iter()
            .any(|s| why.contains(s))
    };
    matches!(verdict, Verdict::SetupFailed(why) if stuck(why))
}

/// The round a spot is swept in, for its row.
pub(super) struct Round<'a> {
    pub round: usize,
    pub seed: u64,
    pub mix: &'static str,
    pub places: &'a BTreeSet<dev::Place>,
    pub shots: &'a Path,
    /// The JSON lines file each spot's row goes to.
    pub rows: &'a Path,
}

/// The spot again as the other age, when it came to nothing in a map that
/// names no age. Logic lists most dungeon checks for both ages, so only a
/// try tells which one a room needs. `child` reads Link's age when it
/// ended, only when a second try is due: none when the game can't say.
fn other_age(
    p: &Planned,
    verdict: &Verdict,
    child: impl FnOnce() -> Option<bool>,
) -> Option<Planned> {
    let tried = matches!(verdict, Verdict::Nothing | Verdict::SetupFailed(_)) && !stuck(verdict);
    let m = map(p);
    if !(tried && p.child.is_none() && !m.is_empty() && zootr_game::placed::era(&m).is_none()) {
        return None;
    }
    Some(Planned {
        child: Some(!child()?),
        ..p.clone()
    })
}

/// Keep the round's spots `resume` didn't sweep yet, within `limit` spots
/// all told, its done ones counted.
fn left<T>(planned: &mut Vec<T>, resume: &Resume, limit: Option<usize>, hash: impl Fn(&T) -> u64) {
    resume.skip(planned, hash);
    planned.truncate(limit.map_or(usize::MAX, |l| l.saturating_sub(resume.done.len())));
}

/// Skip the spots in a map with no arrival point, which a warp can't reach,
/// so a short run spends its spots on ones it can sweep.
fn skip_unreachable(planned: &mut [Planned], places: &BTreeSet<dev::Place>) {
    for p in planned {
        let m = map(p);
        if !m.is_empty() && !places.iter().any(|pl| pl.map == m) {
            p.trigger = Trigger::Skip(format!("no arrival point in {m}"));
        }
    }
}

/// Whether `--only text` keeps `p`: its name, holder or the seed's item
/// there holds each of `text`'s comma-separated parts.
fn picked(p: &Planned, text: &str) -> bool {
    let fields = [name(p), p.spot.holder.clone(), p.spot.item.clone()];
    text.split(',')
        .all(|part| fields.iter().any(|f| f.contains(part)))
}

/// The map a spot is swept in, for sweeping a map's spots together.
fn map(p: &Planned) -> String {
    p.trigger.map().unwrap_or_default().to_owned()
}

/// How the sweep triggers a spot, or why it skips it.
pub fn how(t: &Trigger) -> String {
    match t {
        Trigger::Skip(why) => format!("skip: {why}"),
        t => kind(t).into(),
    }
}

pub fn kind(t: &Trigger) -> &'static str {
    match t {
        Trigger::Open { .. } => "open",
        Trigger::Talk { .. } => "talk",
        Trigger::Play { .. } => "play",
        Trigger::Skip(_) => "skip",
    }
}

/// The spot as the spoiler names it.
pub fn name(p: &Planned) -> String {
    let s = &p.spot;
    let what = [&s.place, &s.chest_name, &s.holder]
        .into_iter()
        .find(|t| !t.is_empty())
        .cloned()
        .unwrap_or_default();
    let name = format!("{} {what}", s.area_name).trim().to_owned();
    if slug(&name).is_empty() {
        format!("{:x}", s.hash)
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{actor, item, map};
    use zootr_ids::settings::{DungeonKeys, Setting};

    /// The sweep installs like every seed: a game that builds the patch
    /// in gets the same code-only exefs patch from two seeds as far apart
    /// as the mixes go, so no round rebuilds it.
    #[test]
    fn a_resumed_run_ends_where_it_would_have() {
        let place = Resume {
            round: 2,
            began: 0,
            rounds: 5,
            ..Resume::default()
        };
        assert_eq!(last_round(Some(&place), 2, 5), 5);
        assert_eq!(last_round(Some(&place), 2, 1), 3, "another count");
        assert_eq!(last_round(None, 2, 5), 7);
    }

    #[test]
    fn every_sweep_seed_leaves_one_exefs_patch() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let _turn = zootr_services::install::INSTALLS.lock().unwrap();
        let dir = scratch::dir("zootr-sweep-patch");
        let target = Target {
            name: "FakeNative".into(),
            app: dir.join("nothing runs this"),
            mod_dir: dir.join("mod"),
            rebuild: Some(zootr_services::config::Rebuild::default()),
            ..Default::default()
        };
        let (_, mut wide) = mix(pinned("everything").unwrap());
        wide.set(Setting::Chests, true);
        wide.set(Setting::Keys, DungeonKeys::Singles);
        let places = dev::places(&romfs).unwrap();
        let h = zootr_patch::patch::Hook::of(Release::of(romfs.root()));
        let code = h.pchtxt(&h.code_patches().unwrap());
        for (seed, settings) in [(1, Settings::new()), (2, wide)] {
            pool(
                &romfs,
                &target,
                seed,
                (&settings, &Extras::default()),
                &places,
            )
            .unwrap();
            let exefs =
                std::fs::read_to_string(zootr_patch::patch::exefs(&target.mod_dir)).unwrap();
            assert!(
                exefs == code,
                "seed {seed}'s exefs patch isn't the code alone"
            );
        }
    }

    #[test]
    fn only_keeps_the_spots_whose_name_holder_or_item_holds_each_part() {
        needs_names!();
        let mut cow = Planned::open(map::KAKARIKO_VILLAGE_CHILD);
        cow.spot.area_name = "Kakariko Village".into();
        cow.spot.chest_name = "Lon Lon Milk (Cow)".into();
        cow.spot.holder = "Cow".into();
        let mut pot = Planned::open(map::KOKIRI_FOREST_CHILD);
        pot.spot.holder = actor::OBJ_POT_A_01.to_string();
        assert!(picked(&cow, "Cow") && picked(&cow, "Kakariko"));
        assert!(picked(&pot, "Pot") && !picked(&pot, "Cow"));
        pot.spot.item = item::MELODY_SUN_SONG.to_string();
        assert!(picked(&pot, "Pot,Melody") && !picked(&pot, "Pot,Bow"));
    }

    #[test]
    fn a_dungeon_spot_that_came_to_nothing_goes_again_as_the_other_age() {
        needs_names!();
        let child = || Some(true);
        let again = other_age(&Planned::open(map::SPIRIT_TEMPLE), &Verdict::Nothing, child);
        assert_eq!(again.map(|p| p.child), Some(Some(false)));
        let failed = Verdict::SetupFailed("x".into());
        assert!(other_age(&Planned::open(map::SPIRIT_TEMPLE), &failed, || Some(false)).is_some());
        assert!(other_age(&Planned::open(map::SPIRIT_TEMPLE), &Verdict::Pass, child).is_none());
        assert!(
            other_age(
                &Planned::open(map::KOKIRI_FOREST_CHILD),
                &Verdict::Nothing,
                child
            )
            .is_none(),
            "its map names its age"
        );
        assert!(
            other_age(
                &Planned::open(map::SPIRIT_TEMPLE),
                &Verdict::Nothing,
                || None
            )
            .is_none(),
            "the game can't say Link's age"
        );
        let tried = Planned {
            child: Some(false),
            ..Planned::open(map::SPIRIT_TEMPLE)
        };
        assert!(
            other_age(&tried, &Verdict::Nothing, || Some(false)).is_none(),
            "once"
        );
    }

    #[test]
    fn a_teleport_that_never_lands_restarts_the_game_not_the_age() {
        let never = Verdict::SetupFailed(format!("{}: still busy after 30s", dev::NEVER_LANDED));
        assert!(stuck(&never));
        let ignored = format!("{} to {}/Start", dev::NOT_TAKEN, map::GERUDO_FORTRESS_ADULT);
        assert!(stuck(&Verdict::SetupFailed(ignored)));
        assert!(!stuck(&Verdict::SetupFailed("no arrival point".into())));
        let unread = || -> Option<bool> { panic!("no second try, so no age read") };
        assert!(other_age(&Planned::open(map::SPIRIT_TEMPLE), &never, unread).is_none());
    }

    #[test]
    fn a_crash_restarts_the_game_without_reading_its_age() {
        needs_names!();
        let crash = Verdict::Crash(crate::live::CLOSED.into());
        let unread = || -> Option<bool> { panic!("the game is gone") };
        assert!(other_age(&Planned::open(map::SPIRIT_TEMPLE), &crash, unread).is_none());
        assert!(crash.broke());
    }

    #[test]
    fn a_resumed_round_sweeps_its_limit_all_told() {
        let resume = Resume {
            done: vec![3, 1],
            ..Resume::default()
        };
        let mut planned = vec![1, 2, 3, 4, 5];
        left(&mut planned, &resume, Some(3), |&p| p);
        assert_eq!(planned, [2]);
        let mut planned = vec![1, 2, 3, 4];
        left(&mut planned, &resume, None, |&p| p);
        assert_eq!(planned, [2, 4]);
    }

    #[test]
    fn a_night_whose_rounds_keep_ending_early_stops_and_says_so() {
        let ran = |last, ends: &dyn Fn(usize) -> Result<Ended>| {
            let mut went = vec![];
            let ended = each_round(4, last, Duration::ZERO, |round| {
                went.push(round);
                ends(round)
            });
            (went, ended.map_err(|e| format!("{e:#}")))
        };
        let (went, ended) = ran(None, &|_| anyhow::bail!("no game"));
        assert_eq!(went, [4, 5, 6], "no end asked for, but none in sight");
        assert!(ended.unwrap_err().ends_with("no game"));
        let (went, ended) = ran(Some(9), &|r| match r % 2 {
            0 => anyhow::bail!("round {r}"),
            _ => Ok(Ended::Swept),
        });
        assert_eq!(went, [4, 5, 6, 7, 8], "one early round costs only itself");
        assert!(ended.unwrap_err().starts_with("3 rounds"));
        let (went, ended) = ran(None, &|r| {
            Ok(match r {
                5 => Ended::Yielded,
                _ => Ended::Swept,
            })
        });
        assert_eq!((went, ended), (vec![4, 5], Ok(())));
    }

    #[test]
    fn setups_that_fail_in_a_row_are_counted_until_one_works() {
        let failed = Verdict::SetupFailed("a menu is open".into());
        let one = fails_after(0, &failed);
        assert!(one < FAILS && fails_after(one, &failed) >= FAILS);
        assert_eq!(fails_after(one, &Verdict::Nothing), 0);
    }

    #[test]
    fn a_restarted_night_goes_on_from_its_last_round() {
        assert_eq!(next_round(""), 0);
        let rows = "{\"round\":0,\"name\":\"a\"}\n{\"round\":6,\"error\":\"x\"}\n\
                    {\"round\":2,\"name\":\"b\"}\nnot json\n";
        assert_eq!(next_round(rows), 7);
    }

    #[test]
    fn a_map_with_no_arrival_point_is_skipped() {
        let mut planned = [
            Planned::open(map::KOKIRI_FOREST_CHILD),
            Planned::open(map::BOSS_RUSH_INTERVAL_ROOM),
        ];
        let places =
            BTreeSet::from([
                dev::Place::parse(&format!("{}/Start", map::KOKIRI_FOREST_CHILD)).unwrap(),
            ]);
        skip_unreachable(&mut planned, &places);
        assert_eq!(kind(&planned[0].trigger), "open");
        assert_eq!(
            planned[1].trigger,
            Trigger::Skip(format!(
                "no arrival point in {}",
                map::BOSS_RUSH_INTERVAL_ROOM
            ))
        );
    }
}
