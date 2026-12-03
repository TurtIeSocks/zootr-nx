//! The `zootr` MCP server and its tools.

use std::sync::Arc;
use std::time::Duration;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ProgressNotificationParam, ProgressToken};
use rmcp::service::{Peer, RequestContext, RoleServer};
use rmcp::{ServerHandler, schemars, tool, tool_handler, tool_router};
use serde::Deserialize;
use serde_json::json;
use zootr::world::Era;
use zootr_live::dev::State;
use zootr_live::dev::status::Stated;
use zootr_live::nav::bounds::{Verdict, Where};

use crate::end::{End, Finished};
use crate::frame::{Frame, Run, off};
use crate::run::Runner;
use crate::said::Said;
use crate::stream::Ended;
use crate::world::{Times, World};

/// The server: its tools, the frame they run in, and the run.
#[derive(Clone)]
pub struct Server {
    frame: Arc<Frame>,
    sense: Duration,
    runner: Arc<Runner>,
}

/// `start`'s argument.
#[derive(Deserialize, schemars::JsonSchema)]
pub struct Named {
    /// The start to run: NAME, for NAME.toml in the server's starts folder.
    pub name: String,
}

impl Server {
    /// A server holding no run yet, on `world`, whose senses each get
    /// `sense`.
    pub fn new(sense: Duration, world: Arc<dyn World>, times: Times) -> Self {
        let frame = Arc::new(Frame::default());
        let runner = Runner::new(world, frame.clone(), times, sense);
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
        description = "Begin the run a start file names: wait in line for a slot, build and install its seed, boot the game, apply the setup, and answer once Link is in play with where he stands, the questions with their minutes and the run's box. The run's clock starts then. Called again, it goes on from the first step not done, or once in play gives the same answer with the clock as it stands."
    )]
    async fn start(
        &self,
        Parameters(Named { name }): Parameters<Named>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        self.runner.asked();
        let (runner, left) = (self.runner.clone(), self.runner.clone());
        let notes = self.notes(context.peer.clone(), context.meta.get_progress_token());
        let work = move |line: &mut Option<Run>| {
            crate::timings::call("start", || runner.start(&name, line))
        };
        let left = move || left.left();
        let said = (self.frame)
            .alone("start", context.ct.cancelled(), notes, work, left)
            .await;
        self.runner.clocked(said).result()
    }

    #[tool(
        description = "End the run: quit the game it booted, then give the slot back. Nothing works after it."
    )]
    async fn finish(&self, context: RequestContext<RoleServer>) -> CallToolResult {
        let runner = self.runner.clone();
        let work =
            move |line: &mut Option<Run>| crate::timings::call("finish", || runner.finish(line));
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
        self.runner.clocked(said).result()
    }

    #[tool(
        description = "What the game is doing: Link's map and age, whether he stands in bounds, the dev switches, whether a map is loading or an event playing, and the black screen rescue's record."
    )]
    async fn state(&self, context: RequestContext<RoleServer>) -> CallToolResult {
        let cancelled = context.ct.cancelled();
        let verb =
            |game: &mut dyn crate::frame::Play| crate::timings::call("state", || game.read());
        let read = (self.frame)
            .call("state", self.sense, cancelled, verb)
            .await;
        let said = read.map_or_else(|said| *said, |(stated, placed)| self::read(stated, placed));
        self.runner.clocked(said).result()
    }
}

#[tool_handler(
    name = "zootr",
    instructions = "Plays the game for one player: each tool reads or acts on the run's game, and every answer has one shape (kind, outcome, why, evidence). A run begins with start and ends with finish."
)]
impl ServerHandler for Server {}

/// `state`'s answer from the game's, with the verdict on where Link
/// stands, unknown when that couldn't be read.
fn read(stated: Stated, placed: anyhow::Result<Where>) -> Said {
    let State {
        map, child, event, ..
    } = &stated.state;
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
        Ok(placed) => crate::run::link(placed),
        Err(_) => json!({ "map": map, "age": Era::from(*child).to_string() }),
    };
    let why = format!("{}; {verdict}", stated.to_string().replace('\n', "; "));
    Said {
        evidence: Some(evidence),
        link: Some(link),
        open: Some(*event),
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
        assert!(info.instructions.as_ref().unwrap().contains("start"));
        let tools = client.list_all_tools().await.unwrap();
        let names: Vec<_> = tools.iter().map(|t| &*t.name).collect();
        assert_eq!(names, ["finish", "start", "state"]);
        let said = call(&client, "state").await;
        assert_eq!(said["kind"], "done");
        let link =
            json!({ "map": "FakeHill_Child", "at": "1.0,2.0,3.0", "part": null, "age": "child" });
        assert_eq!(said["link"], link);
        assert_eq!(
            fakes.states.load(Ordering::SeqCst),
            1,
            "the state read once"
        );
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
            "open": false,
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
        assert_eq!(
            said.link,
            Some(json!({ "map": "FakeHill_Child", "age": "adult" }))
        );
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
