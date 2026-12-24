//! A world for the tests: a queue that grants when told, a slot whose
//! game is a flag, and steps a test can hold until it lets them go. It
//! writes down what each step did, in order.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use zootr_game::progress::Stopper;
use zootr_live::play::boot::{self, Unbooted};
use zootr_live::play::{Closed, Input};
use zootr_services::turn::held::{self, Kept, Renewed};

use crate::build::Build;
use crate::check::Checked;
use crate::fake::Fakes;
use crate::frame::{Frame, Reach, SENSE};
use crate::run::Runner;
use crate::shots::{Files, Shots};
use crate::start::Start;
use crate::world::{Known, Seeded, Times, World};

/// The slot the fake queue grants.
pub const SLOT: &str = "FakeSlot";

/// The number of the next world's folder.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// What the world holds, behind one lock.
#[derive(Default)]
struct State {
    log: Vec<String>,
    in_line: bool,
    granted: bool,
    /// A game is up on the slot.
    up: bool,
    /// Steps that wait until let go.
    held: HashSet<&'static str>,
    /// Boots that fail before play, from the next.
    failing: u32,
    /// What the queue says to each renewal.
    renewal: Renewal,
    /// The hold can't be kept.
    no_keep: bool,
    /// How many renewals the queue was asked.
    renewed: u32,
    /// The quit panics.
    quit_panics: bool,
    /// The game quits right after the setup.
    crashes: bool,
    /// The next boot fails with its game up and no process read.
    unread: bool,
    /// The quit fails, the game left up.
    quit_fails: bool,
    /// The turn or the place in line can't be given back.
    free_fails: bool,
    /// The seed isn't recorded in the history.
    unrecorded: bool,
    /// Why no run starts here.
    refuses: Option<&'static str>,
    /// The seed fails to build.
    seed_fails: bool,
    /// Keepers whose thread still runs.
    keepers: u32,
    /// The time the test has moved on by.
    passed: Duration,
}

/// What the fake queue says to a renewal.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Renewal {
    #[default]
    Held,
    Unreached,
    Refused,
}

#[derive(Clone)]
pub struct FakeWorld {
    state: Arc<(Mutex<State>, Condvar)>,
    pub fakes: Fakes,
    /// The time when the world was made: its clock stands there until
    /// moved.
    began: Instant,
    /// The folder the run's files go in, gone with the last clone.
    plays: Arc<scratch::Scratch>,
}

/// Times short enough for a test: a note every 100 ms, and an end that
/// gives a call on the line 300 ms.
pub const QUICK: Times = Times {
    note: Duration::from_millis(100),
    minute: Duration::from_secs(60),
    past: Duration::from_secs(600),
    line: Duration::from_millis(300),
};

impl FakeWorld {
    pub fn new() -> Self {
        Self {
            state: Arc::default(),
            fakes: Fakes::run([]).1,
            began: Instant::now(),
            plays: Arc::new(scratch::dir(&format!(
                "zootr-mcp-plays-{}",
                NEXT.fetch_add(1, Ordering::SeqCst)
            ))),
        }
    }

    /// Where the run's files go.
    pub fn files(&self) -> Files {
        Files {
            plays: self.plays.to_path_buf(),
            run: "fake-run-0101".into(),
            session: "fake-session".into(),
            mirror: Some("fake-mirror".into()),
            build: Build::default(),
        }
    }

    /// The run's evidence folder: under the day the server made it,
    /// today's until it has.
    pub fn evidence(&self) -> std::path::PathBuf {
        let files = self.files();
        let days = files.plays.join(&files.run).join("evidence");
        let made = std::fs::read_dir(&days)
            .ok()
            .and_then(|mut days| days.next());
        match made {
            Some(day) => day.unwrap().path().join(&files.session),
            None => Shots::new(files).evidence_dir(),
        }
    }

    fn with<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let (state, changed) = &*self.state;
        let done = change(&mut state.lock().unwrap());
        changed.notify_all();
        done
    }

    fn did(&self, what: impl Into<String>) {
        self.with(|s| s.log.push(what.into()));
    }

    /// What the world did, in order.
    pub fn log(&self) -> Vec<String> {
        self.with(|s| s.log.clone())
    }

    /// Wait until `done` holds of the world, which says `what`.
    async fn until(&self, what: &str, done: impl Fn(&State) -> bool) {
        let start = std::time::Instant::now();
        while !self.with(|s| done(s)) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "no {what} in {:?}",
                self.log()
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Wait until the log holds `what`.
    pub async fn seen(&self, what: &str) {
        self.until(what, |s| s.log.iter().any(|l| l == what)).await;
    }

    /// Wait until no keeper's thread runs, so no renewal comes after.
    pub async fn unkept(&self) {
        self.until("keeper's end", |s| s.keepers == 0).await;
    }

    /// Move the world's clock on by `by`.
    pub fn pass(&self, by: Duration) {
        self.with(|s| s.passed += by);
    }

    /// Grant the slot to whoever waits.
    pub fn grant(&self) {
        self.with(|s| s.granted = true);
    }

    /// A game is up on the slot before the run boots one.
    pub fn up(&self) {
        self.with(|s| s.up = true);
    }

    pub fn is_up(&self) -> bool {
        self.with(|s| s.up)
    }

    /// Hold `step` when it comes, until let go.
    pub fn hold(&self, step: &'static str) {
        self.with(|s| s.held.insert(step));
    }

    pub fn release(&self, step: &'static str) {
        self.with(|s| s.held.remove(step));
    }

    /// The next `n` boots fail before play.
    pub fn failing(&self, n: u32) {
        self.with(|s| s.failing = n);
    }

    /// What the queue says to each renewal from now on.
    pub fn renewals(&self, renewal: Renewal) {
        self.with(|s| s.renewal = renewal);
    }

    /// The next seed is installed but not recorded.
    pub fn unrecorded(&self) {
        self.with(|s| s.unrecorded = true);
    }

    /// The next quit panics part way.
    pub fn panicking_quit(&self) {
        self.with(|s| s.quit_panics = true);
    }

    /// Every quit fails and leaves the game up.
    pub fn failing_quit(&self) {
        self.with(|s| s.quit_fails = true);
    }

    /// The queue can't be told to free anything.
    pub fn failing_free(&self) {
        self.with(|s| s.free_fails = true);
    }

    /// The game quits by itself: no process, and nothing answers.
    pub fn crash(&self) {
        self.with(|s| s.up = false);
        self.fakes.quitting(true);
    }

    /// The next boot fails with its game up and its process never read.
    pub fn unread_boot(&self) {
        self.with(|s| s.unread = true);
    }

    /// The game quits by itself right after its next setup.
    pub fn crash_once_set_up(&self) {
        self.with(|s| s.crashes = true);
    }

    /// How many renewals the queue was asked.
    pub fn renewed(&self) -> u32 {
        self.with(|s| s.renewed)
    }

    /// Whether the hold can't be kept.
    pub fn failing_keep(&self, failing: bool) {
        self.with(|s| s.no_keep = failing);
    }

    /// Every seed fails to build.
    pub fn failing_seed(&self) {
        self.with(|s| s.seed_fails = true);
    }

    /// No run starts here, for `why`.
    pub fn refusing(&self, why: &'static str) {
        self.with(|s| s.refuses = Some(why));
    }

    /// Another takes the turn.
    pub fn lose(&self) {
        self.renewals(Renewal::Refused);
    }

    /// What the real slot asks before a step that writes to it.
    fn ours(&self) -> Result<()> {
        let lost = self.with(|s| s.renewal == Renewal::Refused);
        ensure!(!lost, "FakeOther holds {SLOT}");
        Ok(())
    }

    /// Writes `step` down, then waits while it's held.
    fn step(&self, step: &'static str) {
        self.did(step);
        self.held(step);
    }

    /// Waits while `step` is held.
    fn held(&self, step: &'static str) {
        let (state, changed) = &*self.state;
        let state = state.lock().unwrap();
        drop(
            changed
                .wait_while(state, |s| s.held.contains(step))
                .unwrap(),
        );
    }
}

/// The world as a keeper's thread holds it, counted until dropped.
struct Keeping(FakeWorld);

impl Drop for Keeping {
    fn drop(&mut self) {
        self.0.with(|s| s.keepers -= 1);
    }
}

impl World for FakeWorld {
    fn refuses(&self) -> Option<&'static str> {
        self.with(|s| s.refuses)
    }

    fn read(&self, name: &str, build: &Build) -> Result<Checked> {
        self.did("read");
        ensure!(
            name != "fake-bad",
            "start fake-bad is refused:\nFakeItem isn't an item"
        );
        let text = r#"
note = "a fake run"
save = "fake-save"
box = 20
[seed]
seed = 7
[[question]]
ask = "Does the fake door open?"
minutes = 5
yes = ["FakeDoor_Open=true"]
guide = "fake guide, lines 1-2"
[[question]]
ask = "Does the fake door close?"
minutes = 10
"#;
        // A start for another build, with a name this build refuses too.
        let other = format!("build = \"fake-branch\"\n{text}");
        let text = match name {
            "fake-other" => other,
            "fake-other-bad" => other.replace("seed = 7", "seed = 7\nfake-unknown = 1"),
            "fake-on" => format!("on = \"FakeGame\"\n{text}"),
            _ => text.to_owned(),
        };
        let start = Start {
            name: name.into(),
            ..Start::parse(&text)?
        };
        build.allows(name, start.build.as_deref())?;
        // Check's reading of the start, short of the dump it finds names in.
        let options = start
            .options()
            .map_err(|bad| anyhow::anyhow!(bad.join("\n")))?;
        let switches = zootr_live::dev::Switches::named(&start.setup.switches())?;
        Checked::of(&start, &options, switches)
    }

    fn join(&self, _: &str, on: Option<&str>) -> Result<usize> {
        self.with(|s| s.in_line = true);
        if let Some(on) = on {
            self.did(format!("join on {on}"));
        }
        self.step("join");
        Ok(1)
    }

    fn wait(&self) -> Result<String> {
        self.did("wait");
        let (state, changed) = &*self.state;
        let mut state = state.lock().unwrap();
        state = changed
            .wait_while(state, |s| s.in_line && !s.granted)
            .unwrap();
        ensure!(state.in_line, "fake-session isn't in line");
        state.in_line = false;
        Ok(SLOT.into())
    }

    fn place(&self) -> Result<Option<usize>> {
        Ok(self.with(|s| s.in_line.then_some(1)))
    }

    fn free(&self) -> Result<()> {
        self.did("free");
        ensure!(!self.with(|s| s.free_fails), "the fake queue is down");
        self.with(|s| s.in_line = false);
        Ok(())
    }

    fn keep(&self, game: &str) -> Result<Kept> {
        self.did(format!("keep {game}"));
        self.held("keep");
        ensure!(
            !self.with(|s| s.no_keep),
            "the fake queue can't hold {game}"
        );
        self.with(|s| s.keepers += 1);
        let keeping = Keeping(self.clone());
        let renew = move || match keeping.0.with(|s| {
            s.renewed += 1;
            s.renewal
        }) {
            Renewal::Held => Renewed::Held,
            Renewal::Unreached => Renewed::Unreached(anyhow::anyhow!("the fake queue is down")),
            Renewal::Refused => {
                keeping.0.did("lost");
                Renewed::Refused(anyhow::anyhow!("FakeOther holds FakeSlot"))
            }
        };
        let tick = Duration::from_millis(10);
        Ok(held::keep(tick, tick, Duration::from_secs(60), renew))
    }

    fn input(&self) -> Result<Box<dyn Input>> {
        self.did("input");
        self.held("input");
        Ok(Box::new(self.clone()))
    }

    fn seed(&self, checked: &Checked, stopper: &dyn Fn(Stopper)) -> Result<Seeded> {
        self.ours()?;
        let run = zootr_game::progress::Run::silent();
        stopper(run.stopper());
        self.step("seed");
        ensure!(!self.with(|s| s.seed_fails), "the fake seed didn't build");
        // Where the real build checks for a stop, last, before it installs.
        if let Err(e) = run.check() {
            self.did("stopped");
            return Err(e);
        }
        let number = (checked.seed).context("the fake seed is built from the start's number")?;
        let unrecorded = self.with(|s| std::mem::take(&mut s.unrecorded));
        let warnings = (unrecorded.then(|| "not in the history: the fake history is full".into()))
            .into_iter()
            .collect();
        Ok(Seeded { number, warnings })
    }

    fn bake(&self) -> Result<()> {
        self.ours()?;
        self.step("bake");
        Ok(())
    }

    fn boot(
        &self,
        input: &mut Box<dyn Input>,
        save: Option<&str>,
    ) -> Result<Option<u32>, Unbooted> {
        let launch = |input: &mut Box<dyn Input>| {
            self.ours()?;
            self.step("boot");
            ensure!(!input.running(), "the fake game is already running");
            input.launch(save.map(Path::new))
        };
        let play = |input: &mut Box<dyn Input>, process: &mut Option<u32>| {
            ensure!(!self.with(|s| s.unread), "the fake game shows no process");
            *process = input.process().ok().flatten();
            self.held("booting");
            let failing = self.with(|s| {
                let failing = s.failing;
                s.failing = failing.saturating_sub(1);
                failing
            });
            if failing > 0 {
                self.with(|s| s.up = false);
                anyhow::bail!("the fake game quit before play");
            }
            Ok(())
        };
        Ok(boot::sorted(input, launch, play)?.1)
    }

    fn setup(&self, _: &Checked) -> Result<Vec<String>> {
        self.step("setup");
        ensure!(self.is_up(), "no fake game runs");
        if self.with(|s| std::mem::take(&mut s.crashes)) {
            self.crash();
        }
        Ok(vec!["switches: on: health".into()])
    }

    fn reach(&self) -> Result<(Reach, Arc<Known>)> {
        Ok((self.fakes.reach(), crate::fake::known()))
    }

    fn now(&self) -> Instant {
        self.began + self.with(|s| s.passed)
    }
}

impl Input for FakeWorld {
    fn running(&self) -> bool {
        self.is_up()
    }

    fn launch(&mut self, _: Option<&Path>) -> Result<()> {
        self.with(|s| s.up = true);
        self.fakes.quitting(false);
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

    fn process(&self) -> Result<Option<u32>> {
        Ok(Some(4242))
    }

    fn quit_known(&mut self, process: u32) -> Result<Closed> {
        self.did(format!("quit {process}"));
        self.held("quit");
        assert!(!self.with(|s| s.quit_panics), "the fake quit panicked");
        ensure!(!self.with(|s| s.quit_fails), "the fake game won't quit");
        Ok(match self.with(|s| std::mem::take(&mut s.up)) {
            true => Closed::Asked,
            false => Closed::Already,
        })
    }

    fn quit(&mut self) -> Result<Closed> {
        self.did("quit");
        Ok(match self.with(|s| std::mem::take(&mut s.up)) {
            true => Closed::Asked,
            false => Closed::Already,
        })
    }
}

/// A server on a fresh fake world, whose senses get `sense`.
pub fn served(sense: Duration, times: Times) -> (crate::Server, FakeWorld) {
    served_as(sense, times, Build::default())
}

/// A server that is the build `build`, on a fresh fake world.
pub fn served_as(sense: Duration, times: Times, build: Build) -> (crate::Server, FakeWorld) {
    let world = FakeWorld::new();
    let files = Files {
        build,
        ..world.files()
    };
    let server = crate::Server::new(sense, Arc::new(world.clone()), times, files);
    (server, world)
}

/// A runner on `world`, with no server round it.
pub fn runner(world: &FakeWorld) -> Arc<Runner> {
    let frame = Arc::new(Frame::default());
    let shared = Arc::new(world.clone());
    Arc::new(Runner::new(shared, frame, QUICK, SENSE, world.files()))
}

/// A served fake run, in play, and the server that serves it.
pub async fn playing_served() -> (crate::Server, Client, FakeWorld) {
    let (server, world) = served(SENSE, QUICK);
    world.grant();
    let (client, ..) = client(server.clone(), std::future::pending()).await;
    let said = call(&client, "start", serde_json::json!({ "name": "fake-run" })).await;
    assert_eq!(said["outcome"], "in play", "{said}");
    (server, client, world)
}

/// [`playing_served`], for a test with no use for the server.
pub async fn playing() -> (Client, FakeWorld) {
    let (_, client, world) = playing_served().await;
    (client, world)
}

/// A client that keeps the progress notes it's sent.
#[derive(Clone)]
pub struct Listener(tokio::sync::mpsc::UnboundedSender<String>);

impl rmcp::ClientHandler for Listener {
    async fn on_progress(
        &self,
        params: rmcp::model::ProgressNotificationParam,
        _: rmcp::service::NotificationContext<rmcp::service::RoleClient>,
    ) {
        let _ = self.0.send(params.message.unwrap_or_default());
    }
}

pub type Client = rmcp::service::RunningService<rmcp::service::RoleClient, Listener>;

/// A client of `server` served until `signal`, the notes it's sent, and
/// how serving ended.
pub async fn client(
    server: crate::Server,
    signal: impl Future<Output = crate::Ended> + Send + 'static,
) -> (
    Client,
    tokio::sync::mpsc::UnboundedReceiver<String>,
    tokio::task::JoinHandle<Result<crate::Ended>>,
) {
    let (ours, theirs) = tokio::io::duplex(64 * 1024);
    let (reader, writer) = tokio::io::split(theirs);
    let serving = tokio::spawn(crate::serve(server, reader, writer, signal, drop));
    let (notes, noted) = tokio::sync::mpsc::unbounded_channel();
    let client = rmcp::serve_client(Listener(notes), ours).await.unwrap();
    (client, noted, serving)
}

/// A `tools/call` of `tool` with `args`, as a request to send.
pub fn request(tool: &'static str, args: serde_json::Value) -> rmcp::model::ClientRequest {
    let mut params = rmcp::model::CallToolRequestParams::new(tool);
    if let serde_json::Value::Object(args) = args {
        params = params.with_arguments(args);
    }
    rmcp::model::ClientRequest::CallToolRequest(rmcp::model::CallToolRequest::new(params))
}

/// `tool`'s answer to `args`.
pub async fn call(
    client: &rmcp::Peer<rmcp::service::RoleClient>,
    tool: &'static str,
    args: serde_json::Value,
) -> serde_json::Value {
    let options = rmcp::service::PeerRequestOptions::no_options();
    let sent = client.send_cancellable_request(request(tool, args), options);
    let answer = sent.await.unwrap().await_response().await.unwrap();
    let rmcp::model::ServerResult::CallToolResult(result) = answer else {
        panic!("not a tool's result");
    };
    assert_eq!(result.is_error, Some(false));
    result.structured_content.unwrap()
}
