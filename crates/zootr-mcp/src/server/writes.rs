//! The acts that write to the game rather than play it: `apply` and
//! `play`.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use zootr_game::warp::Side;
use zootr_live::dev::{self, Applied, EventPlaying, Goal, Halted, NoSpot, Place, Started, event};
use zootr_services::config::TestSetup;

use super::{Server, Tool, first, graced, told, typed};
use crate::boxes::{BUSY_THEN, Role};
use crate::frame::Play;
use crate::run::Runner;
use crate::said::Said;
use crate::slot::Reached;
use crate::world::Known;

pub(super) const APPLY: Tool = played!(apply, Role::Act, graced(dev::APPLY));
/// `apply` of goals alone: they're read, so it's a sense.
const APPLY_GOALS: Tool = played!(apply, Role::Sense, None);
pub(super) const PLAY: Tool = played!(play, Role::Act, graced(event::BUDGET));

/// `apply`'s arguments: a start's setup, each field as a start file
/// writes it.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Applying {
    /// A map spot MAP/SPOT to teleport to last, as `find` of kind place
    /// gives it. For example `MAP/SPOT`.
    pub spawn: Option<String>,
    /// Items to give, one each, by the names `find` of kind item gives: a
    /// start's word, an item's name, or a progressive line's. For example
    /// `["bombs"]`.
    #[serde(default)]
    pub give: Vec<String>,
    /// GameData values to write, `NAME=VALUE`, each name as `find` of kind
    /// flag gives it. For example `["NAME=3"]`.
    #[serde(default)]
    pub defaults: Vec<String>,
    /// Quest steps to run, in order, `CHALLENGE=STEP`. For example
    /// `["CHALLENGE=Step02"]`.
    #[serde(default)]
    pub progress: Vec<String>,
    /// A thing the map Link lands on places, to warp beside once there:
    /// the spawn's map, or his own without a spawn. For example
    /// `NAME`.
    pub near: Option<String>,
    /// Which side of `near` to land on, front when left out. For example
    /// `back`.
    pub side: Option<Side>,
    /// The hour to set, 0 to 23. For example `21`.
    pub hour: Option<u32>,
    /// Goal lines: read before anything is written, and those that already
    /// hold are said. Alone, only read. `NAME=VALUE` (or `>`, `<`, `>=`,
    /// `<=`), or a goal. For example `["NAME=true", "NAME>=3",
    /// "beat:gohma"]`.
    #[serde(default)]
    pub goals: Vec<String>,
}

impl Applying {
    /// Whether it writes anything: goals are read, and a side with no near
    /// is a side of nothing.
    pub(super) fn writes(&self) -> bool {
        self.spawn.is_some()
            || !self.give.is_empty()
            || !self.defaults.is_empty()
            || !self.progress.is_empty()
            || self.near.is_some()
            || self.hour.is_some()
    }

    fn setup(self) -> TestSetup {
        TestSetup {
            spawn: self.spawn,
            give: self.give,
            defaults: self.defaults,
            progress: self.progress,
            near: self.near,
            side: self.side,
            hour: self.hour,
            goals: self.goals,
            ..TestSetup::default()
        }
    }
}

/// `play`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Playing {
    /// The event, by its flow's name, with Link as its starter. For example
    /// `EVENT`.
    pub event: String,
}

/// What `apply` was asked: a setup to write, or goals alone to read.
enum Asked {
    Setup(TestSetup),
    Goals(Vec<String>),
}

#[tool_router(router = writes, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Write a start's setup to the game: values, items, quest steps, the hour, then a teleport to SPAWN and a warp beside NEAR. Every name and value is checked first, and a setup with one bad line writes nothing and is refused with every bad line. Says what it did, and which goals held before it; goals alone are read, not written. A write that fails part way says what it wrote, the job that failed and those it never reached."
    )]
    async fn apply(
        &self,
        Parameters(applying): Parameters<Applying>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let tool = match applying.writes() {
            true => APPLY,
            false => APPLY_GOALS,
        };
        let ready = |_: &Runner, known: &Known, applying: Applying| {
            let writes = applying.writes();
            let setup = applying.setup();
            if !writes && setup.goals.is_empty() {
                let why = "give at least one field to write, or goals to read";
                return Err(Said::refused("nothing to apply", why).into());
            }
            match refusals(known, &setup) {
                bad if !bad.is_empty() => Err(bad_setup(bad).into()),
                _ if !writes => Ok(Asked::Goals(setup.goals)),
                _ => Ok(Asked::Setup(setup)),
            }
        };
        self.played(tool, applying, &context, ready, applied).await
    }

    #[tool(
        description = "Play an event of the game by its flow's name, with Link as its starter. A name no event of the installed seed's game has is refused with the events like it: `find` of kind event lists them. Says whether it started; the game may hold one back (a door not opened, a quest step not reached), and then names the events like it. An event bound to a room can crash the game when started from outside it: warp into the room first."
    )]
    async fn play(
        &self,
        Parameters(playing): Parameters<Playing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, known: &Known, playing: Playing| {
            if playing.event.trim().is_empty() {
                return Err(Said::refused("bad event", "give an event's name").into());
            }
            event::known(&playing.event, &known.events).map_err(typed)?;
            Ok(playing.event)
        };
        let verb = |game: Reached, _: &Runner, event: String| {
            Ok(started(&game.dev.play(game.reader.romfs(), &event)?))
        };
        self.reaching(PLAY, playing, &context, ready, verb).await
    }
}

/// Each bad line of `setup`, the game unread; a `near` with no spawn waits
/// for the verb.
fn refusals(known: &Known, setup: &TestSetup) -> Vec<String> {
    let checked = TestSetup {
        near: setup.near.clone().filter(|_| setup.spawn.is_some()),
        ..setup.clone()
    };
    let spawn = |spawn: &str| dev::known(&Place::parse(spawn)?, &known.places);
    let near = |looked: &TestSetup| match (&known.files, &looked.near) {
        (Some(files), _) => {
            let unread = || anyhow::bail!("Link's map is read once the game is reached");
            dev::near(files.romfs(), looked, unread)
        }
        (None, None) => Ok(None),
        (None, Some(near)) => {
            anyhow::bail!("the game's files aren't here to find a spot beside {near}")
        }
    };
    let mut bad = dev::refused(&known.gd, &checked, spawn, near);
    bad.extend(crate::start::beside(setup.near.as_deref(), setup.side).err());
    let worded = |e: &anyhow::Error| Said::refusal(e).map_or_else(|| format!("{e:#}"), |s| s.why);
    bad.iter().map(worded).collect()
}

/// A setup refused with every bad line.
fn bad_setup(bad: Vec<String>) -> Said {
    Said {
        evidence: Some(json!({ "refusals": bad })),
        ..Said::refused("bad setup", bad.join("; "))
    }
}

/// `apply`'s verb: goals alone read, or the near's spot found and then
/// the setup applied.
fn applied(game: &mut dyn Play, _: &Runner, asked: Asked) -> anyhow::Result<Said> {
    let setup = match asked {
        Asked::Goals(lines) => return Ok(goals_said(&game.goals(&lines)?)),
        Asked::Setup(setup) => setup,
    };
    let near = match game.beside(&setup) {
        Err(e) if e.downcast_ref::<NoSpot>().is_some() => {
            return Ok(bad_setup(vec![format!("{e:#}")]));
        }
        near => near?,
    };
    let applied = (game.reached()).and_then(|Reached { dev, gd, .. }| dev.apply(gd, &setup, near));
    match applied {
        Ok(applied) => Ok(apply_said(&applied)),
        Err(e) => halted(e),
    }
}

/// `apply`'s answer: what it did, and the goals that held before.
fn apply_said(applied: &Applied) -> Said {
    let mut why = format!("did {}: {}", applied.done.len(), applied.done.join("; "));
    if !applied.met_before.is_empty() {
        let held = applied.met_before.join(", ");
        why.push_str(&format!("; held before: {held}"));
    }
    told(true, "applied", why, applied)
}

/// A write that failed part way, given up with what it did and didn't. One
/// an event stopped says what to call; any other failure fails.
fn halted(e: anyhow::Error) -> anyhow::Result<Said> {
    let Some(halted) = e.downcast_ref::<Halted>() else {
        return Err(e);
    };
    let mut why = format!("{e:#}");
    if e.downcast_ref::<EventPlaying>().is_some() {
        why.push_str(&format!("; {BUSY_THEN}"));
    }
    Ok(told(false, "halted", why, halted))
}

/// Goals alone, as the game holds them: nothing written. One that couldn't
/// be read is neither held nor not.
fn goals_said(goals: &[Goal]) -> Said {
    let names = |met: bool| {
        let names: Vec<&str> = (goals.iter())
            .filter(|g| g.error.is_none() && g.met == met)
            .map(|g| g.name.as_str())
            .collect();
        match names.is_empty() {
            true => "none".to_owned(),
            false => names.join(", "),
        }
    };
    let mut why = format!("held: {}; not held: {}", names(true), names(false));
    for goal in goals {
        if let Some(error) = &goal.error {
            why.push_str(&format!("; not read: {} ({error})", goal.name));
        }
    }
    told(true, "goals read", why, &json!({ "goals": goals }))
}

/// `play`'s answer: done once the event started.
fn started(started: &Started) -> Said {
    let word = if started.started {
        "played"
    } else {
        "not started"
    };
    told(started.started, word, first(started), started)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::fake::Refusal;
    use crate::fake_world::{Client, FakeWorld, QUICK, call};
    use crate::server::played::{gated, playing, reached, unread};

    /// A setup the fake's names pass.
    fn good() -> Value {
        json!({
            "spawn": "FakeHill_Child/FakeSpot",
            "give": ["FakeSling"],
            "defaults": ["FakeFlag_Done=true"],
            "goals": ["FakeFlag_Done=true"],
            "hour": 21,
        })
    }

    /// Each act once, as a game with no parts takes it.
    fn acts() -> Vec<(&'static str, Value)> {
        vec![("apply", good()), ("play", json!({ "event": "FakeFlow" }))]
    }

    /// `args`' refusal, `outcome`, and its line, which names no command.
    async fn refused(client: &Client, world: &FakeWorld, args: Value, outcome: &str) -> Value {
        let said = unread(client, world, "apply", args, outcome).await;
        let why = said["why"].as_str().unwrap();
        assert!(!why.contains("zootr") && !why.contains('\n'), "{said}");
        said
    }

    #[test]
    fn a_goal_that_wasnt_read_is_said_as_neither_held_nor_not() {
        let goal = |name: &str, met, error: Option<&str>| Goal {
            name: name.into(),
            want: "1".into(),
            now: None,
            met,
            error: error.map(String::from),
        };
        let goals = [
            goal("FakeMet", true, None),
            goal("FakeUnmet", false, None),
            goal("FakeLost", false, Some("no entry")),
        ];
        assert_eq!(
            goals_said(&goals).why,
            "held: FakeMet; not held: FakeUnmet; not read: FakeLost (no entry)"
        );
    }

    #[tokio::test]
    async fn a_setup_with_any_bad_line_is_refused_whole_before_the_game_is_read() {
        let (client, world) = playing().await;
        for (args, outcome) in [
            (json!({}), "nothing to apply"),
            (json!({ "side": "back" }), "nothing to apply"),
            (
                json!({ "spawn": "FakeHill_Child/FakeNowhere" }),
                "bad setup",
            ),
            (json!({ "spawn": "FakeHill_Child" }), "bad setup"),
            (json!({ "defaults": ["FakeFlag_Done"] }), "bad setup"),
            (json!({ "defaults": ["FakeFlag_Done=7"] }), "bad setup"),
            (json!({ "defaults": ["FakeFlag_Gone=true"] }), "bad setup"),
            (json!({ "progress": ["FakeQuest"] }), "bad setup"),
            (json!({ "hour": 24 }), "bad setup"),
            (json!({ "goals": ["FakeFlag_Gone=true"] }), "bad setup"),
            (json!({ "side": "back", "hour": 3 }), "bad setup"),
            (
                json!({ "spawn": "FakeHill_Child/FakeSpot", "near": "FakeSign" }),
                "bad setup",
            ),
        ] {
            refused(&client, &world, args, outcome).await;
        }
        let mixed = json!({
            "defaults": ["FakeFlag_Done=true", "FakeFlag_Gone=true"],
            "give": ["FakeThing"],
            "hour": 30,
        });
        let said = refused(&client, &world, mixed, "bad setup").await;
        let refusals = said["evidence"]["refusals"].as_array().unwrap();
        assert_eq!(
            refusals.len(),
            3,
            "every bad line, the good one not: {said}"
        );
        let spawn = json!({ "spawn": "FakeHill_Child/FakeNowhere", "hour": 25 });
        let said = refused(&client, &world, spawn, "bad setup").await;
        let refusals = said["evidence"]["refusals"].as_array().unwrap();
        assert_eq!(refusals.len(), 2, "both bad lines: {said}");
        assert!(
            refusals[0]
                .as_str()
                .unwrap()
                .contains("isn't an arrival point"),
            "the spawn worded as warp words it: {said}"
        );
        let (tool, args) = acts().remove(0);
        let first = call(&client, tool, args).await;
        assert_eq!(first["frame"], "f001", "no refusal took a frame: {first}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_give_takes_a_name_find_lists_and_refuses_a_made_up_one_with_the_closest() {
        let (client, world) = playing().await;
        let made_up = json!({ "give": ["FakeSlingz"] });
        let said = refused(&client, &world, made_up, "bad setup").await;
        assert_eq!(
            said["why"],
            "FakeSlingz isn't an item Link can be given. Closest: FakeSling. `find` of kind item \
             lists the names it takes"
        );
        reached(&call(&client, "apply", json!({ "give": ["FakeSling"] })).await);
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_near_the_map_doesnt_place_is_refused_after_one_read_with_nothing_written() {
        use std::sync::atomic::Ordering::SeqCst;
        let (client, world) = playing().await;
        let said = call(&client, "apply", json!({ "near": "FakeSignpost" })).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("bad setup")),
            "{said}"
        );
        assert!(
            said["why"]
                .as_str()
                .unwrap()
                .contains("places no FakeSignpost"),
            "{said}"
        );
        assert!(said.get("frame").is_none(), "{said}");
        assert_eq!(world.fakes.reaches.load(SeqCst), 0, "nothing was written");
        reached(&call(&client, "apply", json!({ "near": "FakeSign" })).await);
        world.fakes.losing_the_map();
        let lost = call(&client, "apply", json!({ "near": "FakeSign" })).await;
        assert_eq!(
            (&lost["kind"], &lost["outcome"], &lost["why"]),
            (
                &json!("gave up"),
                &json!("failed"),
                &json!("the fake map was lost")
            ),
            "a lost read is that error: {lost}"
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn goals_alone_are_read_and_nothing_written() {
        let (client, world) = playing().await;
        let goals = json!({ "goals": ["FakeFlag_Done=true", "FakeFlag_Done=false"] });
        let said = call(&client, "apply", goals).await;
        assert_eq!(
            (&said["kind"], &said["outcome"], &said["why"]),
            (
                &json!("done"),
                &json!("goals read"),
                &json!("held: FakeFlag_Done; not held: FakeFlag_Done")
            ),
            "{said}"
        );
        assert_eq!(said["evidence"]["goals"][0]["met"], true, "{said}");
        let reaches = world
            .fakes
            .reaches
            .load(std::sync::atomic::Ordering::SeqCst);
        assert_eq!(reaches, 0, "nothing was written");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn goals_alone_are_read_past_the_box_and_on_a_busy_screen() {
        let goals = || json!({ "goals": ["FakeFlag_Done=true"] });
        let (client, world) = playing().await;
        world.pass(QUICK.minute * 20);
        let said = call(&client, "apply", goals()).await;
        assert_eq!(said["outcome"], "goals read", "{said}");
        client.cancel().await.unwrap();
        let (client, world) = playing().await;
        world.fakes.opening(true);
        let said = call(&client, "apply", goals()).await;
        assert_eq!(said["outcome"], "goals read", "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_write_that_fails_part_way_says_what_it_wrote() {
        let (client, world) = playing().await;
        world.fakes.refusing(Halted {
            done: vec!["set FakeFlag_Done=true".into()],
            failed: "give FakeSling".into(),
            unreached: vec![
                "set the hour to 21".into(),
                "go to FakeHill_Child/FakeSpot".into(),
            ],
        });
        let said = call(&client, "apply", good()).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("halted")),
            "{said}"
        );
        assert_eq!(
            said["why"],
            "did 1 of 4, then give FakeSling failed: the fake grant was lost"
        );
        let evidence = &said["evidence"];
        assert_eq!(evidence["done"], json!(["set FakeFlag_Done=true"]));
        assert_eq!(evidence["failed"], "give FakeSling");
        assert_eq!(evidence["unreached"].as_array().unwrap().len(), 2);
        assert!(said["frame"].is_string(), "a write saves its frame: {said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_write_an_event_stopped_says_what_to_call() {
        let (client, world) = playing().await;
        let halted = Halted {
            done: vec![],
            failed: "give FakeSling".into(),
            unreached: vec!["set the hour to 21".into()],
        };
        world.fakes.refusing(Refusal::Playing(halted));
        let said = call(&client, "apply", good()).await;
        assert_eq!(
            said["why"],
            format!("did 0 of 2, then give FakeSling failed: an event is playing; {BUSY_THEN}"),
            "{said}"
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn play_refuses_an_event_the_game_has_none_of_before_it_is_read() {
        let (client, world) = playing().await;
        for (event, outcome) in [(" ", "bad event"), ("FakeFlows", "unknown event")] {
            let args = json!({ "event": event });
            unread(&client, &world, "play", args, outcome).await;
        }
        let args = json!({ "event": "FakeFlowz" });
        let said = unread(&client, &world, "play", args, "unknown event").await;
        assert_eq!(said["evidence"]["like"], json!(["FakeFlow"]), "{said}");
        assert_eq!(
            said["why"],
            "FakeFlowz is no event the game starts by name. Like it: FakeFlow. `find` of kind \
             event lists them"
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn each_act_reaches_the_game_unless_the_box_is_over_or_the_screen_busy() {
        gated(&acts()).await;
    }

    #[test]
    fn apply_says_what_it_did_and_the_goals_that_held_before() {
        let applied = Applied {
            done: vec![
                "set FakeFlag_Done=true".into(),
                "sent to FakeHill_Child/FakeSpot".into(),
            ],
            met_before: vec!["FakeFlag_Done".into()],
        };
        let said = apply_said(&applied);
        assert_eq!(
            (said.kind, said.outcome.as_str(), said.why.as_str()),
            (
                crate::Kind::Done,
                "applied",
                "did 2: set FakeFlag_Done=true; sent to FakeHill_Child/FakeSpot; held before: \
                 FakeFlag_Done"
            )
        );
        assert_eq!(said.evidence.unwrap()["held"], json!(["FakeFlag_Done"]));
    }

    #[test]
    fn play_is_done_once_the_event_started_and_offers_those_like_it_when_not() {
        let start = |started, like: &[&str]| Started {
            event: "FakeFlow".into(),
            started,
            like: like.iter().map(|l| l.to_string()).collect(),
        };
        let played = started(&start(true, &[]));
        assert_eq!(
            (played.kind, played.outcome.as_str(), played.why.as_str()),
            (crate::Kind::Done, "played", "played FakeFlow")
        );
        let held = started(&start(false, &["FakeFlows"]));
        assert_eq!(
            (held.kind, held.outcome.as_str()),
            (crate::Kind::GaveUp, "not started")
        );
        assert!(!held.why.contains('\n'), "{held}");
        assert_eq!(held.evidence.unwrap()["like"], json!(["FakeFlows"]));
    }
}
