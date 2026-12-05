//! `start`'s steps, from the queue to Link in play, each kept once done,
//! and the clock that starts with play.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::json;
use zootr_live::nav::bounds::Where;

use zootr::progress::Stopper;
use zootr_live::play::boot::Unbooted;

use crate::boxes::Boxes;
use crate::check::Checked;
use crate::end::End;
use crate::frame::{Frame, Play, Run, completed};
use crate::log::Log;
use crate::said::{Link, Said};
use crate::shots::{Files, Shots};
use crate::world::{Seeded, Times, World};

/// How far a run has got: the step in flight, or the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Step {
    #[default]
    Read,
    Queue,
    Seed,
    Bake,
    Boot,
    Setup,
    Play,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Step::Read => "reading the start",
            Step::Queue => "waiting in line for a slot",
            Step::Seed => "building and installing the seed",
            Step::Bake => "building the game",
            Step::Boot => "booting the game",
            Step::Setup => "applying the setup",
            Step::Play => "reading where Link stands",
        })
    }
}

/// What the run has done, outside the line, so an end reads it whatever
/// holds the line.
#[derive(Default)]
pub(crate) struct Record {
    pub step: Step,
    pub(crate) checked: Option<Arc<Checked>>,
    /// The call in flight was cancelled: it stops once its step ends.
    pub given_up: bool,
    /// The run is ending: no step starts from now on, a boot after a
    /// bake included.
    pub stopping: bool,
    pub joined: bool,
    pub game: Option<String>,
    /// The first game the run kept: the process plays it from then on.
    named: Option<String>,
    /// Dropped, the hold is renewed no more.
    pub keeper: Option<std::sync::mpsc::Sender<()>>,
    /// Stops the seed's build before it installs, while it runs.
    pub seeding: Option<Stopper>,
    /// Since when no start has run.
    idle: Option<Instant>,
    pub(crate) seed: Option<Seeded>,
    /// This run launched a game, which is its own to quit.
    pub booted: bool,
    /// The process serving it, read once its socket had one.
    pub process: Option<u32>,
    setup: Vec<String>,
    /// `start`'s answer once Link is in play.
    answer: Option<Said>,
}

/// The run: its world, what it has done, and the frame its calls run in.
pub struct Runner {
    pub(crate) world: Arc<dyn World>,
    pub(crate) frame: Arc<Frame>,
    pub(crate) times: Times,
    sense: Duration,
    record: Mutex<Record>,
    pub(crate) boxes: Boxes,
    pub(crate) shots: Shots,
    pub(crate) log: Log,
    /// Whether the run has ended. Held while it ends.
    pub(crate) ended: Mutex<bool>,
    /// Held while a cancel leaves the line, so an end waits for it.
    pub(crate) leaving: Mutex<()>,
}

/// A step done, or the answer it gave up with.
type Stepped = Result<(), Box<Said>>;

impl Runner {
    pub fn new(
        world: Arc<dyn World>,
        frame: Arc<Frame>,
        times: Times,
        sense: Duration,
        files: Files,
    ) -> Self {
        Self {
            world,
            frame,
            times,
            sense,
            record: Mutex::default(),
            boxes: Boxes::new(times.minute),
            shots: Shots::new(files),
            log: Log::new(),
            ended: Mutex::new(false),
            leaving: Mutex::default(),
        }
    }

    pub(crate) fn record(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ends the run once it has held its slot short of play, with no
    /// start running, for [`Times::past`].
    fn idle(&self) {
        let look = (self.times.past / 10).clamp(Duration::from_millis(10), Duration::from_secs(1));
        loop {
            std::thread::sleep(look);
            let since = {
                let record = self.record();
                if record.stopping || record.answer.is_some() {
                    return;
                }
                record.idle
            };
            if since.is_some_and(|since| since.elapsed() >= self.times.past) {
                let _ = self.end(End::Idle, false);
                return;
            }
        }
    }

    /// A start was asked for: what a cancel gave up is wanted again. Before
    /// its work waits for the line, so a cancel after it isn't lost.
    pub fn asked(&self) {
        self.record().given_up = false;
    }

    /// `start NAME`, from the first step not done, on the line.
    pub fn start(self: &Arc<Self>, name: &str, line: &mut Option<Run>) -> Said {
        self.record().idle = None;
        let said = self.starting(name, line);
        self.record().idle = Some(Instant::now());
        said
    }

    fn starting(self: &Arc<Self>, name: &str, line: &mut Option<Run>) -> Said {
        let checked = self.record().checked.clone();
        if let Some(checked) = checked
            && checked.name != name
        {
            let why = format!("this run is {}'s: one server runs one start", checked.name);
            return Said::refused("another start", why);
        }
        loop {
            let step = {
                let record = self.record();
                // A bake is the boot's first part: the boot runs on after it.
                // Once the run ends, what a step did is dropped: the end says why.
                if record.stopping {
                    return self.frame.over().unwrap_or_else(|| cancelled(record.step));
                }
                if record.given_up && record.step != Step::Boot {
                    return cancelled(record.step);
                }
                record.step
            };
            let done = crate::timings::part(step, || match step {
                Step::Read => self.read(name),
                Step::Queue => self.queue(),
                Step::Seed => self.seed(),
                Step::Bake => self.bake(),
                Step::Boot => self.boot(line),
                Step::Setup => self.setup(),
                Step::Play => Err(self.playing(line).into()),
            });
            if let Err(said) = done {
                return *said;
            }
        }
    }

    /// Move on to `next` once `step` is done.
    fn next(&self, next: Step) {
        self.record().step = next;
    }

    fn checked(&self) -> Arc<Checked> {
        self.record().checked.clone().expect("read before")
    }

    fn read(&self, name: &str) -> Stepped {
        if let Some(why) = self.world.refuses() {
            return Err(Said::refused("off Linux", why).into());
        }
        let checked = self.world.read(name);
        let checked = checked.map_err(|e| Said::refused("bad start", format!("{e:#}")))?;
        let mut record = self.record();
        record.checked = Some(Arc::new(checked));
        record.step = Step::Queue;
        Ok(())
    }

    /// Join the line, wait for a slot, and hold it: done only once the
    /// game is named, its hold kept, its loss watched and the slot found
    /// empty.
    fn queue(self: &Arc<Self>) -> Stepped {
        if !self.record().joined {
            let note = self.checked().note.clone();
            let named = self.record().named.clone();
            let joined = self.world.join(&note, named.as_deref());
            let mut record = self.record();
            joined.map_err(|e| failed("joining the line", e))?;
            record.joined = true;
            // A cancel or an end that came while joining found nothing to leave.
            if record.given_up {
                record.joined = false;
                drop(record);
                return Err(self.leave().into());
            }
        }
        let granted = self.world.wait();
        let game = {
            let mut record = self.record();
            if record.given_up {
                // The leaving was done by whoever left first.
                let ours = std::mem::take(&mut record.joined);
                drop(record);
                return Err(match ours {
                    true => self.leave(),
                    false => cancelled(Step::Queue),
                }
                .into());
            }
            match granted {
                Ok(game) => {
                    record.game = Some(game.clone());
                    game
                }
                Err(e) => {
                    drop(record);
                    return Err(self.ungranted(failed("waiting for a slot", e)));
                }
            }
        };
        self.record().named.get_or_insert_with(|| game.clone());
        let kept = match self.world.keep(&game) {
            Ok(kept) => kept,
            Err(e) => return Err(self.ungranted(failed("holding the slot", e))),
        };
        {
            let mut record = self.record();
            // An end under way gave the turn back: the hold dropped here is never renewed.
            if record.stopping {
                return Err(self
                    .frame
                    .over()
                    .unwrap_or_else(|| cancelled(Step::Queue))
                    .into());
            }
            record.keeper = Some(kept.stop);
        }
        let (runner, lost) = (self.clone(), kept.lost);
        std::thread::spawn(move || {
            // Closed with nothing once the keeper stops.
            if lost.recv().is_ok() {
                let _ = runner.end(End::Lost, false);
            }
        });
        match self.world.input().map(|input| input.running()) {
            Ok(false) => {
                self.next(Step::Seed);
                let runner = self.clone();
                std::thread::spawn(move || runner.idle());
                Ok(())
            }
            Ok(true) => Err(self.game_up()),
            Err(e) => Err(self.ungranted(failed(&format!("reaching slot {game}"), e))),
        }
    }

    /// A grant that couldn't be made whole: its hold no longer renewed and
    /// its turn freed, so the next start joins again.
    fn ungranted(&self, said: Said) -> Box<Said> {
        {
            let mut record = self.record();
            (record.keeper, record.game, record.joined) = (None, None, false);
        }
        let freed = match self.world.free() {
            Ok(()) => "the turn is free: call start to join the line again".to_owned(),
            Err(e) => format!("freeing the turn failed: {e:#}"),
        };
        let why = format!("{}; {freed}", said.why);
        Box::new(Said { why, ..said })
    }

    /// Leave the line, and say how that went.
    fn leave(&self) -> Said {
        match self.world.free() {
            Ok(()) => Said::gave_up("cancelled", "left the line"),
            Err(e) => Said::gave_up("cancelled", format!("leaving the line failed: {e:#}")),
        }
    }

    /// The run ended, as the granted slot has a game up this run didn't
    /// launch: its turn freed, the game untouched.
    fn game_up(&self) -> Box<Said> {
        let game = self.record().game.clone().unwrap_or_default();
        let ended = self.end(End::GameUp(game.clone()), true);
        let turn = ended.map_or_else(|said| said.why, |finished| finished.to_string());
        let why = format!(
            "slot {game} already has a game up, and this run didn't boot it, so it \
             wasn't touched: {turn}"
        );
        Said::gave_up("a game is up", why).into()
    }

    fn seed(&self) -> Stepped {
        let stopper = |stopper: Stopper| {
            let mut record = self.record();
            if record.stopping {
                stopper.stop();
            }
            record.seeding = Some(stopper);
        };
        let seed = self.world.seed(&self.checked(), &stopper);
        self.record().seeding = None;
        let seed = seed.map_err(|e| Said::gave_up("failed", format!("the seed: {e:#}")))?;
        let mut record = self.record();
        record.seed = Some(seed);
        record.step = Step::Bake;
        Ok(())
    }

    fn bake(&self) -> Stepped {
        let baked = self.world.bake();
        baked.map_err(|e| Said::gave_up("failed", format!("building the game: {e:#}")))?;
        self.next(Step::Boot);
        Ok(())
    }

    fn boot(&self, line: &mut Option<Run>) -> Stepped {
        let failed = |e: anyhow::Error| Said::gave_up("failed", format!("booting: {e:#}"));
        let mut input = self.world.input().map_err(failed)?;
        if input.running() {
            // Only a game this run launched, its process still serving it, is quit.
            // The record is free while the quit runs: an end reads it.
            let process = self.record().process;
            if let Some(process) = process {
                input.quit_known(process).map_err(failed)?;
            }
            if input.running() {
                return Err(self.game_up());
            }
        }
        {
            let mut record = self.record();
            if record.stopping {
                return Err(cancelled(Step::Boot).into());
            }
            (record.booted, record.process) = (false, None);
        }
        let save = self.checked().save.clone();
        let launched = |process| {
            let mut record = self.record();
            (record.booted, record.process) = (true, process);
        };
        match self.world.boot(&mut input, save.as_deref()) {
            Ok(process) => launched(process),
            Err(Unbooted::Refused(_)) if input.running() => return Err(self.game_up()),
            Err(Unbooted::Refused(e)) => return Err(failed(e).into()),
            Err(Unbooted::Failed { error, process }) => {
                launched(process);
                return Err(failed(error).into());
            }
        }
        *line = Some(self.frame.run(self.world.reach().map_err(failed)?));
        self.next(Step::Setup);
        Ok(())
    }

    fn setup(&self) -> Stepped {
        let done = self.world.setup(&self.checked());
        let done = done.map_err(|e| Said::gave_up("failed", format!("the setup: {e:#}")))?;
        let mut record = self.record();
        record.setup = done;
        record.step = Step::Play;
        Ok(())
    }

    /// `start`'s answer once Link is in play. The first starts the clock.
    fn playing(self: &Arc<Self>, line: &mut Option<Run>) -> Said {
        let answer = self.record().answer.clone();
        if let Some(answer) = answer {
            return self.boxes.opened(answer);
        }
        let Some(run) = line.as_mut() else {
            self.next(Step::Boot);
            return Said::gave_up("failed", "the game's connection is gone: call start again");
        };
        let tried = || "tried start's read of where Link stands".to_owned();
        let read = |game: &mut dyn Play| {
            let placed = game.placed()?;
            Ok(completed(game, self.answer(&placed)))
        };
        let answer = match run.within(self.sense, tried, read) {
            Ok(answer) => answer,
            Err(said) => return *said,
        };
        self.record().answer = Some(answer.clone());
        let checked = self.checked();
        (self.boxes).begin(self.world.now(), checked.minutes, &checked.questions);
        let runner = self.clone();
        let stop = self.times.minute * checked.minutes + self.times.past;
        std::thread::spawn(move || {
            std::thread::sleep(stop);
            let _ = runner.end(End::HardStop, false);
        });
        self.boxes.opened(answer)
    }

    fn answer(&self, placed: &Where) -> Said {
        let checked = self.checked();
        let record = self.record();
        let game = record.game.clone().unwrap_or_default();
        let evidence = json!({
            "start": checked.name,
            "slot": game,
            // Text: a client reads a JSON number past 2^53 rounded.
            "seed": record.seed.as_ref().map(|s| s.number.to_string()),
            "warnings": record.seed.as_ref().map(|s| &s.warnings),
            "setup": record.setup,
            "questions": checked.questions,
            "box": checked.minutes,
            "card": crate::server::CARD,
        });
        let why = format!(
            "{}: Link is in play on {}, on slot {game}",
            checked.name, placed.map
        );
        Said {
            evidence: Some(evidence),
            link: Some(Link::placed(placed)),
            ..Said::done("in play", why)
        }
    }

    /// Give up the call in flight: it stops once its step ends. Whether
    /// it was in line, not yet granted, which the caller must leave.
    pub(crate) fn give_up(&self) -> bool {
        let mut record = self.record();
        record.given_up = true;
        let in_line = record.step == Step::Queue && record.joined && record.game.is_none();
        // The next start joins again.
        record.joined &= !in_line;
        in_line
    }

    /// `start`'s answer to a cancel: the line left, if it was in it.
    pub fn left(&self) -> Said {
        // A stop: the end leaves the line, and says why.
        if let Some(over) = self.frame.over() {
            return over;
        }
        let _leaving = self.leaving.lock().unwrap_or_else(|e| e.into_inner());
        match self.give_up() {
            true => self.leave(),
            false => cancelled(self.record().step),
        }
    }

    /// What `start` is doing, for a progress note.
    pub fn note(&self) -> String {
        let step = self.record().step;
        match step {
            Step::Queue => match self.world.place() {
                Ok(Some(place)) => format!("number {place} in line for a slot"),
                _ => step.to_string(),
            },
            Step::Seed | Step::Boot => {
                let game = self.record().game.clone().unwrap_or_default();
                format!("{step} on slot {game}")
            }
            _ => step.to_string(),
        }
    }

    /// `said` with the clock, once it runs.
    pub fn clocked(&self, said: Said) -> Said {
        let clock = self.boxes.clock(self.world.now());
        Said { clock, ..said }
    }
}

/// A step that failed with `e` while doing `what`.
fn failed(what: &str, e: anyhow::Error) -> Said {
    Said::gave_up("failed", format!("{what}: {e:#}"))
}

/// `start`'s answer when cancelled while at `step`.
fn cancelled(step: Step) -> Said {
    let why = match step {
        Step::Queue => "the slot was granted: call start again to go on".to_owned(),
        Step::Bake => {
            "the boot goes on to its end and is kept: call start again to go on".to_owned()
        }
        Step::Read => "the start wasn't read".to_owned(),
        step => format!("{step} goes on to its end and is kept: call start again to go on"),
    };
    Said::gave_up("cancelled", why)
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use serde_json::{Value, json};
    use tokio::sync::oneshot;

    use super::*;
    use crate::fake::{Act, Fakes};
    use crate::fake_world::{FakeWorld, QUICK, SLOT, call, client, served};

    const SENSE: Duration = Duration::from_secs(10);

    fn named(name: &str) -> Value {
        json!({ "name": name })
    }

    #[tokio::test]
    async fn start_takes_its_steps_in_order_and_answers_once_link_is_in_play() {
        let (server, world) = served(SENSE, QUICK);
        let (client, ..) = client(server, pending()).await;
        let before = call(&client, "state", json!({})).await;
        assert!(before.get("clock").is_none(), "{before}");
        let started = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", named("fake-run")).await }
        });
        world.seen("wait").await;
        world.grant();
        let said = started.await.unwrap();
        let order = [
            "read",
            "join",
            "wait",
            "keep FakeSlot",
            "input",
            "seed",
            "bake",
            "input",
            "boot",
            "setup",
        ];
        assert_eq!(world.log(), order);
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("done"), &json!("in play"))
        );
        let link = json!({ "map": "FakeHill_Child", "at": "1.0,2.0,3.0", "age": "child", "hearts": 3.0, "zr": "FakeSling" });
        assert_eq!(said["link"], link);
        assert_eq!(said["open"], false);
        let evidence = &said["evidence"];
        assert_eq!(evidence["slot"], SLOT);
        assert_eq!(evidence["box"], 1);
        assert_eq!(evidence["questions"][0]["minutes"], 5);
        assert_eq!(evidence["questions"][0]["guide"], "fake guide, lines 1-2");
        assert_eq!(said["clock"], json!({ "run": 0, "question": 0 }));
        let after = call(&client, "state", json!({})).await;
        assert_eq!(after["clock"], json!({ "run": 0, "question": 0 }));
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn start_again_in_play_answers_the_same_and_repeats_no_step() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        let first = call(&client, "start", named("fake-run")).await;
        let log = world.log();
        let reached = world
            .fakes
            .reached
            .load(std::sync::atomic::Ordering::SeqCst);
        let again = call(&client, "start", named("fake-run")).await;
        assert_eq!(first, again);
        assert_eq!(world.log(), log);
        let now = world
            .fakes
            .reached
            .load(std::sync::atomic::Ordering::SeqCst);
        assert_eq!(now, reached, "the game wasn't read again");
        let other = call(&client, "start", named("fake-other")).await;
        assert_eq!(other["kind"], "refused", "{other}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn after_a_boot_that_failed_start_boots_again_with_no_second_join_or_seed() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.failing(1);
        let (client, ..) = client(server, pending()).await;
        let failed = call(&client, "start", named("fake-run")).await;
        assert_eq!(failed["kind"], "gave up", "{failed}");
        assert!(
            failed["why"].as_str().unwrap().contains("quit before play"),
            "{failed}"
        );
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let order = [
            "read",
            "join",
            "wait",
            "keep FakeSlot",
            "input",
            "seed",
            "bake",
            "input",
            "boot",
            "input",
            "boot",
            "setup",
        ];
        assert_eq!(world.log(), order);
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_slot_with_a_game_up_gives_up_frees_the_turn_names_the_slot_and_quits_nothing() {
        let (server, world) = served(SENSE, QUICK);
        world.up();
        world.grant();
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("a game is up"))
        );
        let why = said["why"].as_str().unwrap();
        assert!(
            why.contains(SLOT) && why.contains("the turn is free"),
            "{said}"
        );
        assert_eq!(
            world.log(),
            ["read", "join", "wait", "keep FakeSlot", "input", "free"]
        );
        assert!(world.is_up(), "the game that was up stays up");
        let again = call(&client, "start", named("fake-run")).await;
        assert_eq!(again["kind"], "refused", "{again}");
        client.cancel().await.unwrap();
        assert!(!world.log().iter().any(|s| s.starts_with("quit")));
    }

    #[tokio::test]
    async fn a_game_up_after_the_grant_and_before_the_boot_is_never_quit() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.hold("bake");
        let (client, ..) = client(server, pending()).await;
        let started = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", named("fake-run")).await }
        });
        world.seen("bake").await;
        world.up();
        world.release("bake");
        let said = started.await.unwrap();
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("a game is up"))
        );
        let again = call(&client, "start", named("fake-run")).await;
        assert_eq!(again["kind"], "refused", "{again}");
        client.cancel().await.unwrap();
        assert!(world.is_up(), "the other game stays up");
        assert!(
            !world.log().iter().any(|s| s.starts_with("quit")),
            "{:?}",
            world.log()
        );
        assert_eq!(world.log().iter().filter(|s| *s == "free").count(), 1);
    }

    #[tokio::test]
    async fn a_seed_installed_but_not_recorded_is_said_in_the_evidence_not_failed() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.unrecorded();
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let warnings = &said["evidence"]["warnings"];
        assert_eq!(
            warnings,
            &json!(["not in the history: the fake history is full"])
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn finish_and_state_before_any_start_say_the_same() {
        let (server, _) = served(SENSE, QUICK);
        let (client, ..) = client(server, pending()).await;
        let finish = call(&client, "finish", json!({})).await;
        let state = call(&client, "state", json!({})).await;
        assert_eq!(finish["outcome"], "no run", "{finish}");
        assert_eq!(
            (&finish["outcome"], &finish["why"]),
            (&state["outcome"], &state["why"])
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn the_clock_starts_once_link_is_in_play_not_at_the_join() {
        let (server, world) = served(SENSE, QUICK);
        let (client, ..) = client(server, pending()).await;
        let started = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", named("fake-run")).await }
        });
        world.seen("wait").await;
        world.pass(QUICK.minute * 5);
        world.grant();
        let said = started.await.unwrap();
        assert_eq!(said["kind"], "done", "{said}");
        assert_eq!(said["clock"], json!({ "run": 0, "question": 0 }), "{said}");
        world.pass(QUICK.minute * 2);
        let later = call(&client, "state", json!({})).await;
        assert_eq!(
            later["clock"],
            json!({ "run": 2, "question": 2 }),
            "{later}"
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_start_with_no_progress_token_answers() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        let (reader, writer) = tokio::io::split(theirs);
        let _serving = tokio::spawn(crate::serve(server, reader, writer, pending(), drop));
        let (read, mut write) = tokio::io::split(ours);
        let info = json!({ "name": "fake-client", "version": "0" });
        let begin =
            json!({ "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": info });
        let start = json!({ "name": "start", "arguments": named("fake-run") });
        let sent = [
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": begin }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": start }),
        ];
        for message in sent {
            write
                .write_all(format!("{message}\n").as_bytes())
                .await
                .unwrap();
        }
        let mut lines = BufReader::new(read).lines();
        let answer = loop {
            let line = tokio::time::timeout(SENSE, lines.next_line()).await;
            let line = line.expect("an answer within the sense").unwrap().unwrap();
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == 2 {
                break message;
            }
        };
        assert_eq!(
            answer["result"]["structuredContent"]["kind"], "done",
            "{answer}"
        );
    }

    #[tokio::test]
    async fn a_start_behind_a_verb_that_never_returns_waits_and_an_end_lets_both_go() {
        let (server, world) = served(Duration::from_secs(600), QUICK);
        world.grant();
        let (run, fakes) = Fakes::run([Act::Waits]);
        server.hold(run).await;
        let (client, ..) = client(server.clone(), pending()).await;
        let state = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "state", json!({})).await }
        });
        fakes.entered().await;
        let start = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", named("fake-run")).await }
        });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!start.is_finished() && !state.is_finished());
        assert!(
            world.log().is_empty(),
            "start began before its turn: {:?}",
            world.log()
        );
        let ended = tokio::time::timeout(SENSE, server.end(crate::Ended::Closed)).await;
        ended.expect("the end waited").unwrap();
        let said = tokio::time::timeout(SENSE, start).await.unwrap().unwrap();
        assert_eq!(said["outcome"], "stopped", "{said}");
        assert!(world.log().is_empty(), "{:?}", world.log());
        let read = tokio::time::timeout(SENSE, state).await;
        read.expect("the stuck verb was let go").unwrap();
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_hold_that_cant_be_kept_frees_the_turn_and_the_next_start_joins_again_for_its_slot() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.failing_keep(true);
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("failed"))
        );
        assert!(
            said["why"]
                .as_str()
                .unwrap()
                .contains("call start to join the line again"),
            "{said}"
        );
        world.failing_keep(false);
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let log = world.log();
        let joins = log.iter().filter(|s| *s == "join").count();
        assert_eq!(joins, 2, "{log:?}");
        // The process plays the game it first kept: it rejoins for that one.
        let rejoined = ["free", "join on FakeSlot", "join", "wait", "keep FakeSlot"];
        assert_eq!(log[..4], ["read", "join", "wait", "keep FakeSlot"]);
        assert_eq!(log[4..9], rejoined, "{log:?}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_bad_start_is_refused_with_why_and_nothing_is_joined() {
        let (server, world) = served(SENSE, QUICK);
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-bad")).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("bad start"))
        );
        assert!(
            said["why"]
                .as_str()
                .unwrap()
                .contains("FakeItem isn't an item"),
            "{said}"
        );
        client.cancel().await.unwrap();
        assert_eq!(world.log(), ["read"]);
    }

    #[tokio::test]
    async fn in_line_start_sends_notes_and_a_cancel_leaves_the_line() {
        let (server, world) = served(SENSE, QUICK);
        let (client, mut notes, _) = client(server, pending()).await;
        let options = rmcp::service::PeerRequestOptions::no_options();
        let request = crate::fake_world::request("start", named("fake-run"));
        let handle = client
            .send_cancellable_request(request, options)
            .await
            .unwrap();
        for _ in 0..2 {
            let note = tokio::time::timeout(SENSE, notes.recv())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(note, "number 1 in line for a slot");
        }
        handle.cancel(None).await.unwrap();
        world.seen("free").await;
        // Left, so the next start joins again and goes on.
        world.grant();
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let joins = world.log().iter().filter(|s| *s == "join").count();
        assert_eq!(joins, 2, "{:?}", world.log());
        client.cancel().await.unwrap();
    }

    /// `start` on `runner`'s frame, cancelled when `cancel` fires.
    fn start(runner: &Arc<Runner>, cancel: oneshot::Receiver<()>) -> tokio::task::JoinHandle<Said> {
        let runner = runner.clone();
        runner.asked();
        tokio::spawn(async move {
            let cancelled = async {
                let _ = cancel.await;
            };
            let work = {
                let runner = runner.clone();
                move |line: &mut Option<Run>| runner.start("fake-run", line)
            };
            let frame = runner.frame.clone();
            let left = move || runner.left();
            frame.alone("start", cancelled, pending(), work, left).await
        })
    }

    fn runner(world: &FakeWorld) -> Arc<Runner> {
        let frame = Arc::new(Frame::default());
        let files = world.files();
        Arc::new(Runner::new(
            Arc::new(world.clone()),
            frame,
            QUICK,
            SENSE,
            files,
        ))
    }

    #[tokio::test]
    async fn a_world_that_refuses_runs_refuses_start_before_it_joins() {
        let (server, world) = served(SENSE, QUICK);
        world.refusing("FakeWorld runs nothing here");
        let (client, ..) = client(server, pending()).await;
        let said = tokio::time::timeout(SENSE, call(&client, "start", named("fake-run"))).await;
        let said = said.expect("refused at once, not in line");
        assert_eq!(
            (&said["kind"], &said["outcome"], &said["why"]),
            (
                &json!("refused"),
                &json!("off Linux"),
                &json!("FakeWorld runs nothing here")
            )
        );
        assert_eq!(world.log(), Vec::<String>::new());
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_cancel_while_in_line_answers_that_it_left() {
        let world = FakeWorld::new();
        let runner = runner(&world);
        let (cancel, cancelled) = oneshot::channel();
        let started = start(&runner, cancelled);
        world.seen("wait").await;
        cancel.send(()).unwrap();
        let said = started.await.unwrap();
        assert_eq!(said.to_string(), "gave up: cancelled, left the line");
        world.seen("free").await;
    }

    #[tokio::test]
    async fn a_cancel_during_a_bake_answers_at_once_and_the_boot_still_ends() {
        let world = FakeWorld::new();
        world.grant();
        world.hold("bake");
        let runner = runner(&world);
        let (cancel, cancelled) = oneshot::channel();
        let started = start(&runner, cancelled);
        world.seen("bake").await;
        cancel.send(()).unwrap();
        let said = tokio::time::timeout(Duration::from_secs(2), started).await;
        let said = said.expect("answered at once").unwrap();
        assert_eq!(said.outcome, "cancelled");
        assert!(said.why.contains("the boot goes on"), "{said}");
        world.release("bake");
        world.seen("boot").await;
        // The boot is kept: the next start goes on from the setup.
        let (_keep, never) = oneshot::channel();
        let said = start(&runner, never).await.unwrap();
        assert_eq!(said.outcome, "in play", "{said}");
        let boots = world.log().iter().filter(|s| *s == "boot").count();
        assert_eq!(boots, 1, "{:?}", world.log());
        assert!(world.is_up());
    }
}
