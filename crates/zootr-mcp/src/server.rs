//! The `zootr` MCP server and its tools.

use std::sync::Arc;
use std::time::Duration;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, Implementation, ProgressNotificationParam, ProgressToken, ServerCapabilities,
    ServerConfig,
};
use rmcp::service::{Peer, RequestContext, RoleServer};
use rmcp::{ServerHandler, schemars, tool, tool_handler, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zootr_live::dev::State;
use zootr_live::dev::status::Stated;
use zootr_live::nav::bounds::{Verdict, Where};

use crate::boxes::Role;
use crate::end::{End, Finished};
use crate::frame::{Frame, Play, Run, answered, completed, off};
use crate::questions::Answer;
use crate::run::Runner;
use crate::said::{Kind, Link, Said};
use crate::shots::Files;
use crate::stream::Ended;
use crate::world::{Times, World};

/// The control card: what each button does, for a player.
pub(crate) const CARD: &str = include_str!("card.txt");

/// A tool that runs on the run's game: what it is to the gate, and its
/// budget past a sense's.
struct Tool {
    name: &'static str,
    role: Role,
    budget: Option<Duration>,
}

/// The tools on the run's game. `start` and `finish` run alone.
const PLAYED: [Tool; 5] = [
    Tool {
        name: "state",
        role: Role::Sense,
        budget: None,
    },
    Tool {
        name: "see",
        role: Role::Sense,
        budget: None,
    },
    Tool {
        name: "frame",
        role: Role::Sense,
        budget: None,
    },
    Tool {
        name: "answer",
        role: Role::Neither,
        budget: None,
    },
    // A dozen presses of A with their waits.
    Tool {
        name: "dismiss",
        role: Role::Clears,
        budget: Some(Duration::from_secs(30)),
    },
];

/// The tool on the run's game called `name`.
fn tool(name: &str) -> &'static Tool {
    (PLAYED.iter().find(|t| t.name == name)).unwrap_or_else(|| panic!("no tool {name}"))
}

/// The names of the tools whose role is one of `roles`, as a list.
fn named(roles: &[Role]) -> String {
    let names: Vec<_> = PLAYED
        .iter()
        .filter(|t| roles.contains(&t.role))
        .map(|t| t.name)
        .collect();
    names.join(", ")
}

/// A tool's arguments when it takes none.
#[derive(Serialize)]
struct Nothing {}

/// The server: its tools, the frame they run in, and the run.
#[derive(Clone)]
pub struct Server {
    frame: Arc<Frame>,
    sense: Duration,
    runner: Arc<Runner>,
}

/// `start`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Named {
    /// The start to run: NAME, for NAME.toml in the server's starts folder.
    pub name: String,
}

/// `finish`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Finishing {
    /// What surprised you in the run, each a plain fact.
    #[serde(default)]
    pub surprises: Vec<String>,
}

/// `see`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Seeing {
    /// An earlier frame of this run by its id (`f003`). Now when left out.
    pub frame: Option<String>,
}

/// `frame`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Framing {
    /// The evidence's name, one plain word: its file is NAME.jpg.
    pub name: String,
    /// What the frame shows.
    #[serde(default)]
    pub caption: String,
}

impl Server {
    /// A server holding no run yet, on `world`, whose senses each get
    /// `sense`, its run's files in `files`.
    pub fn new(sense: Duration, world: Arc<dyn World>, times: Times, files: Files) -> Self {
        let frame = Arc::new(Frame::default());
        let runner = Runner::new(world, frame.clone(), times, sense, files);
        Self {
            frame,
            sense,
            runner: Arc::new(runner),
        }
    }

    /// Hold `run`, in place of any run before it. For tests.
    #[cfg(test)]
    pub async fn hold(&self, run: Run) {
        self.frame.hold(run).await;
    }

    /// End the run as serving ended `why`, off the runtime, so the calls
    /// still on it can answer and leave the line.
    pub async fn end(&self, why: Ended) -> Result<Finished, Box<Said>> {
        let runner = self.runner.clone();
        let ended = off(move || runner.end(End::Served(why), false)).await;
        ended.unwrap_or_else(|| Err(Said::gave_up("the tool crashed", "the end crashed").into()))
    }

    /// The one way an answer leaves the server: with the clock, and its
    /// line in the log, written once the run has a slot: no folder is
    /// made for a server no run came to.
    fn said(&self, tool: &str, args: Value, said: Said) -> CallToolResult {
        let said = self.runner.clocked(said);
        let dir = self.runner.shots.made().ok();
        let over = self.runner.frame.over().is_some();
        self.runner.log.write(dir, tool, args, &said, over);
        said.result()
    }

    /// `verb` with `args` on the run's game as the tool `name`, its role
    /// and budget as [`PLAYED`] has them.
    async fn played<A: Serialize + Send + 'static>(
        &self,
        name: &'static str,
        args: A,
        context: &RequestContext<RoleServer>,
        verb: impl FnOnce(&mut dyn Play, &Runner, A) -> anyhow::Result<Said> + Send + 'static,
    ) -> CallToolResult {
        let Tool { role, budget, .. } = *tool(name);
        let budget = budget.unwrap_or(self.sense);
        let cancelled = context.ct.cancelled();
        (self.playing(name, role, budget, args, cancelled, verb)).await
    }

    /// `verb` with `args` on the run's game as `tool`, a `role`, within
    /// `budget`, once the gate lets it: an act's frame saved as it ends,
    /// then the answer completed from the game, all timed as the call. A
    /// verb that refuses did nothing: no frame, no reads, the latch as it
    /// was.
    async fn playing<A: Serialize + Send + 'static>(
        &self,
        tool: &'static str,
        role: Role,
        budget: Duration,
        args: A,
        cancelled: impl Future<Output = ()>,
        verb: impl FnOnce(&mut dyn Play, &Runner, A) -> anyhow::Result<Said> + Send + 'static,
    ) -> CallToolResult {
        let logged = json!(args);
        let runner = self.runner.clone();
        let verb = move |game: &mut dyn Play| {
            crate::timings::call(tool, || {
                let was = runner.boxes.acting(role);
                let said = answered(verb(game, &runner, args))?;
                if said.kind == Kind::Refused {
                    runner.boxes.refused(was);
                    return Ok(said);
                }
                let spent = &mut false;
                let said = match role {
                    Role::Act | Role::Clears => runner.shots.framed(game, said, spent),
                    Role::Sense | Role::Neither => said,
                };
                let said = completed(game, said, spent);
                runner.boxes.saw(role, said.open);
                Ok(said)
            })
        };
        let gate = || self.runner.boxes.gate(role, self.runner.world.now());
        let said = (self.frame)
            .gated(tool, budget, cancelled, gate, verb)
            .await;
        self.said(tool, logged, said.unwrap_or_else(|said| *said))
    }

    /// Progress notes on what `start` does, every [`Times::note`], when
    /// the client asked for them with `token`.
    async fn notes(&self, peer: Peer<RoleServer>, token: Option<ProgressToken>) {
        let Some(token) = token else {
            return std::future::pending().await;
        };
        let mut n = 0;
        loop {
            n += 1;
            tokio::time::sleep(self.runner.times.note).await;
            let runner = self.runner.clone();
            let Some(note) = off(move || runner.note()).await else {
                continue;
            };
            let note =
                ProgressNotificationParam::new(token.clone(), f64::from(n)).with_message(note);
            let _ = peer.notify_progress(note).await;
        }
    }
}

#[tool_router]
impl Server {
    #[tool(
        description = "Begin the run a start file names: wait in line for a slot, build and install its seed, boot the game, apply the setup, and answer once Link is in play with where he stands, the questions with their minutes, the open one, the run's box and the control card. The run's clock starts then. Called again, it goes on from the first step not done, or once in play gives the same answer with the clock as it stands."
    )]
    async fn start(
        &self,
        Parameters(named): Parameters<Named>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        self.runner.asked();
        let args = json!(named);
        let (runner, left) = (self.runner.clone(), self.runner.clone());
        let notes = self.notes(context.peer.clone(), context.meta.get_progress_token());
        let work = move |line: &mut Option<Run>| {
            crate::timings::call("start", || runner.start(&named.name, line))
        };
        let left = move || left.left();
        let said = (self.frame)
            .alone("start", context.ct.cancelled(), notes, work, left)
            .await;
        self.said("start", args, said)
    }

    #[tool(
        description = "End the run: quit the game it booted, give the slot back, and write the run's report with your surprises. Answers with the report's path and its summary. Nothing works after it."
    )]
    async fn finish(
        &self,
        Parameters(finishing): Parameters<Finishing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let args = json!(finishing);
        let runner = self.runner.clone();
        let work = move |line: &mut Option<Run>| {
            crate::timings::call("finish", || runner.finish(line, finishing.surprises))
        };
        let left = || Said::gave_up("cancelled", "the finish goes on to its end");
        let said = (self.frame)
            .alone(
                "finish",
                context.ct.cancelled(),
                std::future::pending(),
                work,
                left,
            )
            .await;
        self.said("finish", args, said)
    }

    #[tool(
        description = "Answer the open question: yes, no or couldn't test, citing at least one frame of this run, with a note. Answers with the question's goals as they read now and the next question."
    )]
    async fn answer(
        &self,
        Parameters(answer): Parameters<Answer>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let verb = |game: &mut dyn Play, runner: &Runner, answer| runner.answered(game, answer);
        self.played("answer", answer, &context, verb).await
    }

    #[tool(
        description = "What the game is doing: Link's map and age, whether he stands in bounds, the dev switches, whether a map is loading or an event playing, and the black screen rescue's record."
    )]
    async fn state(&self, context: RequestContext<RoleServer>) -> CallToolResult {
        let verb = |game: &mut dyn Play, _: &Runner, _| {
            let (stated, placed) = game.read()?;
            Ok(read(stated, placed))
        };
        self.played("state", Nothing {}, &context, verb).await
    }

    #[tool(
        description = "The game's picture: now, saved as the run's next frame, or an earlier frame of this run by its id. The only tool that shows a picture. Says the frame's evidence path once it is evidence."
    )]
    async fn see(
        &self,
        Parameters(seeing): Parameters<Seeing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let verb = |game: &mut dyn Play, runner: &Runner, seeing: Seeing| {
            let shots = &runner.shots;
            let id = match seeing.frame {
                Some(cited) => match shots.cited(&cited) {
                    Ok(id) => id,
                    Err(refused) => return Ok(*refused),
                },
                None => shots.take(game)?,
            };
            let picture = shots.picture(&id)?;
            let evidenced = shots.evidenced(&id);
            let why = match &evidenced {
                Some(e) => format!(
                    "frame {id}, evidence at {}",
                    e.mirror.as_ref().unwrap_or(&e.path).display()
                ),
                None => format!("frame {id}"),
            };
            Ok(Said {
                evidence: Some(json!({ "evidence": evidenced })),
                frame: Some(id),
                picture: Some(picture),
                ..Said::done("seen", why)
            })
        };
        self.played("see", seeing, &context, verb).await
    }

    #[tool(
        description = "Save the game's picture now as evidence called NAME, with a caption: a 900 px JPEG an answer or the report can point to. Answers with the frame's id and its path."
    )]
    async fn frame(
        &self,
        Parameters(framing): Parameters<Framing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let verb = |game: &mut dyn Play, runner: &Runner, framing| {
            let Framing { name, caption } = framing;
            let id = name
                .strip_prefix('f')
                .is_some_and(|n| n.parse::<u32>().is_ok());
            if !zootr::kept::plain(&name) || id {
                let why =
                    format!("an evidence name is one plain word, not a frame's id: not {name:?}");
                return Ok(Said::refused("bad name", why));
            }
            if runner.shots.named(&name) {
                let why = format!("evidence is already called {name}: pick another name");
                return Ok(Said::refused("name taken", why));
            }
            let id = runner.shots.take(game)?;
            let evidenced = runner.shots.evidence(&id, &name, &caption)?;
            let at = evidenced.mirror.as_ref().unwrap_or(&evidenced.path);
            let why = format!("{id} is evidence at {}", at.display());
            Ok(Said {
                evidence: Some(json!(evidenced)),
                frame: Some(id),
                ..Said::done("saved", why)
            })
        };
        self.played("frame", framing, &context, verb).await
    }

    #[tool(
        description = "Close what keeps the screen busy (text, a get, an event): press A until the screen is quiet, up to 12 times. Says whether it went quiet. The one act a busy screen doesn't refuse."
    )]
    async fn dismiss(&self, context: RequestContext<RoleServer>) -> CallToolResult {
        let verb = |game: &mut dyn Play, _: &Runner, _| {
            let dismissed = game.dismiss()?;
            let said = match dismissed.quiet {
                true => Said::done("quiet", dismissed.to_string()),
                false => Said::gave_up("still busy", dismissed.to_string()),
            };
            Ok(Said {
                evidence: Some(json!(dismissed)),
                ..said
            })
        };
        self.played("dismiss", Nothing {}, &context, verb).await
    }
}

/// The server's instructions: what it is, its tools by role, then the
/// control card.
fn instructions() -> String {
    let senses = named(&[Role::Sense]);
    let acts = named(&[Role::Act, Role::Clears]);
    let clears = named(&[Role::Clears]);
    format!(
        "Plays the game for one player: each tool reads or acts on the run's game, and every \
         answer has one shape (kind, outcome, why, evidence, link, open, frame, clock). A run \
         begins with start and ends with finish. The senses ({senses}) and answer work past the \
         run's box. The acts ({acts}) don't, nor past the open question's minutes, nor while \
         the screen is busy after an act ({clears} closes it). Every act saves a frame; an \
         answer cites frames.\n\n{CARD}"
    )
}

#[tool_handler]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let tools = ServerCapabilities::builder().enable_tools().build();
        ServerConfig::new(tools)
            .with_server_info(Implementation::new("zootr", env!("CARGO_PKG_VERSION")))
            .with_instructions(instructions())
    }
}

/// `state`'s answer from the game's, with the verdict on where Link
/// stands, unknown when that couldn't be read.
fn read(stated: Stated, placed: anyhow::Result<Where>) -> Said {
    let State { map, child, .. } = &stated.state;
    let verdict = match &placed {
        Ok(placed) => placed.verdict.clone(),
        Err(e) => Verdict::Unknown(format!("where: {e:#}")),
    };
    let mut evidence = json!(stated);
    evidence["where"] = match &placed {
        Ok(placed) => json!(placed),
        Err(_) => json!(verdict),
    };
    let link = match &placed {
        Ok(placed) => Link::placed(placed),
        Err(_) => Link::on(map, *child),
    };
    let why = format!("{}; {verdict}", stated.to_string().replace('\n', "; "));
    Said {
        evidence: Some(evidence),
        link: Some(link),
        ..Said::done("read", why)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::Ordering;

    use rmcp::model::{CallToolRequest, CallToolRequestParams, ClientRequest, ServerResult};
    use rmcp::serve_client;
    use rmcp::service::{PeerRequestOptions, RoleClient, RunningService};
    use serde_json::Value;
    use zootr_live::dev::Switches;

    use super::*;
    use crate::fake::{Act, Fakes};

    /// The release tool list, so a change to a name, a description or a
    /// schema is deliberate.
    const TOOLS: &str = "tools.json";
    /// Set to rewrite [`TOOLS`] from the code.
    const REWRITE: &str = "ZOOTR_MCP_REWRITE_TOOLS";

    async fn client(server: Server) -> RunningService<RoleClient, ()> {
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        let (reader, writer) = tokio::io::split(theirs);
        let never = std::future::pending();
        tokio::spawn(crate::serve(server, reader, writer, never, drop));
        serve_client((), ours).await.unwrap()
    }

    /// A `tools/call` of `tool`, as a request to send.
    fn request(tool: &'static str) -> ClientRequest {
        let params = CallToolRequestParams::new(tool);
        ClientRequest::CallToolRequest(CallToolRequest::new(params))
    }

    async fn call(client: &RunningService<RoleClient, ()>, tool: &'static str) -> Value {
        let result = client.call_tool(CallToolRequestParams::new(tool)).await;
        let result = result.unwrap();
        assert_eq!(result.is_error, Some(false));
        result.structured_content.unwrap()
    }

    #[tokio::test]
    async fn a_client_lists_the_tools_and_reads_the_state_of_a_fake_game() {
        let server = crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK).0;
        let (run, fakes) = Fakes::run([]);
        server.hold(run).await;
        let client = client(server).await;
        let info = client.peer_info().unwrap();
        assert_eq!(info.server_info.as_ref().unwrap().name, "zootr");
        assert_eq!(info.instructions.as_deref(), Some(&*instructions()));
        let tools = client.list_all_tools().await.unwrap();
        let names: Vec<_> = tools.iter().map(|t| &*t.name).collect();
        let all = [
            "answer", "dismiss", "finish", "frame", "see", "start", "state",
        ];
        assert_eq!(names, all);
        let mut played: Vec<_> = PLAYED
            .iter()
            .map(|t| t.name)
            .chain(["start", "finish"])
            .collect();
        played.sort();
        assert_eq!(played, all, "every tool on the game has its role");
        let said = call(&client, "state").await;
        assert_eq!(said["kind"], "done");
        let link = json!({
            "map": "FakeHill_Child", "at": "1.0,2.0,3.0", "age": "child", "hearts": 3.0, "zr": "FakeSling",
        });
        assert_eq!(said["link"], link);
        assert_eq!(said["open"], false);
        assert_eq!(
            fakes.states.load(Ordering::SeqCst),
            1,
            "the state read once"
        );
        fakes.opening(true);
        assert_eq!(call(&client, "state").await["open"], true);
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn state_judges_where_link_settles_on_the_map_he_settles_on() {
        let server = crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK).0;
        let (run, fakes) = Fakes::run([]);
        server.hold(run).await;
        let client = client(server).await;
        fakes.moving_to("FakeLake");
        let said = call(&client, "state").await;
        assert_eq!(said["link"]["map"], "FakeLake", "{said}");
        assert_eq!(said["evidence"]["map"], "FakeLake", "{said}");
        assert_eq!(said["evidence"]["where"]["map"], "FakeLake", "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn with_no_game_state_is_refused_and_says_to_call_start() {
        let client =
            client(crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK).0)
                .await;
        let said = call(&client, "state").await;
        assert_eq!(said["kind"], "refused");
        assert!(said["why"].as_str().unwrap().contains("call start"));
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_client_cancel_ends_a_blocked_call_and_the_next_one_works() {
        let server = crate::fake_world::served(Duration::from_secs(60), crate::fake_world::QUICK).0;
        let (run, fakes) = Fakes::run([Act::Hangs]);
        server.hold(run).await;
        let client = client(server).await;
        let options = PeerRequestOptions::no_options();
        let handle = client.send_cancellable_request(request("state"), options);
        let handle = handle.await;
        fakes.entered().await;
        let start = std::time::Instant::now();
        handle.unwrap().cancel(None).await.unwrap();
        let said = call(&client, "state").await;
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        assert_eq!(said["kind"], "done");
        assert_eq!(fakes.reached.load(std::sync::atomic::Ordering::SeqCst), 2);
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn calls_written_together_run_in_the_order_they_came() {
        let server = crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK).0;
        server.hold(Fakes::run([]).0).await;
        let client = client(server).await;
        let mut sent = vec![];
        for _ in 0..2 {
            let options = PeerRequestOptions::no_options();
            sent.push(
                client
                    .send_cancellable_request(request("state"), options)
                    .await
                    .unwrap(),
            );
        }
        let mut ages = vec![];
        for handle in sent {
            let ServerResult::CallToolResult(result) = handle.await_response().await.unwrap()
            else {
                panic!("not a tool's result");
            };
            ages.push(result.structured_content.unwrap()["link"]["age"].clone());
        }
        // The fake's Link is a child on its first call alone.
        assert_eq!(ages, [json!("child"), json!("adult")]);
        client.cancel().await.unwrap();
    }

    fn stated() -> Stated {
        let state = State {
            map: "FakeHill_Child".into(),
            child: false,
            loading: true,
            event: false,
            switches: Switches::default(),
        };
        Stated {
            state,
            rescue: None,
        }
    }

    #[test]
    fn state_reads_the_game_and_the_verdict_into_the_result_shape() {
        let placed = Where {
            map: "FakeHill_Child".into(),
            at: "1.0,2.0,3.0".into(),
            child: false,
            under: zootr_live::nav::bounds::Under::Nothing,
            part: Some("12b".into()),
            reach: None,
            abyss: None,
            verdict: Verdict::OutOfBounds("in the abyss".into()),
        };
        let said = read(stated(), Ok(placed));
        let want = json!({
            "kind": "done",
            "outcome": "read",
            "why": "FakeHill_Child as adult, loading; out of bounds (in the abyss)",
            "evidence": {
                "map": "FakeHill_Child",
                "child": false,
                "loading": true,
                "event": false,
                "switches": { "health": false, "magic": false, "resources": false },
                "rescue": null,
                "where": {
                    "map": "FakeHill_Child",
                    "at": "1.0,2.0,3.0",
                    "child": false,
                    "under": "nothing",
                    "part": "12b",
                    "reach": null,
                    "abyss": null,
                    "verdict": "out_of_bounds",
                    "why": "in the abyss",
                },
            },
            "link": { "map": "FakeHill_Child", "at": "1.0,2.0,3.0", "part": "12b", "age": "adult" },
        });
        assert_eq!(json!(said), want);
    }

    #[test]
    fn a_verdict_that_cant_be_read_is_unknown_and_says_why() {
        let said = read(stated(), Err(anyhow::anyhow!("no fake rooms")));
        assert!(
            said.why.ends_with("; unknown (where: no fake rooms)"),
            "{said}"
        );
        let unknown = json!({ "verdict": "unknown", "why": "where: no fake rooms" });
        assert_eq!(said.evidence.unwrap()["where"], unknown);
        let link = json!({ "map": "FakeHill_Child", "age": "adult" });
        assert_eq!(json!(said.link), link);
    }

    /// A served fake run, in play.
    async fn playing() -> (crate::fake_world::Client, crate::fake_world::FakeWorld) {
        let (server, world) =
            crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK);
        world.grant();
        let (client, ..) = crate::fake_world::client(server, std::future::pending()).await;
        let said = crate::fake_world::call(&client, "start", json!({ "name": "fake-run" })).await;
        assert_eq!(said["outcome"], "in play", "{said}");
        (client, world)
    }

    /// `tool`'s whole result for `args`: the picture is no structured
    /// content.
    async fn result(
        client: &crate::fake_world::Client,
        tool: &'static str,
        args: Value,
    ) -> CallToolResult {
        let mut params = CallToolRequestParams::new(tool);
        if let Value::Object(args) = args {
            params = params.with_arguments(args);
        }
        client.call_tool(params).await.unwrap()
    }

    #[tokio::test]
    async fn start_says_the_open_question_and_the_card() {
        let (server, world) =
            crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK);
        world.grant();
        let (client, ..) = crate::fake_world::client(server, std::future::pending()).await;
        let said = crate::fake_world::call(&client, "start", json!({ "name": "fake-run" })).await;
        let evidence = &said["evidence"];
        assert_eq!(evidence["open"]["question"], 1, "{said}");
        assert_eq!(evidence["open"]["ask"], "Does the fake door open?");
        assert_eq!(evidence["card"], CARD);
        assert_eq!(evidence["seed"], "7");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn dismiss_says_whether_the_screen_went_quiet() {
        let (client, world) = playing().await;
        let quiet = crate::fake_world::call(&client, "dismiss", json!({})).await;
        assert_eq!(
            (&quiet["kind"], &quiet["outcome"]),
            (&json!("done"), &json!("quiet")),
            "{quiet}"
        );
        assert_eq!(quiet["frame"], "f001");
        world.fakes.opening(true);
        world.fakes.sticking();
        let stuck = crate::fake_world::call(&client, "dismiss", json!({})).await;
        assert_eq!(
            (&stuck["kind"], &stuck["outcome"]),
            (&json!("gave up"), &json!("still busy")),
            "{stuck}"
        );
        assert_eq!(stuck["open"], true);
        assert_eq!(stuck["frame"], "f002");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn past_the_box_acts_are_refused_and_senses_answer() {
        let (client, world) = playing().await;
        world.pass(crate::fake_world::QUICK.minute);
        let refused = crate::fake_world::call(&client, "dismiss", json!({})).await;
        assert_eq!(
            (&refused["kind"], &refused["outcome"]),
            (&json!("refused"), &json!("box over")),
            "{refused}"
        );
        assert!(
            refused["why"].as_str().unwrap().contains("senses"),
            "{refused}"
        );
        let state = crate::fake_world::call(&client, "state", json!({})).await;
        assert_eq!(state["kind"], "done", "{state}");
        assert_eq!(state["clock"], json!({ "run": 1, "question": 1 }));
        let seen = crate::fake_world::call(&client, "see", json!({})).await;
        assert_eq!(seen["kind"], "done", "{seen}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn an_act_with_no_picture_says_why_and_still_answers() {
        let (client, world) = playing().await;
        world.fakes.blinding(true);
        let said = crate::fake_world::call(&client, "dismiss", json!({})).await;
        assert_eq!(said["kind"], "done", "{said}");
        assert_eq!(said.get("frame"), None);
        assert!(
            said["unframed"]
                .as_str()
                .unwrap()
                .contains("the fake game shows nothing"),
            "{said}"
        );
        client.cancel().await.unwrap();
    }

    /// A 4x4 PNG at `path`, as a picture from elsewhere.
    fn stray(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        image::RgbImage::new(4, 4)
            .save_with_format(path, image::ImageFormat::Png)
            .unwrap();
    }

    #[tokio::test]
    async fn a_picture_that_lands_late_is_never_a_frame_and_its_id_isnt_used_again() {
        let (client, world) = playing().await;
        world.fakes.blinding(true);
        let unframed = crate::fake_world::call(&client, "dismiss", json!({})).await;
        assert!(unframed.get("frame").is_none(), "{unframed}");
        let files = world.files();
        stray(&files.plays.join(&files.run).join("frames").join("f001.png"));
        world.fakes.blinding(false);
        let said = crate::fake_world::call(&client, "dismiss", json!({})).await;
        assert_eq!(said["frame"], "f002", "{said}");
        let late = crate::fake_world::call(&client, "see", json!({ "frame": "f001" })).await;
        assert_eq!(late["outcome"], "unknown frame", "{late}");
        let frames = files.plays.join(&files.run).join("frames");
        assert_eq!(image::open(frames.join("f002.png")).unwrap().width(), 1280);
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn frames_left_in_the_folder_by_an_earlier_server_are_not_this_runs() {
        let (server, world) =
            crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK);
        let files = world.files();
        stray(&files.plays.join(&files.run).join("frames").join("f001.png"));
        world.grant();
        let (client, ..) = crate::fake_world::client(server, std::future::pending()).await;
        crate::fake_world::call(&client, "start", json!({ "name": "fake-run" })).await;
        let seen = crate::fake_world::call(&client, "see", json!({ "frame": "f001" })).await;
        assert_eq!(seen["outcome"], "unknown frame", "{seen}");
        let args = json!({ "question": 1, "verdict": "yes", "frames": ["f001"] });
        let answer = crate::fake_world::call(&client, "answer", args).await;
        assert_eq!(answer["outcome"], "unknown frame", "{answer}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn see_shows_now_or_an_earlier_frame_as_a_picture() {
        let (client, _world) = playing().await;
        let now = result(&client, "see", json!({})).await;
        let said = now.structured_content.clone().unwrap();
        assert_eq!(
            (&said["kind"], &said["frame"]),
            (&json!("done"), &json!("f001")),
            "{said}"
        );
        let image = now
            .content
            .iter()
            .find_map(|c| c.as_image())
            .expect("a picture");
        assert_eq!(image.mime_type, "image/jpeg");
        let earlier = result(&client, "see", json!({ "frame": "f001" })).await;
        assert!(earlier.content.iter().any(|c| c.as_image().is_some()));
        let unknown = crate::fake_world::call(&client, "see", json!({ "frame": "f099" })).await;
        assert_eq!(
            (&unknown["kind"], &unknown["outcome"]),
            (&json!("refused"), &json!("unknown frame"))
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn frame_saves_evidence_once_under_a_plain_name() {
        let (client, world) = playing().await;
        let args = json!({ "name": "fake-door", "caption": "the fake door, shut" });
        let said = crate::fake_world::call(&client, "frame", args.clone()).await;
        assert_eq!(
            (&said["kind"], &said["frame"]),
            (&json!("done"), &json!("f001")),
            "{said}"
        );
        let evidence = world.evidence();
        let jpeg = image::open(evidence.join("fake-door.jpg")).unwrap();
        assert_eq!(jpeg.width().max(jpeg.height()), 900);
        let captions = std::fs::read_to_string(evidence.join("captions.tsv")).unwrap();
        assert!(
            captions.ends_with("\tfake-door.jpg\tthe fake door, shut\n"),
            "{captions}"
        );
        assert_eq!(
            said["evidence"]["mirror"],
            json!(
                Path::new("fake-mirror")
                    .join(captions_dir(&evidence))
                    .join("fake-door.jpg")
            )
        );
        let again = crate::fake_world::call(&client, "frame", args).await;
        assert_eq!(
            (&again["kind"], &again["outcome"]),
            (&json!("refused"), &json!("name taken"))
        );
        let bad = crate::fake_world::call(&client, "frame", json!({ "name": "../fake" })).await;
        assert_eq!(
            (&bad["kind"], &bad["outcome"]),
            (&json!("refused"), &json!("bad name"))
        );
        assert!(bad.get("link").is_none(), "a refusal reads nothing: {bad}");
        let id = crate::fake_world::call(&client, "frame", json!({ "name": "f002" })).await;
        assert_eq!(id["outcome"], "bad name", "{id}");
        let split = json!({ "name": "fake-split", "caption": "fake\tdoor\r\nshut" });
        crate::fake_world::call(&client, "frame", split).await;
        let captions = std::fs::read_to_string(evidence.join("captions.tsv")).unwrap();
        assert_eq!(captions.lines().count(), 2, "{captions:?}");
        assert!(
            captions.ends_with("\tfake-split.jpg\tfake door  shut\n"),
            "{captions:?}"
        );
        let seen = crate::fake_world::call(&client, "see", json!({ "frame": "fake-door" })).await;
        assert_eq!(seen["frame"], "f001", "{seen}");
        assert!(
            seen["why"].as_str().unwrap().contains("evidence at"),
            "{seen}"
        );
        client.cancel().await.unwrap();
    }

    /// The date and session folders `evidence` ends in.
    fn captions_dir(evidence: &Path) -> std::path::PathBuf {
        let mut parts = evidence.components().rev().take(2).collect::<Vec<_>>();
        parts.reverse();
        parts.iter().collect()
    }

    #[test]
    fn the_instructions_hold_the_card_and_fit_a_clients_limit() {
        let instructions = instructions();
        assert!(
            instructions.len() < 4096,
            "{} characters",
            instructions.len()
        );
        assert!(instructions.ends_with(CARD));
        assert!(instructions.contains("The senses (state, see, frame) and answer work"));
        assert!(
            instructions.contains("The acts (dismiss) don't"),
            "{instructions}"
        );
        for row in [
            "- Left stick: walk",
            "- LS click: nothing.",
            "the Slingshot fires when ZR is let go",
        ] {
            assert!(CARD.contains(row), "the card has no {row:?}");
        }
    }

    #[test]
    fn the_tool_list_matches_its_file() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(TOOLS);
        let tools = Server::tool_router().list_all();
        let now = serde_json::to_string_pretty(&tools).unwrap() + "\n";
        if std::env::var_os(REWRITE).is_some() {
            std::fs::write(&path, &now).unwrap();
        }
        let kept = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            kept == now,
            "the tool list changed. If that's meant, rewrite {} with \
             `{REWRITE}=1 cargo test -p zootr-mcp --lib the_tool_list` and commit it. \
             It is now:\n{now}",
            path.display()
        );
    }
}
