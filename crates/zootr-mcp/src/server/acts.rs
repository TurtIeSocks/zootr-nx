//! The acts that move Link through the library: `warp`, `go` and `use`.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use zootr::world::Era;
use zootr_live::dev::arrive::{self, Landing, To};
use zootr_live::dev::stand::WarpSpot;
use zootr_live::dev::{known, places};
use zootr_live::nav::touched::{self, Touched};
use zootr_live::nav::went::{Done, Gone};
use zootr_live::nav::{drive, route};
use zootr_live::play::Native;
use zootr_live::target::Target;

use super::{Server, Tool, argued, graced, told};
use crate::boxes::Role;
use crate::run::Runner;
use crate::said::{Link, Said};
use crate::slot::{Reached, shoot};

pub(super) const WARP: Tool = played!(warp, Role::Act, graced(arrive::BUDGET));
pub(super) const GO: Tool = played!(go, Role::Act, graced(drive::BUDGET));
/// `go` with `plan`, which moves nothing.
const GO_PLAN: Tool = played!(go, Role::Sense, None);
pub(super) const USE: Tool = played!(use_it as "use", Role::Act, graced(touched::BUDGET));

/// `warp`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Warping {
    /// A map spot MAP/SPOT (`find` of kind place gives them), or a target
    /// of Link's map: a placement's hash, a point `x,y,z` or a name it
    /// places once.
    pub to: String,
    /// Where by a thing Link lands. `auto` when left out: where he can use
    /// it, else the first spot in bounds.
    pub side: Option<WarpSpot>,
    /// The age to arrive as: a map spot switches first when its map is the
    /// other age's. His own when left out.
    pub age: Option<Era>,
    /// GameData values written before the warp and all through its load:
    /// `NAME=VALUE`, or a bare NAME for true.
    #[serde(default)]
    pub hold: Vec<String>,
}

/// `go`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Going {
    /// A placement of Link's map: its hash, or a name it places once.
    pub target: String,
    /// Then use it, once there.
    #[serde(default, rename = "use")]
    pub then_use: bool,
    /// With no route, warp beside it instead and say `warped`.
    #[serde(default)]
    pub warp: bool,
    /// The route alone, Link left where he stands: a sense, with neither
    /// `use` nor `warp`.
    #[serde(default)]
    pub plan: bool,
}

/// `use`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Using {
    /// A placement of Link's map: its hash, or a name it places once.
    pub target: String,
}

#[tool_router(router = acts, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Move Link at once: to a map spot MAP/SPOT by teleport (switching age first when the place is the other age's), or beside a target of his map at SIDE. HOLD's values are written before and all through the load. Says where he landed and whether that is in bounds."
    )]
    async fn warp(
        &self,
        Parameters(warping): Parameters<Warping>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, warping: Warping| {
            Ok((argued("destination", warping.to.parse::<To>())?, warping))
        };
        let verb = |game: Reached, _: &Runner, (to, warping): (To, Warping)| {
            if let To::Place(place) = &to
                && let Err(e) = known(place, &places(game.reader.romfs())?)
            {
                return Ok(Said::refused("unknown place", format!("{e:#}")));
            }
            let side = warping.side.map(Into::into).unwrap_or_default();
            let (age, hold) = (warping.age, &warping.hold);
            let arrived = arrive::arrive(game.dev, game.reader, &to, None, side, age, hold)?;
            let went = arrived.went.or(arrived.beside.as_ref().map(|b| b.done));
            let link = match &arrived.landed {
                Landing::Read(at) => Some(Link::placed(at)),
                Landing::Unread(_) => None,
            };
            Ok(Said {
                link,
                ..told(true, went.unwrap_or("arrived"), &arrived)
            })
        };
        self.reaching(WARP, warping, &context, ready, verb).await
    }

    #[tool(
        description = "Walk Link to a placement of his map, then use it with USE, or warp beside it with WARP when there is no route. Says `arrived` or `warped`, or why the walk stopped: no route, blocked, left map, event, voided out or budget. With PLAN, only the route, and Link stays: a sense."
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
        let ready = |_: &Runner, going: Going| {
            if going.plan && (going.then_use || going.warp) {
                let why = "a plan moves nothing: it takes neither use nor warp";
                return Err(Said::refused("bad plan", why).into());
            }
            Ok((argued("target", going.target.parse::<Target>())?, going))
        };
        let verb = |game: Reached, _: &Runner, (target, going): (Target, Going)| {
            let Reached {
                dev, reader, input, ..
            } = game;
            let (romfs, dump) = (reader.romfs(), reader.game());
            let hash = target.hash(dev, romfs)?;
            if going.plan {
                return Ok(told(true, "planned", &route::read(dev, romfs, dump, hash)?));
            }
            let how = drive::How {
                then_use: going.then_use,
                warp: going.warp,
                budget: drive::BUDGET,
            };
            Ok(walked(drive::go(dev, input, romfs, dump, hash, &how)?))
        };
        self.reaching(tool, going, &context, ready, verb).await
    }

    #[tool(
        name = "use",
        description = "Use a placement of Link's map the way its kind takes: a pickup is collected, anything else walked to and used (opened, talked, entered, broke, took). What it opened is closed before the flags are read, and the act's frame is saved while it is open: a chest's once its get window is up. Says which way it took and the flags and values that moved."
    )]
    async fn use_it(
        &self,
        Parameters(using): Parameters<Using>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, using: Using| argued("target", using.target.parse::<Target>());
        self.reaching(USE, using, &context, ready, used).await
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
    told(touched.outcome.is_some(), &outcome, touched)
}

/// `go`'s answer: done as `arrived` or `warped`, else given up as why the
/// walk stopped.
fn walked(mut gone: Gone) -> Said {
    // The use's own frame is a file on the server's disk: the act's frame stands for it.
    if let Some(used) = &mut gone.used {
        used.shot = None;
    }
    let went = gone.went;
    let outcome = match (went.result, went.reason) {
        (Done::GaveUp, Some(reason)) => reason.to_string(),
        (done, _) => done.to_string(),
    };
    told(went.result != Done::GaveUp, &outcome, &gone)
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
        let gone = Gone {
            went: went(Done::GaveUp, Some(Reason::NoRoute)),
            used: Some(used),
        };
        let said = walked(gone).result().structured_content.unwrap();
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("no route"))
        );
        let used = &said["evidence"]["used"];
        assert_eq!(used["hash"], HASH.to_string(), "{said}");
        assert_eq!(used["shot"], Value::Null, "{said}");
        let arrived = walked(Gone {
            went: went(Done::Warped, None),
            used: None,
        });
        assert_eq!(
            (arrived.kind, arrived.outcome.as_str()),
            (crate::Kind::Done, "warped")
        );
    }

    #[test]
    fn use_says_what_it_came_to_and_gives_up_on_nothing() {
        let touched = |outcome: Option<Outcome>| Touched {
            name: "FakeRupee".into(),
            hash: HASH,
            way: Way::Collect(Collected {
                hash: HASH,
                name: "FakeRupee".into(),
                at: [1.0, 2.0, 3.0],
                tries: vec![],
                gone: outcome.is_some(),
                flags: vec![],
                changed: vec![],
                shot: None,
            }),
            outcome,
            closed: None,
            loading: false,
            flags: vec![],
            changed: vec![],
        };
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
        let nothing = touch(&touched(None));
        assert_eq!(
            (nothing.kind, nothing.outcome.as_str()),
            (crate::Kind::GaveUp, "nothing")
        );
    }
}
