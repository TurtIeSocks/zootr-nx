//! The `zootr` MCP server and its tools.

use std::sync::Arc;
use std::time::Duration;

use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};
use serde_json::json;
use zootr::dev::State;
use zootr::dev::status::Stated;
use zootr::world::Era;

use crate::frame::{Frame, Run};
use crate::said::Said;

/// The server: its tools, and the frame they run in.
#[derive(Clone)]
pub struct Server {
    frame: Arc<Frame>,
    sense: Duration,
}

impl Server {
    /// A server holding no run, whose senses each get `sense`.
    pub fn new(sense: Duration) -> Self {
        Self {
            frame: Arc::default(),
            sense,
        }
    }

    /// Hold `run`, in place of any run before it.
    pub async fn hold(&self, run: Run) {
        self.frame.hold(run).await;
    }

    /// End every call now and from now on.
    pub fn stop(&self) {
        self.frame.stop();
    }
}

#[tool_router]
impl Server {
    #[tool(
        description = "What the game is doing: Link's map and age, the dev switches, whether a map is loading or an event playing, and the black screen rescue's record."
    )]
    async fn state(&self, context: RequestContext<RoleServer>) -> CallToolResult {
        let cancelled = context.ct.cancelled();
        let stated = (self.frame)
            .call("state", self.sense, cancelled, |game| game.stated())
            .await;
        stated.map_or_else(|said| *said, read).result()
    }
}

#[tool_handler(
    name = "zootr",
    instructions = "Plays the game for one player: each tool reads or acts on the run's game, and every answer has one shape (kind, outcome, why, evidence). A run begins with start."
)]
impl ServerHandler for Server {}

/// `state`'s answer from the game's.
fn read(stated: Stated) -> Said {
    let State {
        map, child, event, ..
    } = &stated.state;
    Said {
        evidence: Some(json!(stated)),
        link: Some(json!({ "map": map, "age": Era::from(*child).to_string() })),
        open: Some(*event),
        ..Said::done("read", stated.to_string().replace('\n', "; "))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rmcp::model::{CallToolRequest, CallToolRequestParams, ClientRequest, ServerResult};
    use rmcp::serve_client;
    use rmcp::service::{PeerRequestOptions, RoleClient, RunningService};
    use serde_json::Value;
    use zootr::dev::Switches;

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
        let server = Server::new(Duration::from_secs(10));
        server.hold(Fakes::run([]).0).await;
        let client = client(server).await;
        let info = client.peer_info().unwrap();
        assert_eq!(info.server_info.as_ref().unwrap().name, "zootr");
        assert!(info.instructions.as_ref().unwrap().contains("start"));
        let tools = client.list_all_tools().await.unwrap();
        let names: Vec<_> = tools.iter().map(|t| &*t.name).collect();
        assert_eq!(names, ["state"]);
        let said = call(&client, "state").await;
        assert_eq!(said["kind"], "done");
        assert_eq!(
            said["link"],
            json!({ "map": "FakeHill_Child", "age": "child" })
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn with_no_game_state_is_refused_and_says_to_call_start() {
        let client = client(Server::new(Duration::from_secs(10))).await;
        let said = call(&client, "state").await;
        assert_eq!(said["kind"], "refused");
        assert!(said["why"].as_str().unwrap().contains("call start"));
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_client_cancel_ends_a_blocked_call_and_the_next_one_works() {
        let server = Server::new(Duration::from_secs(60));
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
        let server = Server::new(Duration::from_secs(10));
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

    #[test]
    fn state_reads_the_game_into_the_result_shape() {
        let state = State {
            map: "FakeHill_Child".into(),
            child: false,
            loading: true,
            event: false,
            switches: Switches::default(),
        };
        let said = read(Stated {
            state,
            rescue: None,
        });
        let want = json!({
            "kind": "done",
            "outcome": "read",
            "why": "FakeHill_Child as adult, loading",
            "evidence": {
                "map": "FakeHill_Child",
                "child": false,
                "loading": true,
                "event": false,
                "switches": { "health": false, "magic": false, "resources": false },
                "rescue": null,
            },
            "link": { "map": "FakeHill_Child", "age": "adult" },
            "open": false,
        });
        assert_eq!(json!(said), want);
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
