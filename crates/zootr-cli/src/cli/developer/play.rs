//! The commands that drive the target's game: `zootr boot` starts it,
//! `quit` quits it, `play` runs a script on it, `look` asks a vision
//! model about its frame, `photo` shoots each check, `sweep` runs a night
//! of rounds and `drill` the harness ladder, and the sweep and drill
//! reports.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use jiff::ZonedDateTime;
use ounce_romfs::Romfs;

use super::args::{JudgeArgs, StartArgs};
use super::running::{saved_test, target_input};
use super::sweep_args::{Asked, SweepArgs, next};
use zootr_game::gamedata::GameData;
use zootr_game::vision::Vision;
use zootr_live::dev::Dev;
use zootr_live::live::{self, Game};
use zootr_live::play::{self, Launch, Report, Run, Script, boot};
use zootr_live::sweep::drills::{self, Skill};
use zootr_live::sweep::gauntlet;
use zootr_live::sweep::gauntlet::grid::Run as GauntletKind;
use zootr_live::sweep::gauntlet::nightly::Nightly;
use zootr_live::sweep::judge::{Judge, ModelJudge};
use zootr_live::sweep::night::{self, Night};
use zootr_live::sweep::photo::{Mode, Swing};
use zootr_live::sweep::report;
use zootr_live::sweep::resume::Yielding;
use zootr_seed::generate::throwaway;
use zootr_services::config::Config;
use zootr_services::history::History;
use zootr_services::turn;

/// How long the game gets to start and load.
const LAUNCH: Duration = Duration::from_secs(180);

/// `zootr boot`: the game started on a kept save or a new file, into play.
pub(super) fn boot_command(start: StartArgs, limit: u64) -> Result<()> {
    let launch = Launch::named(start.save.clone(), start.new)?
        .context("name a start: --save NAME or --new")?;
    let (target, mut input) = target_input()?;
    let begun = Instant::now();
    let save = boot_on(
        &mut input,
        &target,
        &launch,
        &start,
        Duration::from_secs(limit),
    )?;
    let map = Dev::new(Game::attach(&target)?).and_then(|dev| dev.state());
    let map = map.map(|s| s.map).unwrap_or_else(|_| "?".into());
    println!("in play on {map} after {} s", begun.elapsed().as_secs());
    println!("save folder: {}", save.display());
    Ok(())
}

/// `zootr quit`: the game on this session's slot quit, on its turn.
pub(super) fn quit_command(session: &str) -> Result<()> {
    turn::hold(session)?;
    let (_, mut input) = target_input()?;
    println!("{}", quit(&mut input)?);
    Ok(())
}

/// The line saying how quitting `input`'s game went.
fn quit(input: &mut impl play::Input) -> Result<String> {
    Ok(input.quit()?.to_string())
}

/// Start the game on `launch` from a run folder of its own, on this
/// session's turn, and return that folder. Once Link is in play the bottle
/// tutorial is marked done, unless `start` keeps it.
fn boot_on(
    input: &mut impl play::Input,
    target: &zootr_services::config::Target,
    launch: &Launch,
    start: &StartArgs,
    limit: Duration,
) -> Result<PathBuf> {
    let held = || turn::hold(&start.session);
    let booted = boot::held(input, target, launch, held, start.bottle_tutorial, limit)?;
    Ok(booted.save)
}

pub(super) fn play(
    romfs: &Romfs,
    script_path: &Path,
    attach: bool,
    stall: u64,
    start: StartArgs,
) -> Result<()> {
    let script = Script::load(script_path)?;
    let setup = match &script.test {
        Some(name) => Some(saved_test(name)?),
        None => script.setup.clone(),
    };
    let gd = GameData::named(romfs)?;
    let (target, mut input) = target_input()?;
    let launch = match attach {
        true => None,
        false => Launch::named(start.save.clone(), start.new)?.or(script.launch.clone()),
    };
    if let Some(launch) = &launch {
        boot_on(&mut input, &target, launch, &start, boot::LIMIT)?;
    }
    let attach = attach || launch.is_some();
    if !attach {
        boot::built(&target)?;
    }
    let connect = || Dev::new(Game::attach(&target)?);
    let ready = |dev: &Dev| Ok(dev.state().is_ok_and(|s| !s.loading && !s.map.is_empty()));
    let dev = play::session(&mut input, attach, connect, ready, (LAUNCH, live::TICK))?;
    let dir = play::folder("play", &script.name)?;
    let report = Report {
        name: script.name.clone(),
        script: script_path.to_path_buf(),
        seed: seed(),
        started: jiff::ZonedDateTime::now()
            .strftime("%Y-%m-%d %H:%M:%S")
            .to_string(),
        ..Default::default()
    };
    let near = match &setup {
        Some(setup) => zootr_live::dev::near(romfs, setup, || dev.map())?,
        None => None,
    };
    let run = Run {
        script: &script,
        setup: setup.as_ref(),
        near,
        dir: &dir,
        stall: Duration::from_secs(stall),
    };
    let report = play::run(&dev, &gd, &mut input, &run, report)?;
    println!("{}", report.verdict());
    println!("{}", dir.join("report.md").display());
    if !report.passed() {
        bail!("the run failed");
    }
    Ok(())
}

/// `zootr look`: the target's frame, or a saved `frame`, asked about.
pub(super) fn look(
    vision: &Vision,
    questions: &[String],
    keep: Option<&Path>,
    frame: Option<&Path>,
) -> Result<()> {
    vision.check_key()?;
    let looked = match frame {
        Some(frame) => zootr_live::look::look_at(vision, frame, questions)?,
        None => {
            let (_, mut game) = target_input()?;
            zootr_live::look::look(vision, &mut *game, questions, keep)?
        }
    };
    println!("{}", serde_json::to_string(&looked)?);
    Ok(())
}

/// What `zootr photo` shoots and how.
pub(super) struct Shoot<'a> {
    /// The checks of this area.
    pub area: Option<&'a str>,
    /// The checks with these hashes.
    pub hashes: &'a [u64],
    /// The folder the photos go in. A pass without one lists its checks.
    pub out: Option<&'a Path>,
    pub mode: Mode,
    pub swing: Swing,
    pub day_skulltulas: bool,
}

/// `zootr photo`: each check `shoot` picks, photographed on the running
/// game into its `out` (or listed when a pass has no `out`), or the one
/// check gone to or shot by hand, as its `mode` says.
pub(super) fn photo(
    romfs: &Romfs,
    shoot: Shoot,
    vision: impl FnOnce() -> Result<Vision>,
) -> Result<()> {
    let Shoot {
        area,
        hashes,
        out,
        mode,
        swing,
        day_skulltulas,
    } = shoot;
    let subjects = zootr_live::sweep::photo::subjects(romfs, area, hashes)?;
    ensure!(!subjects.is_empty(), "no check fits");
    if mode != Mode::Pass {
        ensure!(hashes.len() == 1, "--go and --here take one --hash");
    }
    let shot = |out: &Path| {
        let vision = match mode {
            Mode::Pass => Some(vision()?),
            _ => None,
        };
        if let Some(v) = &vision {
            v.check_key()?;
        }
        turn::hold(&turn::session())?;
        std::fs::create_dir_all(out)?;
        let (target, mut input) = target_input()?;
        let dev = Dev::new(Game::attach(&target)?)?;
        let places = zootr_live::dev::places(romfs)?;
        let stop = turn::kept(turn::session(), crate::cli::connect::RENEW);
        let stamp = (
            Some(env!("CARGO_PKG_VERSION").to_owned()),
            installed().ok().flatten(),
        );
        let vision = vision.as_ref();
        let mut pass = zootr_live::sweep::photo::Pass::new(
            &dev, &mut input, vision, romfs, &places, out, stamp,
        )?;
        pass.swing = swing;
        pass.day_skulltulas = day_skulltulas;
        match mode {
            Mode::Pass => {
                pass.run(&subjects, || turn::from_claude() && turn::lost(&stop))?;
                println!("{}", out.join(zootr_live::sweep::photo::LINES).display());
            }
            Mode::Go(pick) => println!("{}", pass.go(&subjects[0], pick)?),
            Mode::Here => {
                let line = pass.here(&subjects[0])?;
                println!("{}", out.join(format!("{}.png", line.hash)).display());
            }
        }
        Ok(())
    };
    match (out, mode) {
        (Some(out), _) => shot(out),
        (None, Mode::Go(_)) => throwaway(shot),
        (None, _) => {
            subjects.iter().for_each(|s| println!("{s}"));
            Ok(())
        }
    }
}

/// The installed seed, as the app's history names it, if any.
fn installed() -> Result<Option<String>> {
    let history = History::load()?;
    let id = history.installed().id;
    Ok(match id.map(|id| (id, history.get(id))) {
        Some((id, Ok(e))) if !e.label.name.is_empty() => Some(format!("#{id}, {}", e.label.name)),
        Some((id, _)) => Some(format!("#{id}")),
        None => None,
    })
}

/// [`installed`], in words.
fn seed() -> String {
    match installed() {
        Ok(Some(seed)) => seed,
        Ok(None) => "none installed".into(),
        Err(_) => "unknown, the history couldn't be read".into(),
    }
}

impl JudgeArgs {
    /// The judge these name, and the save each start loads.
    fn judge(self) -> Result<(ModelJudge, Option<PathBuf>)> {
        let (Some(key_file), Some(playbook)) = (self.judge_key_file, self.playbook) else {
            bail!("--judge-key-file and --playbook are required");
        };
        let lessons = (self.lessons).unwrap_or_else(|| playbook.with_file_name("lessons.md"));
        let api = self.judge_api;
        let vision = Vision::new(
            api,
            self.judge_url,
            self.judge_model,
            key_file,
            self.judge_effort,
        )?;
        vision.check_key()?;
        let judge = ModelJudge {
            vision,
            playbook,
            lessons,
        };
        // A mistyped path shows now, not at a spot an hour in.
        judge.system()?;
        Ok((judge, self.pristine))
    }
}

/// A night on the configured target, judged by `judge`, each start on
/// `pristine` when given, writing to `dir`, handed to `go`.
fn with_night<J: Judge, T>(
    romfs: &Romfs,
    (judge, pristine): (J, Option<PathBuf>),
    dir: PathBuf,
    go: impl FnOnce(&mut Night<Box<dyn play::Input>, J>) -> Result<T>,
) -> Result<T> {
    let (target, input) = target_input()?;
    let gd = zootr_live::sweep::game_data(romfs)?;
    let mut night = Night {
        romfs,
        gd: &gd,
        target: &target,
        input,
        judge,
        dir,
        pristine,
        fresh: false,
        limit: None,
        mix: None,
        only: None,
        seed: None,
        yielding: None,
        sides: None,
    };
    go(&mut night)
}

/// The place in the turn queue of the run kept in `dir`, on `game`.
fn yields(game: String, dir: &Path) -> Result<Yielding> {
    let turn = Config::load()?.turn;
    ensure!(
        turn.remote(),
        "--yield needs a queue: set `turn.url` in the config"
    );
    let name = dir
        .file_name()
        .map_or("sweep".into(), |n| n.to_string_lossy().into_owned());
    Ok(Yielding { turn, game, name })
}

/// `zootr sweep`: the night `args` name, kept in `dir`.
pub(super) fn sweep(romfs: &Romfs, dir: PathBuf, args: SweepArgs) -> Result<()> {
    let SweepArgs {
        rounds,
        limit,
        mix,
        only,
        seed,
        yield_to,
        sides,
        judge,
        ..
    } = args;
    let mix = mix.map(|name| night::pinned(&name)).transpose()?;
    let yielding = yield_to.map(|game| yields(game, &dir)).transpose()?;
    with_night(romfs, judge.judge()?, dir, |night| {
        night.limit = limit;
        night.mix = mix;
        night.only = only;
        night.seed = seed;
        night.yielding = yielding;
        night.sides = sides;
        night.run(rounds)
    })
}

/// `zootr drill`: the drills `skill` and `name` pick, `repeat` times over.
pub(super) fn drill(
    romfs: &Romfs,
    judge: JudgeArgs,
    dir: PathBuf,
    skill: Option<Skill>,
    name: Option<&str>,
    repeat: usize,
) -> Result<()> {
    let drills = drills::chosen(skill, name);
    if drills.is_empty() {
        bail!("no drill fits");
    }
    let turn = turn::harness(turn::session(), crate::cli::connect::RENEW)?;
    with_night(romfs, judge.judge()?, dir, |night| {
        night.ladder(&drills, repeat, &turn)
    })
}

/// `zootr sweep report` and `zootr drill report`.
pub(super) fn sweep_report(
    dir: &Path,
    from: Option<u64>,
    to: Option<u64>,
    ladders: &[PathBuf],
) -> Result<()> {
    let rows = report::sweep_rows(dir).with_context(|| format!("reading {}", dir.display()))?;
    let texts = ladders.iter().map(|l| ladder_rows(l));
    let proven = report::proven(&texts.collect::<Result<Vec<_>>>()?);
    let shown = report::sweep(&rows, from, to, (!ladders.is_empty()).then_some(&proven));
    print!("{shown}");
    Ok(())
}

pub(super) fn drill_report(dir: &Path) -> Result<()> {
    print!("{}", report::drills(&ladder_rows(dir)?));
    Ok(())
}

/// The drill rows in a ladder's folder.
fn ladder_rows(dir: &Path) -> Result<String> {
    let file = dir.join(drills::ROWS);
    std::fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))
}

/// `zootr gauntlet`: the run `asked` for on this machine's game, which this
/// session must hold or yield, then the game given back and an exit with the
/// run's code once the report is written.
pub(super) fn gauntlet_run(romfs: &Romfs, asked: Asked) -> Result<()> {
    let Asked {
        mut g,
        out,
        pristine,
        sides,
        until,
        history,
        yield_to,
    } = asked;
    let session = turn::session();
    let until = until
        .map(|time| next(time, &ZonedDateTime::now()))
        .transpose()?;
    ensure!(
        until.is_some() || (yield_to.is_none() && history.is_none()),
        "--yield and --history are for a night: give it --until"
    );
    ensure!(
        until.is_some() == (g.run == GauntletKind::Night),
        "--until is for `night`"
    );
    ensure!(
        until.is_none() || g.checks.is_empty(),
        "a `night` picks its own checks: --check is for the other runs"
    );
    ensure!(
        !(until.is_some() && g.fail_fast),
        "a night goes on after a failure: leave --fail-fast off"
    );
    match &yield_to {
        Some(game) => turn::name_game(game)?,
        None => g.turn = Some(turn::harness(session.clone(), crate::cli::connect::RENEW)?),
    }
    let dir = match out {
        Some(dir) => dir,
        None => play::folder("gauntlet", &format!("{:?}", g.run))?,
    };
    let fresh = pristine.is_none();
    let judge = (gauntlet::script::Scripted, pristine);
    let held = yield_to.is_none();
    let yielding = yield_to.map(|game| yields(game, &dir)).transpose()?;
    let code = with_night(romfs, judge, dir.clone(), |night| {
        night.fresh = fresh;
        night.sides = sides;
        night.yielding = yielding;
        match until {
            Some(until) => night.nightly(
                &g,
                &Nightly {
                    until: until.timestamp(),
                    history: history.unwrap_or_else(|| dir.with_file_name("history.json")),
                },
            ),
            None => night.gauntlet(&g),
        }
    })?;
    // The run's code still stands when the queue can't be reached.
    if held && let Err(e) = turn::free(&session) {
        eprintln!("the game wasn't given back, free it with `zootr turn free`: {e:#}");
    }
    println!("{}", dir.join(gauntlet::REPORT).display());
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::developer::{Command, parsed};
    use zootr_live::play::Closed;

    /// A game whose quit goes as it says.
    struct Quits(Closed);

    impl play::Input for Quits {
        fn running(&self) -> bool {
            self.0 != Closed::Already
        }

        fn launch(&mut self, _: Option<&Path>) -> Result<()> {
            Ok(())
        }

        fn keys(&self) -> Result<()> {
            Ok(())
        }

        fn hold(&mut self, _: &str, _: u64) -> Result<()> {
            Ok(())
        }

        fn stick(&mut self, _: &str, _: u64) -> Result<()> {
            Ok(())
        }

        fn shot(&mut self, _: &Path) -> Result<()> {
            Ok(())
        }

        fn quit(&mut self) -> Result<Closed> {
            Ok(self.0)
        }
    }

    #[test]
    fn quit_takes_the_session() {
        let line = ["zootr", "quit", "--session", "fake-mine"];
        let Command::Quit { session } = parsed(line) else {
            panic!("not a quit");
        };
        assert_eq!(session, "fake-mine");
    }

    #[test]
    fn each_way_a_quit_goes_has_its_line() {
        let said = |closed| quit(&mut Quits(closed)).unwrap();
        assert_eq!(said(Closed::Already), "no game was running");
        assert_eq!(said(Closed::Asked), "the game quit when asked");
        assert_eq!(
            said(Closed::Ended),
            "the game didn't quit when asked, so its process was ended"
        );
    }
}
