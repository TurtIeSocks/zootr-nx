//! The relay: a lead's play server. It stays up for the session, lists
//! the server's own tools, and plays each run through a fresh `serve` of
//! the start's build, so a run plays exactly as a player's does. A start
//! can come inline: the relay writes its file, checks it (which builds
//! the build it names), then starts the child that plays it.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use rmcp::handler::server::common::schema_for_type;
use rmcp::model::{
    CallToolRequest, CallToolRequestParams, CallToolResponse, CallToolResult, ClientRequest,
    ListToolsResult, PaginatedRequestParams, ProgressNotificationParam, ProgressToken,
    RequestMetaObject, ServerConfig, ServerResult,
};
use rmcp::service::{
    NotificationContext, Peer, PeerRequestOptions, RequestContext, RoleClient, RoleServer,
    RunningService,
};
use rmcp::{ClientHandler, ErrorData, ServerHandler, schemars};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::DuplexStream;

use crate::{Said, Server};

/// `start`'s arguments through the relay: the server's, and the start
/// itself when it isn't written yet.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Starting {
    /// The start to run: NAME, for NAME.toml in the starts folder. For
    /// example `door-opens`.
    pub name: String,
    /// The start file's TOML, for a start not written yet: the relay
    /// writes it as NAME.toml, then checks it. Left out, NAME.toml must
    /// exist.
    pub start: Option<String>,
}

/// What `start` adds to the server's own description, through the relay.
const INLINE: &str = " Through the relay, `start` may carry the start file's TOML: it is \
     written as NAME.toml and checked (its build built) before the run begins. One run at a \
     time: finish it before starting another.";

/// A child's connection, and its process when it has one.
pub struct Served {
    pub io: DuplexStream,
    pub process: Option<tokio::process::Child>,
}

/// How the relay checks a start and starts the server that plays it.
pub trait Spawn: Send + Sync + 'static {
    /// Checks start NAME where it plays, building its build: the check's
    /// own words when it fails.
    fn check(&self, name: &str) -> impl Future<Output = Result<(), String>> + Send;
    /// A server for start NAME, just checked: its build, on its game.
    fn serve(&self, name: &str) -> impl Future<Output = Result<Served>> + Send;
}

/// The wrapper: `check NAME` and `serve`, as a lead would run them.
pub struct Wrapper(pub PathBuf);

impl Wrapper {
    /// The wrapper's one-line answer to `ask NAME` (`build-of`, `on-of`).
    async fn word(&self, ask: &str, name: &str) -> Result<String> {
        let out = (tokio::process::Command::new(&self.0))
            .args([ask, name])
            .stdin(Stdio::null())
            .output()
            .await?;
        anyhow::ensure!(
            out.status.success(),
            "{ask} {name}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }
}

impl Spawn for Wrapper {
    async fn check(&self, name: &str) -> Result<(), String> {
        let out = (tokio::process::Command::new(&self.0))
            .args(["check", name])
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|e| format!("running {} check: {e}", self.0.display()))?;
        match out.status.success() {
            true => Ok(()),
            false => Err(format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
            .trim()
            .to_owned()),
        }
    }

    async fn serve(&self, name: &str) -> Result<Served> {
        // Named, not left to the note `check` leaves: a note is keyed by a
        // session id this process may not have.
        let (build, on) = (
            self.word("build-of", name).await?,
            self.word("on-of", name).await?,
        );
        let mut process = (tokio::process::Command::new(&self.0))
            .arg("serve")
            .env("ZOOTR_MCP_BUILD", build)
            .env("ZOOTR_MCP_ON", on)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .with_context(|| format!("starting {} serve", self.0.display()))?;
        let mut output = process.stdout.take().context("the server's output")?;
        let mut input = process.stdin.take().context("the server's input")?;
        // The process's pipes, joined into one stream the client takes.
        let (io, theirs) = tokio::io::duplex(1 << 16);
        let (mut from, mut to) = tokio::io::split(theirs);
        tokio::spawn(async move { tokio::io::copy(&mut output, &mut to).await });
        tokio::spawn(async move { tokio::io::copy(&mut from, &mut input).await });
        Ok(Served {
            io,
            process: Some(process),
        })
    }
}

/// The lead's call in flight that asked for progress notes, and its token.
type Asked = Option<(Peer<RoleServer>, ProgressToken)>;

/// Where a child's progress notes go: the lead's call in flight, under
/// its own token.
#[derive(Clone, Default)]
struct Notes(Arc<Mutex<Asked>>);

impl ClientHandler for Notes {
    async fn on_progress(
        &self,
        params: ProgressNotificationParam,
        _: NotificationContext<RoleClient>,
    ) {
        let to = self.0.lock().unwrap().clone();
        if let Some((peer, token)) = to {
            let mut params = params;
            params.progress_token = token;
            let _ = peer.notify_progress(params).await;
        }
    }
}

/// The run being played: its start's name and the server playing it.
struct Child {
    name: String,
    client: RunningService<RoleClient, Notes>,
    process: Option<tokio::process::Child>,
}

/// The relay, on `spawn`, its starts in `starts`.
pub struct Relay<S> {
    starts: PathBuf,
    spawn: Arc<S>,
    notes: Notes,
    run: Arc<tokio::sync::Mutex<Option<Child>>>,
}

impl<S> Clone for Relay<S> {
    fn clone(&self) -> Self {
        Self {
            starts: self.starts.clone(),
            spawn: self.spawn.clone(),
            notes: self.notes.clone(),
            run: self.run.clone(),
        }
    }
}

impl<S: Spawn> Relay<S> {
    pub fn new(starts: PathBuf, spawn: S) -> Self {
        Self {
            starts,
            spawn: Arc::new(spawn),
            notes: Notes::default(),
            run: Arc::default(),
        }
    }

    /// Ends the run being played, if any, as a closed connection ends a
    /// player's: its server quits the game and frees the turn, then exits.
    pub async fn close(&self) {
        let Some(mut child) = self.run.lock().await.take() else {
            return;
        };
        let _ = child.client.cancel().await;
        if let Some(process) = child.process.as_mut() {
            let _ = tokio::time::timeout(QUIT, process.wait()).await;
        }
    }

    /// `start`: the run under way when it's this one, else a new run once
    /// the start is written and checked.
    async fn start(&self, args: Starting, context: &RequestContext<RoleServer>) -> CallToolResult {
        let mut run = self.run.lock().await;
        if let Some(child) = run.as_ref().filter(|c| !c.client.is_closed()) {
            if child.name != args.name {
                let why = format!(
                    "{}'s run is still open: finish it before starting another",
                    child.name
                );
                return Said::refused("another start", why).result();
            }
        } else {
            *run = None;
            if let Err(said) = self.written(&args) {
                return said.result();
            }
            if let Err(why) = self.spawn.check(&args.name).await {
                return Said::refused("check failed", why).result();
            }
            match self.child(&args.name).await {
                Ok(child) => *run = Some(child),
                Err(e) => return Said::gave_up("failed", format!("{e:#}")).result(),
            }
        }
        let child = run.as_ref().expect("a run, just made or kept");
        let named = serde_json::json!({ "name": args.name });
        self.forward(child, "start", named, context).await
    }

    /// The start's file, written when the start came inline: refused when
    /// another start already has the name.
    fn written(&self, args: &Starting) -> Result<(), Box<Said>> {
        let refused = |why: String| Box::new(Said::refused("bad start", why));
        if !zootr::kept::plain(&args.name) {
            return Err(refused(format!(
                "a start's name is one plain word: not {:?}",
                args.name
            )));
        }
        let path = self.starts.join(format!("{}.toml", args.name));
        let Some(text) = &args.start else {
            return match path.exists() {
                true => Ok(()),
                false => Err(refused(format!(
                    "no start file {}: give the start's TOML as `start`",
                    path.display()
                ))),
            };
        };
        match std::fs::read_to_string(&path) {
            Ok(was) if was == *text => Ok(()),
            Ok(_) => Err(refused(format!(
                "a different start is already named {}: pick another name",
                args.name
            ))),
            Err(_) => std::fs::write(&path, text)
                .map_err(|e| refused(format!("writing {}: {e}", path.display()))),
        }
    }

    async fn child(&self, name: &str) -> Result<Child> {
        let served = self.spawn.serve(name).await?;
        let client = rmcp::serve_client(self.notes.clone(), served.io)
            .await
            .context("connecting to the run's server")?;
        Ok(Child {
            name: name.into(),
            client,
            process: served.process,
        })
    }

    /// `tool` with `args` on the child, its answer as the child gave it,
    /// the lead's cancel passed on and its progress notes passed back.
    async fn forward(
        &self,
        child: &Child,
        tool: &str,
        args: Value,
        context: &RequestContext<RoleServer>,
    ) -> CallToolResult {
        let mut params = CallToolRequestParams::new(tool.to_owned());
        if let Value::Object(args) = args {
            params = params.with_arguments(args);
        }
        let request = ClientRequest::CallToolRequest(CallToolRequest::new(params));
        let mut options = PeerRequestOptions::no_options();
        if let Some(token) = context.meta.get_progress_token() {
            *self.notes.0.lock().unwrap() = Some((context.peer.clone(), token.clone()));
            options.meta = Some(RequestMetaObject::with_progress_token(token));
        }
        let lost = |e: &dyn std::fmt::Display| {
            Said::gave_up(
                "failed",
                format!("the run's server is gone ({e}): call start again"),
            )
            .result()
        };
        let sent = match child
            .client
            .send_cancellable_request(request, options)
            .await
        {
            Ok(sent) => sent,
            Err(e) => return lost(&e),
        };
        let answer = tokio::select! {
            answer = sent.await_response() => answer,
            () = context.ct.cancelled() => {
                return Said::gave_up("cancelled", "cancelled by the caller").result();
            }
        };
        *self.notes.0.lock().unwrap() = None;
        match answer {
            Ok(ServerResult::CallToolResult(result)) => result,
            Ok(other) => lost(&format!("it answered {other:?}")),
            Err(e) => lost(&e),
        }
    }

    /// Any tool but `start`: on the run, then the run let go after
    /// `finish` ends it.
    async fn played(
        &self,
        request: CallToolRequestParams,
        context: &RequestContext<RoleServer>,
    ) -> CallToolResult {
        let mut run = self.run.lock().await;
        let Some(child) = run.as_ref().filter(|c| !c.client.is_closed()) else {
            *run = None;
            return Said::refused("no run", "no run is open: call start").result();
        };
        let tool = request.name.to_string();
        let args = Value::Object(request.arguments.unwrap_or_default());
        let said = self.forward(child, &tool, args, context).await;
        if tool == "finish" && said.is_error != Some(true) && finished(&said) {
            drop(run);
            self.close().await;
        }
        said
    }
}

/// How long a run's server gets to quit its game and exit once let go.
const QUIT: std::time::Duration = std::time::Duration::from_secs(120);

/// Whether `finish` let the run go: anything but a refusal of another
/// start's name does. A run its server had already ended (a game up on
/// its slot, its turn lost) refuses `finish` with that end, and is let go
/// too, or the relay would hold it for good.
fn finished(said: &CallToolResult) -> bool {
    let field = |key| {
        (said.structured_content.as_ref())
            .and_then(|s| s.get(key))
            .and_then(Value::as_str)
    };
    !(field("kind") == Some("refused") && field("outcome") == Some("another start"))
}

/// The server's tools, `start` taking its start inline too.
pub fn listed() -> Vec<rmcp::model::Tool> {
    (Server::listed().into_iter())
        .map(|mut tool| {
            if tool.name == "start" {
                tool.input_schema = schema_for_type::<Starting>();
                tool.description = tool.description.map(|d| format!("{d}{INLINE}").into());
            }
            tool
        })
        .collect()
}

impl<S: Spawn> ServerHandler for Relay<S> {
    fn get_info(&self) -> ServerConfig {
        Server::info()
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(listed()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let said = match request.name.as_ref() {
            "start" => {
                let args = Value::Object(request.arguments.unwrap_or_default());
                match serde_json::from_value::<Starting>(args) {
                    Ok(args) => self.start(args, &context).await,
                    Err(e) => Said::refused("bad arguments", e.to_string()).result(),
                }
            }
            _ => self.played(request, &context).await,
        };
        Ok(said.into())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use rmcp::service::RunningService;
    use serde_json::json;

    use super::*;
    use crate::fake_world::{self, FakeWorld};

    /// Checks and servers as the wrapper gives them, each server the real
    /// one on a fake world.
    #[derive(Default)]
    struct Fake {
        checks: Mutex<Vec<String>>,
        serves: AtomicUsize,
        failing: Option<&'static str>,
        worlds: Mutex<Vec<FakeWorld>>,
    }

    impl Spawn for Arc<Fake> {
        async fn check(&self, name: &str) -> Result<(), String> {
            self.checks.lock().unwrap().push(name.into());
            self.failing.map_or(Ok(()), |why| Err(why.into()))
        }

        async fn serve(&self, _: &str) -> Result<Served> {
            self.serves.fetch_add(1, Ordering::Relaxed);
            let (server, world) = fake_world::served(Duration::from_secs(10), fake_world::QUICK);
            world.grant();
            self.worlds.lock().unwrap().push(world);
            let (io, theirs) = tokio::io::duplex(1 << 16);
            let (reader, writer) = tokio::io::split(theirs);
            tokio::spawn(crate::serve(
                server,
                reader,
                writer,
                std::future::pending(),
                drop,
            ));
            Ok(Served { io, process: None })
        }
    }

    /// A lead's client of a relay on `fake`, its starts in a folder of
    /// their own.
    async fn lead(
        name: &str,
        fake: &Arc<Fake>,
    ) -> (RunningService<RoleClient, ()>, scratch::Scratch) {
        let starts = scratch::dir(&format!("zootr-relay-{name}"));
        let _ = std::fs::remove_dir_all(&starts);
        std::fs::create_dir_all(&starts).unwrap();
        let relay = Relay::new(starts.to_path_buf(), fake.clone());
        let (ours, theirs) = tokio::io::duplex(1 << 16);
        tokio::spawn(async move {
            let served = rmcp::ServiceExt::serve(relay, theirs).await.unwrap();
            let _ = served.waiting().await;
        });
        (rmcp::serve_client((), ours).await.unwrap(), starts)
    }

    async fn call(
        client: &RunningService<RoleClient, ()>,
        tool: &'static str,
        args: Value,
    ) -> Value {
        fake_world::call(client, tool, args).await
    }

    const TOML: &str = "note = \"a fake run\"\n";

    #[tokio::test]
    async fn an_inline_start_is_written_checked_and_played_one_run_at_a_time() {
        let fake = Arc::new(Fake::default());
        let (client, starts) = lead("inline", &fake).await;
        let started = json!({ "name": "fake-run", "start": TOML });
        let said = call(&client, "start", started.clone()).await;
        assert_eq!(said["outcome"], "in play", "{said}");
        assert_eq!(
            std::fs::read_to_string(starts.join("fake-run.toml")).unwrap(),
            TOML
        );
        assert_eq!(*fake.checks.lock().unwrap(), ["fake-run"]);
        // The same start again is the run going on, not a new one.
        let again = call(&client, "start", started).await;
        assert_eq!(again["outcome"], "in play", "{again}");
        let other = call(
            &client,
            "start",
            json!({ "name": "fake-other", "start": TOML }),
        )
        .await;
        assert_eq!(other["outcome"], "another start", "{other}");
        assert_eq!(fake.serves.load(Ordering::Relaxed), 1);
        let state = call(&client, "state", json!({})).await;
        assert_ne!(state["kind"], "refused", "{state}");
        let done = call(&client, "finish", json!({ "start": "fake-run" })).await;
        assert_ne!(done["kind"], "refused", "{done}");
        // A finished run's tools are gone until the next start.
        let after = call(&client, "state", json!({})).await;
        assert_eq!(after["outcome"], "no run", "{after}");
        let next = call(&client, "start", json!({ "name": "fake-run" })).await;
        assert_eq!(next["outcome"], "in play", "{next}");
        assert_eq!(fake.serves.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn a_finish_lets_the_run_go_unless_it_names_another_start() {
        let wrong = Said::refused("another start", "this run is fake-run's").result();
        assert!(!finished(&wrong));
        let game_up = crate::end::End::GameUp("fake-slot".into()).over().result();
        assert!(finished(&game_up));
        let lost = crate::end::End::Lost.over().result();
        assert!(finished(&lost));
    }

    #[tokio::test]
    async fn a_played_tool_with_no_run_is_refused() {
        let fake = Arc::new(Fake::default());
        let (client, _starts) = lead("none", &fake).await;
        let said = call(&client, "see", json!({})).await;
        assert_eq!(said["outcome"], "no run", "{said}");
        assert_eq!(fake.serves.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn a_failed_check_is_the_starts_refusal_and_plays_nothing() {
        let fake = Arc::new(Fake {
            failing: Some("FakeItem isn't an item: the nearest are FakeItem2"),
            ..Fake::default()
        });
        let (client, _starts) = lead("check", &fake).await;
        let said = call(
            &client,
            "start",
            json!({ "name": "fake-run", "start": TOML }),
        )
        .await;
        assert_eq!(said["outcome"], "check failed", "{said}");
        assert!(
            said["why"].as_str().unwrap().contains("FakeItem2"),
            "{said}"
        );
        assert_eq!(fake.serves.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn another_start_under_the_name_is_never_overwritten() {
        let fake = Arc::new(Fake::default());
        let (client, starts) = lead("taken", &fake).await;
        std::fs::write(starts.join("fake-run.toml"), "note = \"theirs\"\n").unwrap();
        let said = call(
            &client,
            "start",
            json!({ "name": "fake-run", "start": TOML }),
        )
        .await;
        assert_eq!(said["outcome"], "bad start", "{said}");
        let kept = std::fs::read_to_string(starts.join("fake-run.toml")).unwrap();
        assert_eq!(kept, "note = \"theirs\"\n");
        let missing = call(&client, "start", json!({ "name": "fake-none" })).await;
        assert_eq!(missing["outcome"], "bad start", "{missing}");
        assert!(fake.checks.lock().unwrap().is_empty());
    }

    #[test]
    fn the_relay_lists_the_servers_tools_its_start_taking_toml() {
        let names = |tools: &[rmcp::model::Tool]| -> Vec<String> {
            tools.iter().map(|t| t.name.to_string()).collect()
        };
        let (relayed, served) = (listed(), Server::listed());
        assert_eq!(names(&relayed), names(&served));
        let start = relayed.iter().find(|t| t.name == "start").unwrap();
        assert!(start.input_schema["properties"].get("start").is_some());
        assert!(start.description.as_ref().unwrap().ends_with(INLINE));
    }
}
