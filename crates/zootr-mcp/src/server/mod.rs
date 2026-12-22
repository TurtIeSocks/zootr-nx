//! The `zootr` MCP server and its tools.

use std::sync::Arc;
use std::time::Duration;

use rmcp::handler::server::router::tool::ToolRouter;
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
use zootr_live::live::GRACE;
use zootr_live::nav::bounds::{Verdict, Where};
use zootr_live::target::Target;

use crate::boxes::Role;
use crate::end::{End, Finished};
use crate::frame::{Frame, Play, Run, answered, completed, off, survived};
use crate::questions::Answer;
use crate::run::{Looker, Runner};
use crate::said::{Kind, Link, Said};
use crate::shots::{Files, Shots};
use crate::slot::Reached;
use crate::stream::Ended;
use crate::world::{Known, Times, World};

/// The control card: what each button does, for a player.
pub(crate) const CARD: &str = include_str!("../card.txt");

/// A tool that runs on the run's game: what it is to the gate, and its
/// budget past a sense's.
struct Tool {
    name: &'static str,
    role: Role,
    budget: Option<Duration>,
}

/// The row of the tool whose function is `Server::$tool`, named as the
/// tool macro names it: by the function, so the name is written once and
/// a row with no function doesn't compile. A function whose name is a
/// keyword's gives the tool's `as` its name.
macro_rules! played {
    ($tool:ident, $role:expr, $budget:expr) => {
        played!($tool as stringify!($tool), $role, $budget)
    };
    ($tool:ident as $name:expr, $role:expr, $budget:expr) => {{
        let _ = Server::$tool;
        Tool {
            name: $name,
            role: $role,
            budget: $budget,
        }
    }};
}

mod acts;
mod moves;
mod senses;
mod things;
mod wields;
mod writes;

/// An act's budget: its verb's, and the grace its answer's reads and frame
/// take after it.
const fn graced(verb: Duration) -> Option<Duration> {
    Some(verb.saturating_add(GRACE))
}

const STATE: Tool = played!(state, Role::Sense, None);
const SEE: Tool = played!(see, Role::Sense, None);
// A model loaded cold answers its first look in about a minute.
const LOOK: Tool = played!(look, Role::Sense, Some(Duration::from_secs(120)));
/// The most questions one look asks.
const QUESTIONS: usize = 8;
const FRAME: Tool = played!(frame, Role::Sense, None);
const ANSWER: Tool = played!(answer, Role::Neither, None);
// A dozen presses of A with their waits.
const DISMISS: Tool = played!(dismiss, Role::Clears, Some(Duration::from_secs(30)));

/// The tools on the run's game. `start` and `finish` run alone.
const PLAYED: &[Tool] = &[
    STATE,
    SEE,
    LOOK,
    FRAME,
    ANSWER,
    DISMISS,
    senses::AROUND,
    senses::READ,
    senses::FIND,
    acts::WARP,
    acts::GO,
    acts::USE,
    moves::MOVE,
    moves::FACE,
    moves::ACT,
    moves::PRESS,
    wields::ITEM,
    wields::OCARINA,
    things::PUSH,
    things::CLIMB,
    things::SLAY,
    things::FISH,
    writes::APPLY,
    writes::PLAY,
];

/// The names of the tools whose role is one of `roles`, as a list.
fn named(roles: &[Role]) -> String {
    let names: Vec<_> = PLAYED
        .iter()
        .filter(|t| roles.contains(&t.role))
        .map(|t| t.name)
        .collect();
    names.join(", ")
}

/// `look`'s answer: `questions` asked of the run's frame `id` by
/// `looker`. A model that fails gives up, naming why: no picture stands in.
fn looked(looker: &Looker, questions: &[String], shots: &Shots, id: String) -> Said {
    match looker(&shots.png(&id), questions) {
        Ok(looked) => {
            let answers = Value::Object(looked.answers);
            let (model, secs) = (looked.model, looked.secs);
            let why = format!("frame {id}, by {model} in {secs:.1} s: {answers}");
            Said {
                evidence: Some(json!({
                    "answers": answers,
                    "model": model,
                    "evidence": shots.evidenced(&id),
                })),
                frame: Some(id),
                ..Said::done("looked", why)
            }
        }
        Err(e) => Said {
            frame: Some(id),
            ..Said::gave_up("unanswered", format!("{e:#}"))
        },
    }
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
    /// Built once: the handler routes every call and list by it.
    tools: Arc<ToolRouter<Self>>,
}

/// `start`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Named {
    /// The start to run: NAME, for NAME.toml in the server's starts folder.
    /// For example `door-opens`.
    pub name: String,
}

/// `finish`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Finishing {
    /// The start this run began with: the NAME you gave `start`. A
    /// different name is refused and the run goes on. For example
    /// `door-opens`.
    pub start: String,
    /// What surprised you in the run, each a plain fact. For example
    /// `["the door opened before the switch was hit"]`.
    #[serde(default)]
    pub surprises: Vec<String>,
}

/// `see`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Seeing {
    /// An earlier frame of this run by its id, now when left out. For
    /// example `f003`.
    pub frame: Option<String>,
}

/// `look`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Looking {
    /// What to ask about the picture, 1 to 8: a yes or no question each,
    /// or one ending in `?:` to be answered in a few words. For example
    /// `["Is a text box open?", "What does the prompt over A say?:"]`.
    pub questions: Vec<String>,
    /// An earlier frame of this run by its id, now when left out. For
    /// example `f003`.
    pub frame: Option<String>,
}

/// `frame`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Framing {
    /// The evidence's name, one plain word: its file is NAME.jpg. For
    /// example `opened`.
    pub name: String,
    /// What the frame shows. For example `the chest open, its item held up`.
    #[serde(default)]
    pub caption: String,
}

impl Server {
    /// A server holding no run yet, on `world`, whose senses each get
    /// `sense`, its run's files in `files`, its looks answered by
    /// `looker` when it has one.
    pub fn new(
        sense: Duration,
        world: Arc<dyn World>,
        times: Times,
        files: Files,
        looker: Option<Looker>,
    ) -> Self {
        let frame = Arc::new(Frame::default());
        let runner = Runner::new(world, frame.clone(), times, sense, files, looker);
        Self {
            frame,
            sense,
            runner: Arc::new(runner),
            tools: Arc::new(Self::tools()),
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

    /// `verb` on the run's game as `tool`, with its role and budget,
    /// handed what `ready` makes of `args` by the run's [`Known`].
    async fn played<A: Serialize + Send + 'static, R: Send + 'static>(
        &self,
        tool: Tool,
        args: A,
        context: &RequestContext<RoleServer>,
        ready: impl FnOnce(&Runner, &Known, A) -> Result<R, Box<Said>> + Send,
        verb: impl FnOnce(&mut dyn Play, &Runner, R) -> anyhow::Result<Said> + Send + 'static,
    ) -> CallToolResult {
        let Tool {
            name, role, budget, ..
        } = tool;
        let budget = budget.unwrap_or(self.sense);
        let cancelled = context.ct.cancelled();
        (self.playing(name, role, budget, args, cancelled, ready, verb)).await
    }

    /// `verb` on the run's game as `tool`, a `role`, within `budget`,
    /// once the gate lets it and `ready` takes `args` from the run's
    /// records and what it knows of the game alone: what it refuses never
    /// reaches the game. Then an act's frame saved as it ends and the
    /// answer completed from the game, all timed as the call, the verb a
    /// part named as the tool. A verb that still refuses did nothing: no
    /// frame, no reads, the latch as it was.
    #[allow(clippy::too_many_arguments)]
    async fn playing<A: Serialize + Send + 'static, R: Send + 'static>(
        &self,
        tool: &'static str,
        role: Role,
        budget: Duration,
        args: A,
        cancelled: impl Future<Output = ()>,
        ready: impl FnOnce(&Runner, &Known, A) -> Result<R, Box<Said>> + Send,
        verb: impl FnOnce(&mut dyn Play, &Runner, R) -> anyhow::Result<Said> + Send + 'static,
    ) -> CallToolResult {
        let logged = json!(args);
        let runner = self.runner.clone();
        let verb = move |game: &mut dyn Play, ready| {
            let was = runner.boxes.acting(role);
            let said = answered(crate::timings::part(tool, || verb(game, &runner, ready)))?;
            if said.kind == Kind::Refused {
                runner.boxes.refused(was);
                return Ok(said);
            }
            let spent = &mut false;
            let said = match role {
                Role::Act | Role::Clears => {
                    let said = survived(game, said, spent);
                    runner.shots.framed(game, said, spent)
                }
                Role::Sense | Role::Neither => said,
            };
            let said = completed(game, said, spent);
            runner.boxes.saw(role, said.open);
            Ok(said)
        };
        let gate = |known: &Known| match self.runner.boxes.gate(role, self.runner.world.now()) {
            Some(refused) => Err(refused.into()),
            None => ready(&self.runner, known, args),
        };
        let said = (self.frame)
            .gated(tool, budget, cancelled, gate, verb)
            .await;
        self.said(tool, logged, said.unwrap_or_else(|said| *said))
    }

    /// [`Server::played`] for a verb that takes the game as the library's
    /// verbs do.
    async fn reaching<A: Serialize + Send + 'static, R: Send + 'static>(
        &self,
        tool: Tool,
        args: A,
        context: &RequestContext<RoleServer>,
        ready: impl FnOnce(&Runner, &Known, A) -> Result<R, Box<Said>> + Send,
        verb: impl FnOnce(Reached<'_>, &Runner, R) -> anyhow::Result<Said> + Send + 'static,
    ) -> CallToolResult {
        let verb =
            |game: &mut dyn Play, runner: &Runner, ready| verb(game.reached()?, runner, ready);
        self.played(tool, args, context, ready, verb).await
    }

    /// Every tool's listing, with no server to serve it: the relay's.
    pub fn listed() -> Vec<rmcp::model::Tool> {
        Self::tools().list_all()
    }

    /// The server's name, version and instructions.
    pub fn info() -> ServerConfig {
        let tools = ServerCapabilities::builder().enable_tools().build();
        ServerConfig::new(tools)
            .with_server_info(Implementation::new("zootr", env!("CARGO_PKG_VERSION")))
            .with_instructions(instructions())
    }

    /// Every tool: the seven of the run, the senses and the acts.
    fn tools() -> ToolRouter<Self> {
        Self::tool_router()
            + Self::senses()
            + Self::acts()
            + Self::moves()
            + Self::wields()
            + Self::things()
            + Self::writes()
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
        description = "End the run you began: quit the game it booted, give the slot back, and write the run's report with your surprises. Takes the start's NAME you gave start, and ends the run only when it is the running start's: any other name is refused and the run goes on. Never call it when your start was refused. Answers with the report's path and its summary. Nothing works after it."
    )]
    async fn finish(
        &self,
        Parameters(finishing): Parameters<Finishing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let args = json!(finishing);
        let runner = self.runner.clone();
        let work = move |line: &mut Option<Run>| {
            crate::timings::call("finish", || {
                runner.finish(line, &finishing.start, finishing.surprises)
            })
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
        let ready = |runner: &Runner, _: &Known, answer| runner.answerable(answer);
        let verb = |game: &mut dyn Play, runner: &Runner, ready| runner.answered(game, ready);
        self.played(ANSWER, answer, &context, ready, verb).await
    }

    #[tool(
        description = "What the game is doing: Link's map and age, whether he stands in bounds, the dev switches, whether he's dead, a map is loading or an event playing, and the black screen rescue's record."
    )]
    async fn state(&self, context: RequestContext<RoleServer>) -> CallToolResult {
        let verb = |game: &mut dyn Play, _: &Runner, _| {
            let (stated, placed) = game.read()?;
            Ok(read(stated, placed))
        };
        self.played(STATE, Nothing {}, &context, |_, _, _| Ok(()), verb)
            .await
    }

    #[tool(
        description = "The game's picture: now, saved as the run's next frame, or an earlier frame of this run by its id. The only tool that shows a picture. Says the frame's evidence path once it is evidence."
    )]
    async fn see(
        &self,
        Parameters(seeing): Parameters<Seeing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |runner: &Runner, _: &Known, seeing: Seeing| {
            if !runner.eyes().sees() {
                let why = "this run's eyes are look: ask look about the picture";
                return Err(Said::refused("not this run's eyes", why).into());
            }
            (seeing.frame.map(|cited| runner.shots.cited(&cited))).transpose()
        };
        let verb = |game: &mut dyn Play, runner: &Runner, cited: Option<String>| {
            let shots = &runner.shots;
            let id = shots.now_or(game, cited)?;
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
        self.played(SEE, seeing, &context, ready, verb).await
    }

    #[tool(
        description = "Questions about the game's picture, answered in words by a vision model: now, saved as the run's next frame, or an earlier frame of this run by its id. Up to 8 questions a look: a yes or no question each, or one ending in `?:` for a few words (\"What does the prompt over A say?:\"). Ask about what is on screen: a text box or menu open, the words in it, a prompt, a chest's lid, where a thing is in the picture. The model misnames enemies: take their names from `around`. Answers true, false, words, or null where the model gave none, with the frame's id."
    )]
    async fn look(
        &self,
        Parameters(looking): Parameters<Looking>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |runner: &Runner, _: &Known, looking: Looking| {
            if !runner.eyes().looks() {
                let why = "this run's eyes are see: see shows the picture";
                return Err(Said::refused("not this run's eyes", why).into());
            }
            let Some(looker) = runner.looker.clone() else {
                let why = "this server has no vision model: use see";
                return Err(Said::refused("no eyes", why).into());
            };
            let Looking { questions, frame } = looking;
            if questions.is_empty() || questions.len() > QUESTIONS {
                let why = format!("ask 1 to {QUESTIONS} questions, not {}", questions.len());
                return Err(Said::refused("bad questions", why).into());
            }
            let cited = frame.map(|cited| runner.shots.cited(&cited)).transpose()?;
            Ok((looker, questions, cited))
        };
        let verb = |game: &mut dyn Play, runner: &Runner, ready: (Looker, Vec<String>, _)| {
            let (looker, questions, cited) = ready;
            let shots = &runner.shots;
            let id = shots.now_or(game, cited)?;
            Ok(looked(&looker, &questions, shots, id))
        };
        self.played(LOOK, looking, &context, ready, verb).await
    }

    #[tool(
        description = "Save the game's picture now as evidence called NAME, with a caption: a 900 px JPEG an answer or the report can point to. Answers with the frame's id and its path."
    )]
    async fn frame(
        &self,
        Parameters(framing): Parameters<Framing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |runner: &Runner, _: &Known, framing: Framing| {
            let name = &framing.name;
            let id = name
                .strip_prefix('f')
                .is_some_and(|n| n.parse::<u32>().is_ok());
            if !zootr::kept::plain(name) || id {
                let why =
                    format!("an evidence name is one plain word, not a frame's id: not {name:?}");
                return Err(Said::refused("bad name", why).into());
            }
            if runner.shots.named(name) {
                let why = format!("evidence is already called {name}: pick another name");
                return Err(Said::refused("name taken", why).into());
            }
            Ok(framing)
        };
        let verb = |game: &mut dyn Play, runner: &Runner, framing| {
            let Framing { name, caption } = framing;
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
        self.played(FRAME, framing, &context, ready, verb).await
    }

    #[tool(
        description = "Close what keeps the screen busy (text, a get, an event): press A until the screen is quiet, up to 12 times. Says whether it went quiet. One of the two acts a busy screen doesn't refuse, with press."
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
        self.played(DISMISS, Nothing {}, &context, |_, _, _| Ok(()), verb)
            .await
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
         begins with start NAME and ends with finish, giving the same NAME as its start. The \
         senses ({senses}) and answer work past the run's box. The acts ({acts}) don't, nor past the open question's minutes, nor while \
         the screen is busy after an act: {clears} go through a busy screen, and dismiss \
         closes it. apply is the one act that writes to the game. Every act saves a frame; an \
         answer cites frames.\n\n{CARD}"
    )
}

#[tool_handler(router = self.tools)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        Self::info()
    }
}

/// An argument as the library `read` it, or the refusal that it's a bad
/// `what`: the game is never reached.
fn argued<T>(what: &str, read: anyhow::Result<T>) -> Result<T, Box<Said>> {
    read.map_err(|e| Said::refused(&format!("bad {what}"), format!("{e:#}")).into())
}

/// A target as the library reads it, or the refusal that it's a bad
/// `what`.
fn targeted(what: &str, text: &str) -> Result<Target, Box<Said>> {
    argued(what, text.parse())
}

/// The library's typed refusal `refused`, as an answer.
fn typed(refused: impl std::error::Error + Send + Sync + 'static) -> Box<Said> {
    let said = Said::refusal(&refused.into());
    Box::new(said.expect("a typed refusal is worded"))
}

/// The answer a verb's typed `result` gives, `done` or not, as `outcome`
/// for the one line `why`: the result is the evidence, its lists of
/// changed values cut ([`crate::said::cut`]).
fn told(done: bool, outcome: &str, why: String, result: &impl Serialize) -> Said {
    let said = match done {
        true => Said::done(outcome, why),
        false => Said::gave_up(outcome, why),
    };
    let mut evidence = json!(result);
    crate::said::cut(&mut evidence);
    Said {
        evidence: Some(evidence),
        ..said
    }
}

/// The first line `result` says of itself.
fn first(result: &impl std::fmt::Display) -> String {
    let said = result.to_string();
    said.lines().next().unwrap_or_default().to_owned()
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
mod played;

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
        let mut played: Vec<_> = PLAYED
            .iter()
            .map(|t| t.name)
            .chain(["start", "finish"])
            .collect();
        played.sort();
        assert_eq!(
            names, played,
            "every tool on the game has its row, every row its tool"
        );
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
            dead: false,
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
                "dead": false,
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

    #[test]
    fn the_instructions_hold_the_card_and_fit_a_clients_limit() {
        let instructions = instructions();
        assert!(
            instructions.len() < 4096,
            "{} characters",
            instructions.len()
        );
        assert!(instructions.ends_with(CARD));
        let listed = |from: &str| {
            let rest = instructions.split(from).nth(1).unwrap();
            rest[..rest.find(')').unwrap()]
                .split(", ")
                .collect::<Vec<_>>()
        };
        let mut said = listed("The senses (");
        said.extend(listed("The acts ("));
        said.push("answer");
        said.sort();
        let mut rows: Vec<_> = PLAYED.iter().map(|t| t.name).collect();
        rows.sort();
        assert_eq!(said, rows, "every tool on the game once: {instructions}");
        for row in [
            "- Left stick: walk",
            "- LS click: nothing.",
            "the Slingshot, the Bow and the Boomerang fire when ZR is let go, a short tap included",
            "- In water: the stick follows the camera",
            "Hold A to dive: the on-screen prompt says E",
            "X dashes",
            "The Hookshot and the Longshot stay in aim once ZR is let go",
        ] {
            assert!(CARD.contains(row), "the card has no {row:?}");
        }
    }

    #[test]
    fn the_tool_list_matches_its_file() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(TOOLS);
        let tools = Server::tools().list_all();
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
