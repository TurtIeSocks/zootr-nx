//! `start`'s steps, from the queue to Link in play, each kept once done,
//! and the clock that starts with play.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::json;
use zootr_derive::nav::bounds::Where;

use zootr_game::progress::Stopper;

use crate::boxes::Boxes;
use crate::check::Checked;
use crate::end::End;
use crate::frame::{Frame, Play, Run, completed};
use crate::log::Log;
use crate::said::{Link, Said};
use crate::shots::{Files, Shots};
use crate::world::{Seeded, Times, World};

mod steps;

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
    pub(crate) named: Option<String>,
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

impl Record {
    /// `start`'s answer when cancelled now.
    fn cancelled(&self) -> Said {
        let why = match self.step {
            Step::Queue if self.game.is_some() => {
                "the slot was granted: call start again to go on".to_owned()
            }
            Step::Queue => "the place in line isn't kept: call start again to join it".to_owned(),
            Step::Bake => {
                "the boot goes on to its end and is kept: call start again to go on".to_owned()
            }
            Step::Read => "the start wasn't read".to_owned(),
            step => format!("{step} goes on to its end and is kept: call start again to go on"),
        };
        Said::gave_up("cancelled", why)
    }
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
            let why = format!(
                "this run is {}'s: one server runs one start; your run never began: don't call \
                 finish; stop and report this refusal",
                checked.name
            );
            return Said::refused("another start", why);
        }
        loop {
            let step = {
                let record = self.record();
                // A bake is the boot's first part: the boot runs on after it.
                // Once the run ends, what a step did is dropped: the end says why.
                if record.stopping {
                    return self.frame.over().unwrap_or_else(|| record.cancelled());
                }
                if record.given_up && record.step != Step::Boot {
                    return record.cancelled();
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
                self.boots_again(step);
                return *said;
            }
        }
    }

    /// Back to the boot when `step`, which stopped short of play, stopped
    /// because the game quit: nothing after the boot can end without one.
    fn boots_again(&self, step: Step) {
        let booted = matches!(step, Step::Setup | Step::Play);
        if booted
            && self.record().answer.is_none()
            && self.world.input().is_ok_and(|input| !input.running())
        {
            self.next(Step::Boot);
        }
    }

    /// Move on to `next` once `step` is done.
    fn next(&self, next: Step) {
        self.record().step = next;
    }

    fn checked(&self) -> Arc<Checked> {
        self.record().checked.clone().expect("read before")
    }

    /// `start`'s answer once Link is in play. The first starts the clock.
    fn playing(self: &Arc<Self>, line: &mut Option<Run>) -> Said {
        let answer = self.record().answer.clone();
        if let Some(answer) = answer {
            // In play as it was then: a game that quit since says so here,
            // not "in play" (2026-12-22).
            let tried = || "tried start's look at the game".to_owned();
            let up = (line.as_mut()).map(|run| run.within(self.sense, tried, |g| g.busy()));
            return match up {
                Some(Err(said)) => *said,
                _ => self.boxes.opened(answer),
            };
        }
        let Some(run) = line.as_mut() else {
            return crate::frame::no_run();
        };
        let tried = || "tried start's read of where Link stands".to_owned();
        let read = |game: &mut dyn Play| {
            let placed = game.placed()?;
            Ok(completed(game, self.answer(&placed), &mut false))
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
            "seed": record.seed.as_ref().map(|s| s.number),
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
            false => self.record().cancelled(),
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

#[cfg(test)]
mod tests {
    use std::future::pending;

    use serde_json::{Value, json};
    use tokio::sync::oneshot;

    use super::*;
    use crate::fake::{Act, Fakes};
    use crate::fake_world::{FakeWorld, QUICK, SLOT, call, client, served};

    const SENSE: Duration = Duration::from_secs(10);

    pub(super) fn named(name: &str) -> Value {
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
        assert_eq!(evidence["box"], 20);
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
    async fn start_again_after_the_game_quit_says_so() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        call(&client, "start", named("fake-run")).await;
        world.fakes.quitting(true);
        let again = call(&client, "start", named("fake-run")).await;
        assert_eq!(again["kind"], "gave up", "{again}");
        let why = again["why"].as_str().unwrap();
        assert!(why.contains("no fake game runs"), "{again}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn finish_and_state_before_any_start_say_the_same() {
        let (server, _) = served(SENSE, QUICK);
        let (client, ..) = client(server, pending()).await;
        let finish = call(&client, "finish", json!({ "start": "fake-run" })).await;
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

    /// Joining can take as long as the queue does: a cancel then found no
    /// place in line, and said a slot was granted.
    #[tokio::test]
    async fn a_cancel_while_joining_says_the_line_isnt_kept() {
        let world = FakeWorld::new();
        world.hold("join");
        let runner = runner(&world);
        let (cancel, cancelled) = oneshot::channel();
        let started = start(&runner, cancelled);
        world.seen("join").await;
        cancel.send(()).unwrap();
        let said = started.await.unwrap();
        assert!(!said.why.contains("granted"), "{said}");
        assert!(said.why.contains("call start again to join it"), "{said}");
        world.release("join");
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
