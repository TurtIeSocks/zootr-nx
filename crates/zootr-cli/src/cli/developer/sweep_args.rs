//! The arguments of the night harness's runs: `zootr sweep` and
//! `zootr gauntlet`.

use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, Subcommand};
use jiff::ZonedDateTime;
use jiff::civil::Time;

use super::args::JudgeArgs;
use zootr_live::sweep::gauntlet::Gauntlet;
use zootr_live::sweep::gauntlet::hang::Limits;

/// `zootr sweep`.
#[derive(Args)]
pub struct SweepArgs {
    #[command(subcommand)]
    pub(super) report: Option<SweepReport>,
    /// The night's folder.
    #[arg(long, required = true)]
    pub(super) out: Option<PathBuf>,
    /// Rounds to run, 0 for no end.
    #[arg(long, default_value_t = 1)]
    pub(super) rounds: usize,
    /// Spots a round at most, for a short run.
    #[arg(long)]
    pub(super) limit: Option<usize>,
    /// Every round in the settings mix whose name starts with this,
    /// like `everything`, instead of each mix in turn.
    #[arg(long)]
    pub(super) mix: Option<String>,
    /// Only the spots whose name, holder or seed item holds this, like
    /// `Cow`, for a run that tries one fix. Commas join parts that
    /// must all match: `Pot,Melody` is a pot holding a song.
    #[arg(long)]
    pub(super) only: Option<String>,
    /// Every round on this seed, as a night's round named it
    /// (`round-011-412851`), to see a failure again.
    #[arg(long)]
    pub(super) seed: Option<u64>,
    /// Step aside between spots whenever someone waits for this game
    /// in the turn queue, keeping the round's place in
    /// `<out>/resume.json`. Run again, it waits for the game, then
    /// finishes that round.
    #[arg(long = "yield", value_name = "GAME")]
    pub(super) yield_to: Option<String>,
    /// A photo pass's `photos.jsonl`: each holder is used from the side
    /// it was framed from first, until a night learns a better one.
    #[arg(long, value_name = "FILE")]
    pub(super) sides: Option<PathBuf>,
    #[command(flatten)]
    pub(super) judge: JudgeArgs,
}

/// `sweep report`.
#[derive(Subcommand)]
pub enum SweepReport {
    /// Tally a sweep's rows by holder kind and verdict, and its failures by
    /// how the walk and use ended.
    Report {
        /// A night's folder, or a folder of nights.
        #[arg(long)]
        out: PathBuf,
        /// From this round on.
        #[arg(long)]
        from: Option<u64>,
        /// Up to this round.
        #[arg(long)]
        to: Option<u64>,
        /// A ladder's folder, once for each machine. Its proven skills turn
        /// a "nothing" that leans on an unproven one into "unproven".
        #[arg(long)]
        drills: Vec<PathBuf>,
    },
}

/// `zootr gauntlet`.
#[derive(Args)]
pub struct GauntletArgs {
    /// What to run: `places` is the tour alone, `holders` and `items`
    /// one row or column of the grid, `quick` and `full` the tour and
    /// the grid, `night` the grid over many nights.
    #[arg(value_enum)]
    pub(super) run: zootr_live::sweep::gauntlet::grid::Run,
    /// Only this holder kind, like `pot`. Repeatable.
    #[arg(long = "holder")]
    pub(super) holders: Vec<String>,
    /// Only this item kind, like `song`. Repeatable.
    #[arg(long = "item")]
    pub(super) items: Vec<String>,
    /// This holder kind takes the check its row names, not one of its kind
    /// the seed picks. Repeatable.
    #[arg(long)]
    pub(super) named: Vec<String>,
    /// Only this check, like `KF Midos Top Left Chest`, on any seed: what
    /// a run failed on, tried again. Repeatable.
    #[arg(long = "check", conflicts_with_all = ["holders", "named"])]
    pub(super) checks: Vec<String>,
    /// Link in every round: what he has, or his age where either will do.
    /// The round's seed picks one when none is given.
    #[arg(long, value_enum)]
    pub(super) state: Option<zootr_live::sweep::gauntlet::state::State>,
    /// Tour only the places whose `MAP/SPOT` holds this, like a map's
    /// name, to see a hung load again, and load only the holders whose
    /// `MAP/HASH` does. Repeatable.
    #[arg(long = "place")]
    pub(super) places: Vec<String>,
    /// Stop at the first failure.
    #[arg(long)]
    pub(super) fail_fast: bool,
    /// When a `night` ends, like `08:00`: the next time the clock says so.
    #[arg(long, value_name = "TIME", required_if_eq("run", "night"))]
    pub(super) until: Option<Time>,
    /// The file that keeps what the nights have tried. Defaults to
    /// `history.json` beside the run's folder.
    #[arg(long, value_name = "FILE")]
    pub(super) history: Option<PathBuf>,
    /// Run a `night` on this game while no one wants it: step aside
    /// between cells whenever someone waits for it in the turn queue, then
    /// go on.
    #[arg(long = "yield", value_name = "GAME")]
    pub(super) yield_to: Option<String>,
    /// Loads deal only progressive items and ammo, the two kinds behind
    /// the Deku Tree's hung load.
    #[arg(long)]
    pub(super) quick: bool,
    /// Seconds of pure black, the triforce gone, that make a hang.
    #[arg(long, default_value_t = 2.0, value_parser = seconds)]
    pub(super) black_limit: f32,
    /// Seconds a load may take before it's a hang.
    #[arg(long, default_value_t = 45.0, value_parser = seconds)]
    pub(super) load_limit: f32,
    /// The first round's seed, to repeat a run.
    #[arg(long)]
    pub(super) seed: Option<u64>,
    /// The run's folder. Defaults to `gauntlet/<time>-<run>/` beside
    /// the app's live logs.
    #[arg(long)]
    pub(super) out: Option<PathBuf>,
    /// A save folder each start loads instead of a new file: on a
    /// target with no `{save}` line, a kept new file.
    #[arg(long)]
    pub(super) pristine: Option<PathBuf>,
    /// A photo pass's `photos.jsonl`, for the side each holder is used
    /// from first.
    #[arg(long, value_name = "FILE")]
    pub(super) sides: Option<PathBuf>,
}

/// A gauntlet run and where it's kept.
pub(super) struct Asked {
    pub(super) g: Gauntlet,
    pub(super) out: Option<PathBuf>,
    pub(super) pristine: Option<PathBuf>,
    pub(super) sides: Option<PathBuf>,
    /// When a night ends, `None` for any other run.
    pub(super) until: Option<Time>,
    pub(super) history: Option<PathBuf>,
    pub(super) yield_to: Option<String>,
}

impl GauntletArgs {
    /// The run these ask for.
    pub(super) fn asked(self) -> Asked {
        let g = Gauntlet {
            run: self.run,
            holders: self.holders,
            items: self.items,
            named: self.named,
            checks: self.checks,
            state: self.state,
            places: self.places,
            fail_fast: self.fail_fast,
            quick: self.quick,
            limits: Limits {
                black: Duration::from_secs_f32(self.black_limit),
                load: Duration::from_secs_f32(self.load_limit),
            },
            seed: self.seed,
            turn: None,
        };
        Asked {
            g,
            out: self.out,
            pristine: self.pristine,
            sides: self.sides,
            until: self.until,
            history: self.history,
            yield_to: self.yield_to,
        }
    }
}

/// The next time the clock says `time` after `now`.
pub(super) fn next(time: Time, now: &ZonedDateTime) -> anyhow::Result<ZonedDateTime> {
    let today = now.with().time(time).build()?;
    match today > *now {
        true => Ok(today),
        false => Ok(now.tomorrow()?.with().time(time).build()?),
    }
}

/// The longest limit: a day, far past any load and well within a
/// [`Duration`].
const MOST_SECONDS: f32 = 86_400.0;

/// A limit in seconds: above 0, up to [`MOST_SECONDS`].
fn seconds(arg: &str) -> Result<f32, String> {
    match arg.parse::<f32>() {
        Ok(s) if s > 0.0 && s <= MOST_SECONDS => Ok(s),
        _ => Err(format!(
            "{arg} isn't a number of seconds above 0, up to {MOST_SECONDS}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_night_ends_the_next_time_the_clock_says_so() {
        let now: ZonedDateTime = "2026-12-30T23:10[UTC]".parse().unwrap();
        let ends = |time: &str| next(time.parse().unwrap(), &now).unwrap().datetime();
        assert_eq!(ends("08:00"), "2026-12-31T08:00".parse().unwrap());
        assert_eq!(ends("23:30"), "2026-12-30T23:30".parse().unwrap());
    }

    #[test]
    fn a_limit_is_seconds_above_zero() {
        assert_eq!(seconds("2.5"), Ok(2.5));
        for bad in ["0", "-1", "inf", "NaN", "two", "1e30"] {
            assert!(seconds(bad).is_err(), "{bad}");
        }
    }
}
