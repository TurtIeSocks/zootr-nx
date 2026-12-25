//! The developer commands' arguments: the ones a released CLI leaves out.

use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use super::dev_args::{Dev, MemCommand};
use super::logic_args::LogicCommand;
use super::sweep_args::{GauntletArgs, SweepArgs};
use crate::cli::args::ModDir;
use zootr_game::vision::{Api, Effort};
use zootr_game::warp::Side;
use zootr_live::sweep::drills::Skill;
use zootr_services::asked::parsers::worded;

pub(super) use zootr_services::asked::Asked as NewGame;

#[derive(Subcommand)]
pub enum Command {
    /// Whose turn it is on the game. Naming `claude`, `maintainer` or
    /// `free` hands it over. With a queue in the config's `turn`: `join`
    /// the line, `wait` for a game, `free` it, `reserve` one, `maintainer`
    /// to play this machine's, `build` to run a heavy command as one of a
    /// machine's games, or `serve` the queue itself.
    #[command(hide = true)]
    Turn(TurnArgs),
    /// Start the game on a kept save or a new file and press A through the
    /// menus, returning once Link is in play. On Claude's turn only, when
    /// run from Claude's shell. Muted, 30 fps and off the cloud saves when
    /// the target's harness env says so.
    #[command(hide = true)]
    Boot {
        #[command(flatten)]
        start: StartArgs,
        /// Seconds to give up after: the first start prepares shaders.
        #[arg(long, default_value_t = 600)]
        limit: u64,
    },
    /// Quit the game on this session's slot: asked first, and its process
    /// ended when it stays up. On Claude's turn only, when run from
    /// Claude's shell.
    #[command(hide = true)]
    Quit {
        /// This Claude session's name, as it took the turn. Needed from
        /// Claude's shell.
        #[arg(long, default_value = "", env = zootr_services::turn::SESSION)]
        session: String,
    },
    /// What each chest's GetEventName does to the save, beyond the drop.
    ChestEvents,
    /// What an event does to the save: items, equipment, flags, scene
    /// changes, following sub-flows and transitions.
    Effects {
        /// Event name, as the game spells it.
        event: String,
    },
    /// Every cutscene: area, tier, what it changes, and what starts it.
    Cutscenes,
    /// Every flag a Presence gates on: how many actors it shows or hides,
    /// in which areas, and what the flag means.
    Flags,
    /// What one GameData flag is: its expression or the flows that set it.
    Flag {
        /// Flag name, as the game spells it.
        name: String,
    },
    /// The game's names, quest steps and checks as our code writes them.
    #[command(subcommand)]
    Api(super::api::ApiCommand),
    /// The flag map: GameData entries and the events that write, read and
    /// run them, built from the dump.
    Flagmap {
        /// One JSON object instead of lines.
        #[arg(long, global = true)]
        json: bool,
        #[command(subcommand)]
        query: super::flagmap::FlagmapQuery,
    },
    /// What logic reaches with every check holding its vanilla item, and
    /// with every item, plus each place's provable checks and obstacles.
    /// Takes a new game's settings, like `shuffle`.
    #[command(args_conflicts_with_subcommands = true)]
    Logic {
        #[command(subcommand)]
        edit: Option<LogicCommand>,
        #[command(flatten)]
        new_game: NewGame,
    },
    /// Print an event flow, one line per entry point and event.
    Flow {
        /// Flowchart name, as the game spells it.
        name: String,
        /// A mod folder, like an installed seed's: print its rewrite of the
        /// flow when it has one.
        #[arg(long = "mod")]
        mod_dir: Option<PathBuf>,
    },
    /// Quick questions about the game's data, for research.
    #[command(subcommand)]
    Probe(zootr_devtools::probe::Probe),
    /// Open this checkout's app out of sight and drive it, with no focus
    /// taken and the cursor left alone. Mac only.
    #[cfg(unix)]
    #[command(subcommand)]
    App(zootr_devtools::app::App),
    /// Round-trip every Banc file, GameData and the RESTBL through the
    /// format code and report anything that doesn't survive.
    Selftest,
    /// Make one placed actor drop a different item, written as a mod.
    SetDrop {
        /// Placement hash of the actor (from `census`).
        #[arg(long)]
        hash: u64,
        /// Actor to drop instead, by its full name.
        #[arg(long)]
        item: String,
        #[command(flatten)]
        new_game: NewGame,
        #[command(flatten)]
        out: ModDir,
    },
    /// Print GameData values as the running game changes them: through the
    /// picked target's bridge, or its process on macOS.
    Live {
        /// Only names containing this.
        #[arg(long)]
        grep: Option<String>,
        /// Keep printing values that change all the time, like Link's
        /// position. Muted by default.
        #[arg(long)]
        all: bool,
        /// Only values with a name or a label, not a bare hash.
        #[arg(long)]
        named: bool,
    },
    /// Which songs play in the game's audio dump (its target's harness
    /// lines turn audio on, muted, dumped to a file), window by window. Each SONG is
    /// a track's id (`audio list`), for its song, or a stream's name.
    Listen {
        dump: PathBuf,
        /// Each a track's id, a stream's name, or a `.bwav` file (a custom
        /// song's, from its cache).
        #[arg(required = true)]
        songs: Vec<String>,
        /// Where to start, in seconds into the dump.
        #[arg(long, default_value_t = 0.0)]
        from: f32,
        /// Where to stop, in seconds: the dump's end by default.
        #[arg(long)]
        to: Option<f32>,
        /// Each window's length, in seconds.
        #[arg(long, default_value_t = 3.0)]
        step: f32,
        /// The dump's channels: the runner writes eight.
        #[arg(long, default_value_t = 8)]
        channels: usize,
    },
    /// Give Link an item in the running game, by its actor name, with
    /// the game's own grant, run by our hook on Link's next update. A
    /// line's id (`Rando_Progressive_Hookshot`, from `items`) gives the
    /// level Link needs next, once per count. The menu shows it the next
    /// time it opens. Needs macOS or a target with a bridge.
    Give {
        actor: String,
        /// How many, for items with a count.
        #[arg(default_value_t = 1)]
        count: i32,
    },
    /// Take one of an item from Link in the running game, by its actor
    /// name, with the game's own take (its grant with `Num=-1`), run by our
    /// hook on Link's next update. Needs macOS or a target with a bridge.
    Take { actor: String },
    /// Click a cell of the dev panel's Items grid on the running game, by
    /// its label: a tier up, or down with `--down`, as the app's grid does
    /// under the installed seed's settings. Needs macOS or a target with a
    /// bridge.
    Click {
        cell: String,
        #[arg(long)]
        down: bool,
    },
    /// Write one GameData value into the running game. Needs macOS or a
    /// target with a bridge.
    Set {
        /// A GameData name or 0x hash.
        name: String,
        /// true/false, a number, or an Enum value's name. `?` only reads and
        /// lists the values it takes.
        value: String,
    },
    /// Read, search and write the running game's memory, for finding
    /// where the game keeps something. A game read directly only.
    #[command(subcommand)]
    Mem(MemCommand),
    /// Dev panel requests for the running game, run by our hook on Link's
    /// next update.
    #[command(subcommand)]
    Dev(Dev),
    /// Sweep every spot of new seeds, round after round,
    /// a vision model judging the spots that don't resolve by themselves.
    /// Results go to `<out>/results.jsonl`. Runs on the Mac too.
    #[command(
        hide = true,
        args_conflicts_with_subcommands = true,
        subcommand_negates_reqs = true
    )]
    Sweep(SweepArgs),
    /// Load every place and try every item kind at every holder kind, on
    /// seeds with every check kind shuffled, failing on a hung load (2 s of
    /// pure black, the triforce gone), a crash, a stall or a wrong item. No
    /// vision model. Writes `<out>/results.jsonl` and `<out>/report.md`,
    /// and exits 0 when all passed, 1 on any failure, 2 when the harness
    /// broke or a holder kind has no trigger yet.
    Gauntlet(GauntletArgs),
    /// Run the harness ladder's drills: small play tasks with a known
    /// answer, through the sweep's own code, on a seed that shuffles
    /// nothing. Rows go to `<out>/drills.jsonl`.
    #[command(
        hide = true,
        args_conflicts_with_subcommands = true,
        subcommand_negates_reqs = true
    )]
    Drill {
        #[command(subcommand)]
        report: Option<DrillReport>,
        /// The ladder's folder.
        #[arg(long, required = true)]
        out: Option<PathBuf>,
        /// Only this skill's drills.
        #[arg(long, value_enum)]
        skill: Option<Skill>,
        /// Only the drills whose name holds this.
        #[arg(long)]
        name: Option<String>,
        /// Run each drill this many times, to catch a flaky one.
        #[arg(long, default_value_t = 1)]
        repeat: usize,
        #[command(flatten)]
        judge: JudgeArgs,
    },
    /// Ask a vision model questions about the game's picture, all at once,
    /// and print the answers as one JSON object. A question is yes or no,
    /// or asks for words when it ends in `?:`. The frame comes from the
    /// target's game, through its bridge when it has one.
    #[command(hide = true)]
    Look {
        #[arg(required = true)]
        questions: Vec<String>,
        #[command(flatten)]
        vision: VisionArgs,
        /// Keep the frame in this folder, so it can be opened when an
        /// answer looks wrong.
        #[arg(long, value_name = "DIR")]
        keep: Option<PathBuf>,
        /// Ask about this saved frame (a sweep's shot) instead of the
        /// game's.
        #[arg(long, value_name = "PNG", conflicts_with = "keep")]
        frame: Option<PathBuf>,
    },
    /// Photograph each check as it stands, untouched, for the ledger:
    /// Link warps beside its holder (a gift's or shop's giver) on each
    /// side in turn until the vision model sees it. Writes `HASH.png` and
    /// a line in `photos.jsonl` per check to `--out`, skipping checks
    /// already there. On the running game, on Claude's turn.
    #[command(hide = true)]
    Photo {
        /// Only this area's checks, by its Banc folder (`ForestTemple`).
        #[arg(long, conflicts_with = "hash")]
        area: Option<String>,
        /// Only these checks, by placement hash.
        #[arg(long, num_args = 1..)]
        hash: Vec<u64>,
        /// The run's folder.
        #[arg(long, required_unless_present_any = ["list", "go"])]
        out: Option<PathBuf>,
        /// Take Link to the one `--hash` as the pass would shoot it (age,
        /// hour, prep), standing beside its holder, with no frame.
        #[arg(long, conflicts_with_all = ["here", "list", "area"])]
        go: bool,
        /// With `--go`: stand on this side of the holder (where Hob's best
        /// frame was).
        #[arg(long, requires = "go", value_parser = worded::<Side>())]
        side: Option<Side>,
        /// With `--side`: this many steps back.
        #[arg(long, requires = "side", default_value_t = 0)]
        step: u32,
        /// Take the game's current picture as the one `--hash`'s photo,
        /// shot by hand, into `--out`.
        #[arg(long, conflicts_with_all = ["list", "area"])]
        here: bool,
        /// Print each check's map, age and spot, a line each, without
        /// touching the game.
        #[arg(long)]
        list: bool,
        /// Swing the camera around Link before each shot, in ms of the
        /// right stick held left (negative: right), so he isn't in front
        /// of the holder.
        #[arg(long, default_value_t = 200, allow_hyphen_values = true)]
        orbit: i64,
        /// Raise the camera over Link, in ms of the right stick held down
        /// (negative: up).
        #[arg(long, default_value_t = 300, allow_hyphen_values = true)]
        raise: i64,
        /// The installed seed has the day-skulltulas setting: shoot every
        /// Gold Skulltula at noon.
        #[arg(long)]
        day_skulltulas: bool,
        #[command(flatten)]
        vision: VisionArgs,
    },
    /// Run a play script (a TOML file) on the game: its test start, its
    /// steps, a watch for stalls, and a report with screenshots beside the
    /// app's live logs. Exits nonzero when the run fails. Starts
    /// the game with the installed seed, never installing one.
    #[command(hide = true)]
    Play {
        script: PathBuf,
        /// Use the game already running. Without it a running game is
        /// refused, since it may be someone's session.
        #[arg(long, conflicts_with_all = ["save", "new"])]
        attach: bool,
        /// Seconds an event may play with nothing changing.
        #[arg(long, default_value_t = 15)]
        stall: u64,
        #[command(flatten)]
        start: StartArgs,
    },
}

/// The `zootr target` commands for the harness's games.
#[derive(Subcommand)]
pub enum TargetCommand {
    /// Add a harness target beside the app's picked one: the same game on
    /// folders of its own, where agents play and install. With `--mark`,
    /// make NAME, a target only agents use (a slot), a harness target.
    Harness {
        #[arg(long, value_name = "NAME")]
        mark: Option<String>,
    },
}

/// The `zootr ap` commands that keep the `znx` world and test with it.
#[derive(Subcommand)]
pub enum ApCommand {
    /// Write the world graph, pool, options, ids and golden answers the
    /// `znx` world loads, keeping the ids the last export gave out.
    Export {
        /// Defaults to the repo's `ap/znx/data`.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Print the AP contract's version (`AP_COMPAT`): an update under the
    /// same one carries an AP game in progress on.
    Compat {
        /// Save the contract this build keeps over its snapshot
        /// (`ap/testdata/compat.json`). Refuses a changed contract until
        /// `AP_COMPAT` goes up.
        #[arg(long)]
        write: bool,
    },
    /// A local room for tests: a two-slot multiworld from a preset, with
    /// the server's cheat console a command away.
    Room {
        #[command(subcommand)]
        cmd: super::ap::RoomCommand,
    },
    /// Time AP the same way every run (export, generate, open, the
    /// client's pass) and keep each metric as a row, flagging a slowdown.
    Bench(super::ap::Bench),
}

/// The `zootr save` commands for the saves `boot` starts on.
#[derive(Subcommand)]
pub enum SaveCommand {
    /// Keep a save folder in the library as NAME, for `boot --save NAME`.
    /// Replaces a kept save of the same name. Quit the game first when
    /// keeping the folder it plays in.
    Keep {
        name: String,
        /// Only this slot, kept as slot 0 so Continue loads it.
        #[arg(long)]
        slot: Option<u8>,
        /// The save folder: the picked target's when omitted, or a boot's
        /// run folder to keep what that run reached.
        #[arg(long, value_name = "DIR")]
        from: Option<PathBuf>,
        /// What the save is for.
        #[arg(long, default_value = "")]
        note: String,
    },
    /// The kept saves: name, map, age, when and why each was kept.
    Kept,
}

/// The vision model a command asks about frames.
#[derive(Args)]
pub struct VisionArgs {
    /// The vision model. Defaults to `claude-opus-5-5` on the Anthropic
    /// API.
    #[arg(long, env = "ZOOTR_VISION_MODEL")]
    pub model: Option<String>,
    /// Which shape the vision model's API speaks.
    #[arg(long, env = "ZOOTR_VISION_API", value_parser = worded::<Api>(), default_value = Api::Anthropic.word())]
    pub api: Api,
    /// The vision model's API, without `/v1/...`. Defaults to
    /// `https://api.anthropic.com` on the Anthropic API and is required on
    /// OpenAI's.
    #[arg(long, env = "ZOOTR_VISION_URL")]
    pub url: Option<String>,
    /// A file holding the API's key, kept out of the command line.
    #[arg(long, env = "ZOOTR_VISION_KEY_FILE")]
    pub key_file: Option<PathBuf>,
    /// How hard an Anthropic model thinks.
    #[arg(long, value_parser = worded::<Effort>())]
    pub effort: Option<Effort>,
}

impl VisionArgs {
    pub(super) fn vision(self) -> anyhow::Result<zootr_game::vision::Vision> {
        use anyhow::Context;
        let key_file =
            (self.key_file).context("--key-file or ZOOTR_VISION_KEY_FILE is required")?;
        zootr_game::vision::Vision::new(self.api, self.url, self.model, key_file, self.effort)
    }
}

#[derive(Args)]
pub struct JudgeArgs {
    /// Which shape the vision model's API speaks.
    #[arg(long, value_parser = worded::<Api>(), default_value = Api::Anthropic.word())]
    pub(super) judge_api: Api,
    /// The vision model's API, without `/v1/...`. Defaults to
    /// `https://api.anthropic.com` on the Anthropic API and is
    /// required on OpenAI's.
    #[arg(long)]
    pub(super) judge_url: Option<String>,
    /// A file holding the API's key, kept out of the command line.
    #[arg(long, required = true)]
    pub(super) judge_key_file: Option<PathBuf>,
    /// Defaults to `claude-opus-5-5` on the Anthropic API.
    #[arg(long)]
    pub(super) judge_model: Option<String>,
    /// How hard an Anthropic judge thinks.
    #[arg(long, value_parser = worded::<Effort>())]
    pub(super) judge_effort: Option<Effort>,
    /// The judge's playbook, a Markdown file sent with every look.
    #[arg(long, required = true)]
    pub(super) playbook: Option<PathBuf>,
    /// Where the judge's lessons grow. Defaults to `lessons.md` beside
    /// the playbook.
    #[arg(long)]
    pub(super) lessons: Option<PathBuf>,
    /// A save folder copied over the target's save folder before each
    /// start.
    #[arg(long)]
    pub(super) pristine: Option<PathBuf>,
}

/// `drill report`.
#[derive(Subcommand)]
pub enum DrillReport {
    /// The ladder's scoreboard: passes per skill and per drill, and how each
    /// failed run ended, with its last frame.
    Report {
        /// The ladder's folder.
        #[arg(long)]
        out: PathBuf,
    },
}

/// A step `zootr turn` takes.
#[derive(Clone, Copy, ValueEnum)]
pub enum Step {
    Claude,
    Maintainer,
    Free,
    Join,
    Wait,
    Reserve,
    Build,
    Serve,
}

impl Display for Step {
    /// The word the command line takes.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let value = self.to_possible_value().expect("no step is skipped");
        f.write_str(value.get_name())
    }
}

/// `zootr turn`'s step and who takes it.
#[derive(Args)]
pub struct TurnArgs {
    pub to: Option<Step>,
    /// Why, or what's being tested.
    #[arg(long, default_value = "")]
    pub note: String,
    /// The Claude session taking or handing over the turn, by a short
    /// name of its own. Needed to take a turn from Claude's shell.
    #[arg(long, default_value = "", env = zootr_services::turn::SESSION)]
    pub session: String,
    /// Hand over the maintainer's or another session's turn from
    /// Claude's shell anyway.
    #[arg(long)]
    pub force: bool,
    /// `join` ahead of the waiters who aren't: for a merge blocker or a
    /// bug the maintainer reported.
    #[arg(long)]
    pub urgent: bool,
    /// `join` for a game of every machine at once: granted together
    /// once one of each is free, never one alone.
    #[arg(long)]
    pub both: bool,
    /// The game `reserve` keeps, or the one game `join` waits for. A
    /// machine's name (`other`) takes any of its slots (`other-2`).
    #[arg(long, default_value = "")]
    pub on: String,
    /// `join` with the hook patch this session has installed (its
    /// `exefs/zootr.pchtxt`): a free game already baked with it is
    /// granted first. Never waited for.
    #[arg(long)]
    pub patch: Option<std::path::PathBuf>,
    /// `build`'s command, after `--`: run once the machine named with
    /// `--on` has room, counting as one of its games while it runs.
    #[arg(last = true)]
    pub run: Vec<String>,
}

#[derive(clap::Args)]
pub struct StartArgs {
    /// Continue a kept save (`zootr save kept`). The game plays a copy, so
    /// the kept one never changes.
    #[arg(long, value_name = "NAME", conflicts_with = "new")]
    pub(super) save: Option<String>,
    /// A new file on the installed seed.
    #[arg(long)]
    pub(super) new: bool,
    /// This Claude session's name, as it took the turn. Needed from
    /// Claude's shell.
    #[arg(long, default_value = "", env = zootr_services::turn::SESSION)]
    pub(super) session: String,
    /// Keep the Market Potion Shop's bottle tutorial, for a test of its
    /// gift. Otherwise it's marked done once Link is in play: begun and not
    /// ended, it shuts Link in the shop until he catches a bug.
    #[arg(long)]
    pub(super) bottle_tutorial: bool,
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::args::Cli;

    #[test]
    fn photo_goes_or_shoots_by_hand_but_not_both() {
        let parse = |line: &str| Cli::try_parse_from(line.split(' '));
        assert!(parse("zootr photo --hash 1 --go --side left --step 1").is_ok());
        assert!(parse("zootr photo --hash 1 --here --out x").is_ok());
        assert!(parse("zootr photo --hash 1 --go --here --out x").is_err());
        assert!(parse("zootr photo --hash 1 --side left --out x").is_err());
        assert!(parse("zootr photo --hash 1 --here").is_err());
    }
}
