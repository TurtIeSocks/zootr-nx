//! The acts that write to the game rather than play it: `apply` and
//! `play`.

use anyhow::{anyhow, bail};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use zootr::config::TestSetup;
use zootr::warp::Side;
use zootr_live::dev::{self, Applied, Place, Started, event};

use super::{Server, Tool, first, graced, told};
use crate::boxes::Role;
use crate::run::Runner;
use crate::said::Said;
use crate::slot::Reached;
use crate::world::Known;

pub(super) const APPLY: Tool = played!(apply, Role::Act, graced(dev::APPLY));
pub(super) const PLAY: Tool = played!(play, Role::Act, graced(event::BUDGET));

/// `apply`'s arguments: a start's setup, each field as a start file
/// writes it.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Applying {
    /// A map spot MAP/SPOT to teleport to last, as `find` of kind place
    /// gives it. For example `MAP/SPOT`.
    pub spawn: Option<String>,
    /// Items to give, one each, by the names `find` of kind item gives.
    /// For example `["ITEM"]`.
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
    /// `NAME=VALUE` goals: read before anything is written, and those that
    /// already hold are said. For example `["NAME=true"]`.
    #[serde(default)]
    pub goals: Vec<String>,
}

impl Applying {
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

#[tool_router(router = writes, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Write a start's setup to the game: values, items, quest steps, the hour, then a teleport to SPAWN and a warp beside NEAR. The one tool that writes. Every name and value is checked first, and a setup with one bad line writes nothing and is refused with every bad line. Says what it did, and which goals held before it."
    )]
    async fn apply(
        &self,
        Parameters(applying): Parameters<Applying>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, known: &Known, applying: Applying| {
            let setup = applying.setup();
            if setup.is_empty() {
                return Err(Said::refused("nothing to apply", "give at least one field").into());
            }
            match refusals(known, &setup) {
                bad if bad.is_empty() => Ok(setup),
                bad => Err(bad_setup(bad).into()),
            }
        };
        self.reaching(APPLY, applying, &context, ready, applied)
            .await
    }

    #[tool(
        description = "Play an event of the game by its flow's name, with Link as its starter. Says whether it started; the game may hold one back (a door not opened, a quest step not reached), and then names the events like it."
    )]
    async fn play(
        &self,
        Parameters(playing): Parameters<Playing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, playing: Playing| match playing.event.trim() {
            "" => Err(Said::refused("bad event", "give an event's name").into()),
            _ => Ok(playing.event),
        };
        let verb = |game: Reached, _: &Runner, event: String| {
            Ok(started(&game.dev.play(game.reader.romfs(), &event)?))
        };
        self.reaching(PLAY, playing, &context, ready, verb).await
    }
}

/// The library's refusal of each bad line of `setup`, by the run's names
/// and map spots, the game unread. A `near` with no spawn is looked for
/// in the verb, as only the game says which map Link is on.
fn refusals(known: &Known, setup: &TestSetup) -> Vec<String> {
    let checked = TestSetup {
        near: setup.near.clone().filter(|_| setup.spawn.is_some()),
        ..setup.clone()
    };
    // A spawn no exit arrives at, worded as `warp` words it.
    let spawn = |spawn: &str| {
        let arrives = dev::known(&Place::parse(spawn)?, &known.places);
        arrives.map_err(|e| Said::refusal(&e).map_or(e, |said| anyhow!(said.why)))
    };
    let near = |looked: &TestSetup| match (&known.files, &looked.near) {
        (Some(files), _) => {
            let unread = || bail!("Link's map is read once the game is reached");
            dev::near(files.romfs(), looked, unread)
        }
        (None, None) => Ok(None),
        (None, Some(near)) => bail!("the game's files aren't here to find a spot beside {near}"),
    };
    dev::refused(&known.gd, &checked, spawn, near)
}

/// A setup refused with every bad line.
fn bad_setup(bad: Vec<String>) -> Said {
    Said {
        evidence: Some(json!({ "refusals": bad })),
        ..Said::refused("bad setup", bad.join("; "))
    }
}

/// `apply`'s verb: the spot beside a `near` found on Link's map when
/// there is no spawn, the one read before anything is written, then the
/// setup applied.
fn applied(game: Reached, _: &Runner, setup: TestSetup) -> anyhow::Result<Said> {
    let Reached {
        dev, reader, gd, ..
    } = game;
    let map = match (&setup.near, &setup.spawn) {
        (Some(_), None) => Some(dev.state()?.map),
        _ => None,
    };
    let near = dev::near(reader.romfs(), &setup, || {
        map.ok_or_else(|| anyhow!("no map was read"))
    });
    let near = match near {
        Ok(near) => near,
        Err(e) => return Ok(bad_setup(vec![format!("{e:#}")])),
    };
    Ok(apply_said(&dev.apply(gd, &setup, near)?))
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
    use crate::fake_world::{Client, QUICK, call};
    use crate::server::played::{playing, reached, unread};

    /// A setup the fake's names pass.
    fn good() -> Value {
        json!({
            "spawn": "FakeHill_Child/FakeSpot",
            "defaults": ["FakeFlag_Done=true"],
            "goals": ["FakeFlag_Done=true"],
            "hour": 21,
        })
    }

    /// Each act once on a game with no parts: both reach it.
    async fn acted(client: &Client) -> Vec<Value> {
        let mut said = vec![];
        for (tool, args) in [("apply", good()), ("play", json!({ "event": "FakeFlow" }))] {
            said.push(call(client, tool, args).await);
        }
        said
    }

    #[tokio::test]
    async fn a_setup_with_any_bad_line_is_refused_whole_before_the_game_is_read() {
        let (client, world) = playing().await;
        for (args, outcome) in [
            (json!({}), "nothing to apply"),
            (
                json!({ "spawn": "FakeHill_Child/FakeNowhere" }),
                "bad setup",
            ),
            (json!({ "spawn": "FakeHill_Child" }), "bad setup"),
            (json!({ "give": ["FakeThing"] }), "bad setup"),
            (json!({ "defaults": ["FakeFlag_Done"] }), "bad setup"),
            (json!({ "defaults": ["FakeFlag_Done=7"] }), "bad setup"),
            (json!({ "defaults": ["FakeFlag_Gone=true"] }), "bad setup"),
            (json!({ "progress": ["FakeQuest"] }), "bad setup"),
            (json!({ "hour": 24 }), "bad setup"),
            (json!({ "goals": ["FakeFlag_Gone=true"] }), "bad setup"),
            (
                json!({ "spawn": "FakeHill_Child/FakeSpot", "near": "FakeSign" }),
                "bad setup",
            ),
        ] {
            let said = unread(&client, &world, "apply", args, outcome).await;
            let why = said["why"].as_str().unwrap();
            assert!(!why.contains("zootr") && !why.contains('\n'), "{said}");
        }
        let mixed = json!({
            "defaults": ["FakeFlag_Done=true", "FakeFlag_Gone=true"],
            "give": ["FakeThing"],
            "hour": 30,
        });
        let said = unread(&client, &world, "apply", mixed, "bad setup").await;
        let refusals = said["evidence"]["refusals"].as_array().unwrap();
        assert_eq!(
            refusals.len(),
            3,
            "every bad line, the good one not: {said}"
        );
        unread(
            &client,
            &world,
            "play",
            json!({ "event": " " }),
            "bad event",
        )
        .await;
        let said = call(&client, "apply", json!({ "near": "FakeSign" })).await;
        reached(&said);
        assert_eq!(said["frame"], "f001", "no refusal took a frame: {said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn each_act_reaches_the_game_and_its_answer_gives_its_frame() {
        let (client, _world) = playing().await;
        let said = acted(&client).await;
        for (said, frame) in said.iter().zip(["f001", "f002"]) {
            reached(said);
            assert_eq!(said["frame"], frame, "{said}");
        }
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn past_the_box_and_on_a_busy_screen_both_are_refused() {
        let (client, world) = playing().await;
        world.fakes.opening(true);
        let busy = call(&client, "play", json!({ "event": "FakeFlow" })).await;
        assert_eq!(busy["open"], true, "{busy}");
        for said in acted(&client).await {
            assert_eq!(said["outcome"], "screen busy", "{said}");
        }
        world.pass(QUICK.minute * 20);
        for said in acted(&client).await {
            assert_eq!(said["outcome"], "box over", "{said}");
        }
        client.cancel().await.unwrap();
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
