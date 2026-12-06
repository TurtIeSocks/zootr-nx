//! The acts that move Link through the library: `warp`, `go` and `use`.

use std::fmt;
use std::path::Path;

use anyhow::anyhow;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zootr::warp::Placement;
use zootr::world::Era;
use zootr_live::dev::arrive::{self, Landing, To};
use zootr_live::dev::stand::WarpSpot;
use zootr_live::dev::{self, Dev, hold};
use zootr_live::nav::act::Used;
use zootr_live::nav::drive::{self, Drive};
use zootr_live::nav::graph::Graph;
use zootr_live::nav::route::{self, NoRoute};
use zootr_live::nav::sink;
use zootr_live::nav::touched::{self, Touched};
use zootr_live::nav::went::{Done, Went};
use zootr_live::play::Native;
use zootr_live::target::Target;

use super::{Server, Tool, argued, first, graced, told};
use crate::boxes::Role;
use crate::run::Runner;
use crate::said::{Link, Said};
use crate::shots::landed;
use crate::slot::{Reached, shoot};
use crate::world::Known;

pub(super) const WARP: Tool = played!(warp, Role::Act, graced(arrive::BUDGET));
pub(super) const GO: Tool = played!(go, Role::Act, graced(drive::BUDGET));
/// `go` with `plan`, which moves nothing.
const GO_PLAN: Tool = played!(go, Role::Sense, None);
pub(super) const USE: Tool = played!(use_it as "use", Role::Act, graced(touched::BUDGET));

/// `warp`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Warping {
    /// Where to: a map spot MAP/SPOT, as `find` of kind place gives it, or
    /// a target of Link's map: a placement's hash, a point `x,y,z` or a
    /// name it places once. For example `-40,118,20`.
    pub to: String,
    /// Where by a thing Link lands, `auto` when left out. For example
    /// `front`.
    pub side: Option<WarpSpot>,
    /// The age to arrive as, his own when left out: a map spot switches
    /// first when its map is the other age's. For example `adult`.
    pub age: Option<Era>,
    /// GameData values written before the warp and all through its load:
    /// `NAME=VALUE`, or a bare NAME for true, each name as `find` of kind
    /// flag gives it. For example `["NAME=3"]`.
    #[serde(default)]
    pub hold: Vec<String>,
}

/// `go`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Going {
    /// A placement of Link's map: its hash, as `around` or `find` gives it,
    /// or a name it places once. For example `"12345678901234567890"`.
    pub target: String,
    /// Then use it, once there, as `use` does. For example `true`.
    #[serde(default, rename = "use")]
    pub then_use: bool,
    /// With no route, warp beside it instead and say `warped`. For example
    /// `true`.
    #[serde(default)]
    pub warp: bool,
    /// The route alone, Link left where he stands: a sense, with neither
    /// `use` nor `warp`. For example `true`.
    #[serde(default)]
    pub plan: bool,
}

/// `use`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Using {
    /// A placement of Link's map: its hash, as `around` or `find` gives it,
    /// or a name it places once. For example `"12345678901234567890"`.
    pub target: String,
}

#[tool_router(router = acts, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Move Link at once: to a map spot MAP/SPOT (switching age first when the place is the other age's), or beside a target of his map at SIDE. HOLD's values are written before and all through the load. Says where he landed and whether that is in bounds."
    )]
    async fn warp(
        &self,
        Parameters(warping): Parameters<Warping>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, known: &Known, warping: Warping| {
            let to = argued("destination", warping.to.parse::<To>())?;
            if let To::Place(place) = &to
                && let Err(e) = dev::known(place, &known.places)
            {
                let why = || Said::refused("unknown place", format!("{e:#}"));
                return Err(Said::refusal(&e).unwrap_or_else(why).into());
            }
            argued("hold", hold::named(&known.gd, &warping.hold))?;
            Ok((to, warping))
        };
        let verb = |game: Reached, _: &Runner, (to, warping): (To, Warping)| {
            let side = warping.side.map(Into::into).unwrap_or_default();
            let (age, hold) = (warping.age, &warping.hold);
            let arrived = arrive::arrive(game.dev, game.reader, &to, None, side, age, hold)?;
            let went = arrived.went.or(arrived.beside.as_ref().map(|b| b.done));
            let (link, verdict) = match &arrived.landed {
                Landing::Read(at) => (Some(Link::placed(at)), at.verdict.to_string()),
                Landing::Unread(verdict) => (None, verdict.to_string()),
            };
            let why = format!("{}; {verdict}", first(&arrived));
            Ok(Said {
                link,
                ..told(true, went.unwrap_or("arrived"), why, &arrived)
            })
        };
        self.reaching(WARP, warping, &context, ready, verb).await
    }

    #[tool(
        description = "Walk Link to a placement of his map, then use it with USE (as `use` does, its frame the same), or warp beside it with WARP when there is no route. Says `arrived` or `warped`, or why the walk stopped: no route, blocked, left map, event, voided out or budget. With PLAN, only the route, and Link stays: a sense."
    )]
    async fn go(
        &self,
        Parameters(going): Parameters<Going>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let tool = match going.plan {
            true => GO_PLAN,
            false => GO,
        };
        let ready = |_: &Runner, _: &Known, going: Going| {
            if going.plan && (going.then_use || going.warp) {
                let why = "a plan moves nothing: it takes neither use nor warp";
                return Err(Said::refused("bad plan", why).into());
            }
            Ok((argued("target", going.target.parse::<Target>())?, going))
        };
        self.reaching(tool, going, &context, ready, gone).await
    }

    #[tool(
        name = "use",
        description = "Use a placement of Link's map the way its kind takes: a pickup is collected, anything else walked to and used (opened, talked, entered, broke, took). What it opened is closed before the flags are read, and the act's frame is saved while it is open: a chest's once its get window is up. Says which way it took, the flags that moved, and the named values that moved with a count of the unnamed."
    )]
    async fn use_it(
        &self,
        Parameters(using): Parameters<Using>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready =
            |_: &Runner, _: &Known, using: Using| argued("target", using.target.parse::<Target>());
        self.reaching(USE, using, &context, ready, used).await
    }
}

/// `go`'s verb: the route alone, or the walk, then with `use` the server's
/// own use once Link is near, its frame taken as `use`'s is.
fn gone(game: Reached, runner: &Runner, (target, going): (Target, Going)) -> anyhow::Result<Said> {
    let Reached {
        dev,
        reader,
        gd,
        input,
        deadline,
    } = game;
    let (romfs, dump) = (reader.romfs(), reader.game());
    let hash = target.hash(dev, romfs)?;
    if going.plan {
        return match route::read(dev, romfs, dump, hash) {
            Ok(plan) => Ok(told(true, "planned", first(&plan), &plan)),
            Err(e) if e.is::<NoRoute>() => Ok(Said::gave_up("no route", format!("{e:#}"))),
            Err(e) => Err(e),
        };
    }
    let how = drive::How {
        then_use: going.then_use,
        warp: going.warp,
        budget: drive::BUDGET,
    };
    let mut turn = None;
    let using =
        |drive: &mut Drive<'_, Dev, Native>, graph: &Graph, placement: &Placement, under| {
            if under {
                return beneath(runner, &mut turn, drive, (gd, graph, placement), deadline);
            }
            let opened = |input: &mut Native| {
                turn.get_or_insert_with(|| runner.shots.taken_by(|to| shoot(input, deadline, to)));
                Ok(())
            };
            let target = Target::from(hash);
            let touched = touched::touched(
                dev,
                gd,
                &mut *drive.input,
                (romfs, dump),
                &target,
                None,
                opened,
            )?;
            Ok(Use::Touched(touched))
        };
    let (went, used) = drive::go_using(dev, input, romfs, dump, hash, &how, using)?;
    Ok(Said {
        frame: turn.and_then(Result::ok),
        ..walked(Walked { went, used })
    })
}

/// The drive's own use of `placement` under water, its picture saved as
/// the act's frame in `turn`.
fn beneath(
    runner: &Runner,
    turn: &mut Option<anyhow::Result<String>>,
    drive: &mut Drive<'_, Dev, Native>,
    (gd, graph, placement): (&zootr::gamedata::GameData, &Graph, &Placement),
    deadline: &zootr_live::live::Deadline,
) -> anyhow::Result<Use> {
    let mut used = None;
    let shot = |to: &Path| {
        let done = sink::touch_under(drive, gd, graph, placement, to.to_path_buf());
        let saved = match (&done, to.exists()) {
            (Ok(_), true) => landed(to, deadline),
            _ => Err(anyhow!("the use under water saved no picture")),
        };
        used = Some(done);
        saved
    };
    let frame = runner.shots.taken_by(shot);
    match used {
        Some(done) => {
            *turn = Some(frame);
            Ok(Use::Under(done?))
        }
        None => Err(frame.expect_err("no frame without its use")),
    }
}

/// `use`'s verb: the act's frame saved in the turn the use gives while
/// what it opened is open, else as the act ends.
fn used(game: Reached, runner: &Runner, target: Target) -> anyhow::Result<Said> {
    let Reached {
        dev,
        reader,
        gd,
        input,
        deadline,
    } = game;
    let mut turn = None;
    let opened = |input: &mut Native| {
        turn.get_or_insert_with(|| runner.shots.taken_by(|to| shoot(input, deadline, to)));
        Ok(())
    };
    let files = (reader.romfs(), reader.game());
    let touched = touched::touched(dev, gd, input, files, &target, None, opened)?;
    Ok(Said {
        frame: turn.and_then(Result::ok),
        ..touch(&touched)
    })
}

/// `use`'s answer: done as the word of what it came to, else given up as
/// nothing.
fn touch(touched: &Touched) -> Said {
    let outcome = touched.outcome.map_or("nothing".into(), |o| o.to_string());
    let mut said = told(touched.outcome.is_some(), &outcome, first(touched), touched);
    if let Some(evidence) = &mut said.evidence {
        cut(evidence);
    }
    said
}

/// What `go` used once Link was near: the use `use` makes, or under water
/// the drive's own.
#[derive(Serialize)]
#[serde(untagged)]
enum Use {
    Touched(Touched),
    Under(Used),
}

/// `go`'s walk, and the use after it when asked.
#[derive(Serialize)]
struct Walked {
    #[serde(flatten)]
    went: Went,
    #[serde(skip_serializing_if = "Option::is_none")]
    used: Option<Use>,
}

impl fmt::Display for Walked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.went)?;
        match &self.used {
            Some(Use::Touched(touched)) => write!(f, ", then {}", first(touched)),
            Some(Use::Under(used)) => write!(f, ", then {}", first(used)),
            None => Ok(()),
        }
    }
}

/// `go`'s answer: done as `arrived` or `warped`, else given up as why the
/// walk stopped.
fn walked(mut walked: Walked) -> Said {
    // The drive's own picture is the act's frame, not a file to point to.
    if let Some(Use::Under(used)) = &mut walked.used {
        used.shot = None;
    }
    let went = &walked.went;
    let outcome = match (went.result, went.reason) {
        (Done::GaveUp, Some(reason)) => reason.to_string(),
        (done, _) => done.to_string(),
    };
    let mut said = told(
        went.result != Done::GaveUp,
        &outcome,
        first(&walked),
        &walked,
    );
    if let Some(evidence) = &mut said.evidence {
        cut(evidence);
    }
    said
}

/// `evidence` with each list of values that changed cut to those with a
/// name, the unnamed counted beside it: a player reads no hash.
fn cut(evidence: &mut Value) {
    match evidence {
        Value::Object(fields) => {
            if let Some(Value::Array(changed)) = fields.get_mut("changed") {
                let all = changed.len();
                changed.retain(|line| line.as_str().is_some_and(|line| !line.starts_with('#')));
                let unnamed = all - changed.len();
                fields.insert("unnamed".into(), unnamed.into());
            }
            fields.values_mut().for_each(cut);
        }
        Value::Array(items) => items.iter_mut().for_each(cut),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use zootr_live::dev::collect::Collected;
    use zootr_live::nav::act::{Touch, Used};
    use zootr_live::nav::touched::{Outcome, Way};
    use zootr_live::nav::went::{Reason, Went};
    use zootr_live::target::Refused;

    use super::*;
    use crate::fake_world::{QUICK, call};
    use crate::server::played::{playing, reached, unread};

    /// A placement hash past what a client reads as a number exactly.
    const HASH: u64 = 0xfa4e_0000_0000_0001;

    /// Each act once on a game with no parts: all three reach it.
    async fn acted(client: &crate::fake_world::Client) -> Vec<Value> {
        let mut said = vec![];
        for (tool, args) in [
            ("warp", json!({ "to": "FakeHill_Child/FakeSpot" })),
            ("go", json!({ "target": "FakeDoor" })),
            ("use", json!({ "target": "1,2,3" })),
        ] {
            said.push(call(client, tool, args).await);
        }
        said
    }

    #[tokio::test]
    async fn a_bad_argument_is_refused_before_the_game_is_read_and_saves_no_frame() {
        let (client, world) = playing().await;
        for (tool, args, outcome) in [
            (
                "warp",
                json!({ "to": "FakeHill_Child/" }),
                "bad destination",
            ),
            ("warp", json!({ "to": " " }), "bad destination"),
            (
                "warp",
                json!({ "to": "FakeHill_Child/FakeNowhere" }),
                "unknown place",
            ),
            (
                "warp",
                json!({ "to": "1,2,3", "hold": ["FakeFlag_Done", "FakeFlag_Gone"] }),
                "bad hold",
            ),
            (
                "warp",
                json!({ "to": "FakeHill_Child/FakeSpot", "hold": ["FakeFlag_Done=7"] }),
                "bad hold",
            ),
            ("go", json!({ "target": "" }), "bad target"),
            (
                "go",
                json!({ "target": "FakeDoor", "plan": true, "use": true }),
                "bad plan",
            ),
            (
                "go",
                json!({ "target": "FakeDoor", "plan": true, "warp": true }),
                "bad plan",
            ),
            ("use", json!({ "target": " " }), "bad target"),
        ] {
            unread(&client, &world, tool, args, outcome).await;
        }
        let first = acted(&client).await;
        assert_eq!(
            first[0]["frame"], "f001",
            "no refusal took a frame: {}",
            first[0]
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn each_act_reaches_the_game_and_its_answer_gives_its_frame() {
        let (client, _world) = playing().await;
        let said = acted(&client).await;
        for (said, frame) in said.iter().zip(["f001", "f002", "f003"]) {
            reached(said);
            assert_eq!(said["frame"], frame, "{said}");
        }
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_target_the_library_refuses_is_refused_with_its_list_and_saves_no_frame() {
        let (client, world) = playing().await;
        world.fakes.refusing(Refused::Unplaced {
            target: "FakeDoor".into(),
            map: "FakeHill_Child".into(),
            nearest: vec!["FakeDoorway".into()],
        });
        for (tool, args) in [
            ("go", json!({ "target": "FakeDoor" })),
            ("use", json!({ "target": "FakeDoor" })),
        ] {
            let said = call(&client, tool, args).await;
            assert_eq!(
                (&said["kind"], &said["outcome"]),
                (&json!("refused"), &json!("unplaced")),
                "{said}"
            );
            assert_eq!(
                said["evidence"]["nearest"],
                json!(["FakeDoorway"]),
                "{said}"
            );
            assert!(
                said.get("frame").is_none() && said.get("link").is_none(),
                "{said}"
            );
        }
        world.fakes.refusing(arrive::Refused::OtherAge {
            target: "FakeDoor".into(),
            age: Era::Child,
            asked: Era::Adult,
        });
        let said = call(&client, "warp", json!({ "to": "FakeDoor", "age": "adult" })).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("other age")),
            "{said}"
        );
        assert!(said.get("frame").is_none(), "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn past_the_box_acts_are_refused_and_a_plan_answers() {
        let (client, world) = playing().await;
        world.pass(QUICK.minute * 20);
        for said in acted(&client).await {
            assert_eq!(said["outcome"], "box over", "{said}");
        }
        let plan = json!({ "target": "FakeDoor", "plan": true });
        reached(&call(&client, "go", plan).await);
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_busy_screen_refuses_the_acts_and_lets_a_plan_through() {
        let (client, world) = playing().await;
        world.fakes.opening(true);
        let busy = call(&client, "warp", json!({ "to": "FakeHill_Child/FakeSpot" })).await;
        assert_eq!(busy["open"], true, "{busy}");
        for said in acted(&client).await {
            assert_eq!(said["outcome"], "screen busy", "{said}");
        }
        let plan = json!({ "target": "FakeDoor", "plan": true });
        reached(&call(&client, "go", plan).await);
        client.cancel().await.unwrap();
    }

    fn went(result: Done, reason: Option<Reason>) -> Went {
        Went {
            result,
            reason,
            secs: 1.5,
            legs: 2,
            left: Some(4.0),
        }
    }

    #[test]
    fn go_says_why_the_walk_stopped_and_no_file_of_the_server() {
        let used = Used {
            name: "FakeChest".into(),
            hash: Some(HASH),
            result: Touch::Nothing,
            went: went(Done::Arrived, None),
            hurt: None,
            side: None,
            shot: Some("fake/use.png".into()),
            reached: true,
        };
        let gone = Walked {
            went: went(Done::GaveUp, Some(Reason::NoRoute)),
            used: Some(Use::Under(used)),
        };
        let said = walked(gone).result().structured_content.unwrap();
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("no route"))
        );
        assert!(!said["why"].as_str().unwrap().contains('\n'), "{said}");
        let used = &said["evidence"]["used"];
        assert_eq!(used["hash"], HASH.to_string(), "{said}");
        assert_eq!(used["shot"], Value::Null, "{said}");
        let touched = Use::Touched(touched(Some(Outcome::Opened)));
        let arrived = walked(Walked {
            went: went(Done::Arrived, None),
            used: Some(touched),
        });
        assert_eq!(arrived.outcome, "arrived");
        let then = format!(", then FakeRupee {HASH}: opened, by collect");
        assert!(arrived.why.ends_with(&then), "{arrived}");
        let evidence = arrived.evidence.unwrap();
        assert_eq!(evidence["used"]["changed"], json!(["FakeRupees 0 -> 20"]));
        assert_eq!(evidence["used"]["unnamed"], 1);
        let arrived = walked(Walked {
            went: went(Done::Warped, None),
            used: None,
        });
        assert_eq!(
            (arrived.kind, arrived.outcome.as_str()),
            (crate::Kind::Done, "warped")
        );
    }

    /// A collect of a rupee that came to `outcome`, with one named value and
    /// one unnamed that moved.
    fn touched(outcome: Option<Outcome>) -> Touched {
        let changed = vec![
            "FakeRupees 0 -> 20".to_owned(),
            "#63696a32 40513 -> 40113 bytes, changed at 25,26".to_owned(),
        ];
        Touched {
            name: "FakeRupee".into(),
            hash: HASH,
            way: Way::Collect(Collected {
                hash: HASH,
                name: "FakeRupee".into(),
                at: [1.0, 2.0, 3.0],
                tries: vec![],
                gone: outcome.is_some(),
                flags: vec!["FakeRupee_Got false -> true".into()],
                changed: changed.clone(),
                shot: None,
            }),
            outcome,
            closed: None,
            loading: false,
            flags: vec!["FakeRupee_Got false -> true".into()],
            changed,
        }
    }

    #[test]
    fn use_says_what_it_came_to_and_gives_up_on_nothing() {
        let took = touch(&touched(Some(Outcome::Took))).result();
        let took = took.structured_content.unwrap();
        assert_eq!(
            (&took["kind"], &took["outcome"]),
            (&json!("done"), &json!("took"))
        );
        assert_eq!(took["evidence"]["hash"], HASH.to_string(), "{took}");
        assert_eq!(
            took["evidence"]["report"]["hash"],
            HASH.to_string(),
            "{took}"
        );
        assert_eq!(
            took["why"],
            format!("FakeRupee {HASH}: took, by collect"),
            "one line, the listing is the evidence"
        );
        for evidence in [&took["evidence"], &took["evidence"]["report"]] {
            assert_eq!(evidence["changed"], json!(["FakeRupees 0 -> 20"]), "{took}");
            assert_eq!(evidence["unnamed"], 1, "{took}");
            assert_eq!(
                evidence["flags"][0], "FakeRupee_Got false -> true",
                "{took}"
            );
        }
        let nothing = touch(&touched(None));
        assert_eq!(
            (nothing.kind, nothing.outcome.as_str()),
            (crate::Kind::GaveUp, "nothing")
        );
    }

    #[test]
    fn a_plan_is_go_as_a_sense() {
        let rows = |tool: &Tool| (tool.name, tool.role, tool.budget);
        assert_eq!(rows(&GO_PLAN), ("go", Role::Sense, None));
        assert_eq!(rows(&GO).0, "go");
        assert!(super::super::PLAYED.iter().any(|t| rows(t) == rows(&GO)));
    }
}
