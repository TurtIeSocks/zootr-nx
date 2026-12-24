//! The acts that move Link through `zootr-live`: `warp`, `go` and `use`.

use std::fmt;
use std::time::Duration;

use anyhow::anyhow;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use zootr_derive::nav::graph::Graph;
use zootr_derive::nav::route::NoRoute;
use zootr_game::placed::Placement;
use zootr_game::world::Era;
use zootr_live::dev::arrive::{self, Landing, To, Warp};
use zootr_live::dev::stand::WarpSpot;
use zootr_live::dev::{self, Dev, hold};
use zootr_live::live::Deadline;
use zootr_live::nav::breach::{self, Breach};
use zootr_live::nav::drive::{self, Drive};
use zootr_live::nav::scene::Entry;
use zootr_live::nav::touched::{self, Touched, Touching, Way};
use zootr_live::nav::went::{Done, Reason, Went};
use zootr_live::nav::{here, plan, shove};
use zootr_live::play::Input;
use zootr_live::target::Target;

use super::{Server, Tool, argued, first, graced, targeted, told};
use crate::boxes::Role;
use crate::run::Runner;
use crate::said::{Link, Said};
use crate::shots::{kept, landed};
use crate::slot::{Reached, shoot};
use crate::world::Known;

pub(super) const WARP: Tool = played!(warp, Role::Act, graced(arrive::BUDGET));
pub(super) const GO: Tool = played!(go, Role::Act, breached(drive::BUDGET));
/// `go` with `plan`, which moves nothing.
const GO_PLAN: Tool = played!(go, Role::Sense, None);
/// `go` with `use`, which then takes as long as a use may.
const GO_USE: Tool = played!(go, Role::Act, breached(touched::BUDGET));
pub(super) const USE: Tool = played!(use_it as "use", Role::Act, graced(touched::BUDGET));

/// A walk's budget, and what opening a wall in its way takes.
const fn breached(walk: Duration) -> Option<Duration> {
    graced(walk.saturating_add(breach::BUDGET))
}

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
    /// or a name it places once; or the name of a drop lying loose, which
    /// has no hash: the nearest. For example `"12345678901234567890"`.
    pub target: String,
    /// Then use it, once there, as `use` does. For example `true`.
    #[serde(default, rename = "use")]
    pub then_use: bool,
    /// With no route, break the wall in the way with one of Link's bombs
    /// and walk on, else warp beside it and say `warped`. For example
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
    /// or a name it places once; or the name of a drop lying loose, which
    /// has no hash: the nearest. For example `"12345678901234567890"`.
    pub target: String,
}

#[tool_router(router = acts, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Move Link at once: to a map spot MAP/SPOT (switching age first when the place is the other age's), onto a point x,y,z, or beside a target of his map at SIDE. HOLD's values are written before and all through the load. Says where he landed and whether that is in bounds; gives up as thrown back when the game puts him back off the spot (a point under a floor or inside a wall), saying where he stands instead. A big chest opens from its back, so SIDE front leaves Link behind it: leave SIDE out and auto lands where it opens."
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
            let warp = Warp {
                near: None,
                side: warping.side.map(Into::into).unwrap_or_default(),
                age: warping.age,
                hold: &warping.hold,
            };
            let arrived = arrive::arrive(game.dev, game.reader, &to, &warp)?;
            Ok(warped_said(&arrived))
        };
        self.reaching(WARP, warping, &context, ready, verb).await
    }

    #[tool(
        description = "Walk Link to a placement of his map or a loose drop, or with WARP warp beside it (where `warp` lands) when there is no route, unless a wall a bomb breaks is what's in the way: Link throws one of his bombs at it and walks on, and the answer names the wall either way; then with USE use it, as `use` does, its frame the same. Says `arrived` or `warped`, or why the walk stopped: no route, blocked (with what stands ahead of Link, or that the map holds nothing there, so the route missed what stopped him), left map, event, voided out or budget. With USE and Link near, says what the use came to, `nothing` included, the walk in the evidence. With PLAN, only the route, and Link stays: a sense."
    )]
    async fn go(
        &self,
        Parameters(going): Parameters<Going>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let tool = match (going.plan, going.then_use) {
            (true, _) => GO_PLAN,
            (false, true) => GO_USE,
            (false, false) => GO,
        };
        let ready = |_: &Runner, _: &Known, going: Going| {
            if going.plan && (going.then_use || going.warp) {
                let why = "a plan moves nothing: it takes neither use nor warp";
                return Err(Said::refused("bad plan", why).into());
            }
            Ok((targeted("target", &going.target)?, going))
        };
        self.reaching(tool, going, &context, ready, gone).await
    }

    #[tool(
        name = "use",
        description = "Use a placement of Link's map the way its kind takes, or take a loose drop (what a pot or a grass left) by its name: a pickup is collected, anything else walked to and used (opened, talked, entered, broke, took). What it opened is closed before the flags are read, and the act's frame is saved while it is open: a chest's once its get window is up. Says which way it took, the flags that moved, and the named values that moved with a count of the unnamed. Cut grass can read as nothing though the cut worked: the frame or the pickup's flag settles it. A loose drop that went with no get and no value moved says nothing: it vanished by itself."
    )]
    async fn use_it(
        &self,
        Parameters(using): Parameters<Using>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, using: Using| targeted("target", &using.target);
        self.reaching(USE, using, &context, ready, used).await
    }
}

/// Whether the game put Link back off the spot the warp left him on.
fn thrown(arrived: &arrive::Arrived) -> bool {
    (arrived.beside.as_ref()).is_some_and(|b| b.thrown.is_some())
}

/// `warp`'s answer: done as the warp's word, given up as thrown back when
/// the game undid it, with where Link stands and its verdict.
fn warped_said(arrived: &arrive::Arrived) -> Said {
    let went = arrived.went.or(arrived.beside.as_ref().map(|b| b.done));
    let (link, verdict) = match &arrived.landed {
        Landing::Read(at) => (Some(Link::placed(at)), at.verdict.to_string()),
        Landing::Unread(verdict) => (None, verdict.to_string()),
    };
    let why = format!("{}; {verdict}", first(arrived));
    Said {
        link,
        ..told(!thrown(arrived), went.unwrap_or("arrived"), why, arrived)
    }
}

/// `go`'s verb: the route alone, or the walk (with no route, the warp the
/// `warp` tool makes beside a target), then with `use` the use `use`
/// makes once Link is near, its frame taken as `use`'s is.
fn gone(game: Reached, runner: &Runner, (target, going): (Target, Going)) -> anyhow::Result<Said> {
    let Reached {
        dev,
        reader,
        gd,
        input,
        deadline,
    } = game;
    let files = reader.files();
    let picked = target.picked(dev, files.0)?;
    if going.plan {
        return planned(plan::read(dev, files.0, files.1, &picked));
    }
    let how = drive::How {
        then_use: going.then_use,
        warp: going.warp,
        budget: drive::BUDGET,
    };
    let to = To::Target(picked.target());
    let warp = || {
        let arrived = arrive::arrive(dev, reader, &to, &Warp::default())?;
        let thrown = thrown(&arrived);
        Ok((arrived, thrown))
    };
    let mut turn = None;
    let using = |drive: &mut Drive<'_, Dev, Box<dyn Input + Send>>,
                 _: &Graph,
                 _: &Placement,
                 under: bool| {
        let input = &mut *drive.input;
        if !under {
            let opened = opening(&mut turn, runner, deadline);
            let asked = Touching {
                files,
                target: &target,
                shot: None,
                under: false,
            };
            return touched::touched(dev, gd, input, asked, opened);
        }
        // Under water the use saves its own picture, as the act's frame.
        let mut touched = None;
        let frame = runner.shots.taken_by(|to| {
            let shot = Some(to.to_path_buf());
            let asked = Touching {
                files,
                target: &target,
                shot,
                under: true,
            };
            let used = touched::touched(dev, gd, input, asked, |_| Ok(()));
            let landed = match &used {
                Ok(_) => landed(to, deadline),
                Err(_) => Err(anyhow!("the use under water saved no picture")),
            };
            // The picture is the act's frame, not a file to point to.
            touched = Some(used.map(|mut used| {
                if let Way::Use(way) = &mut used.way {
                    way.shot = None;
                }
                used
            }));
            landed
        });
        turn = Some(frame);
        touched.unwrap_or_else(|| Err(anyhow!("the use under water never began")))
    };
    let walk = drive::go_using(dev, input, files, &picked, &how, warp, using)?;
    // A stalled walk says what stands ahead, not the route it planned.
    // A failed read of it leaves the walk's own answer whole.
    let ahead = || {
        let level = here::level(dev, files.0, files.1)?;
        anyhow::Ok(shove::ahead(&level, dev.link()?, dev.yaw()?))
    };
    let (in_way, unlooked) = match walk.went.reason {
        Some(Reason::Blocked) => match ahead() {
            Ok(in_way) => (in_way, None),
            Err(e) => (None, Some(format!("{e:#}"))),
        },
        _ => (None, None),
    };
    let walked = Walked {
        went: walk.went,
        breach: walk.breach,
        warped: walk.warped,
        used: walk.used,
        climb: walk.climb,
        in_way,
        unlooked,
    };
    Ok(kept(turn, walked_said(&walked)))
}

/// `go` with `plan`'s answer: the route, else no route, given up. Any
/// other failure fails.
fn planned(plan: anyhow::Result<plan::Plan>) -> anyhow::Result<Said> {
    match plan {
        Ok(plan) => Ok(told(true, "planned", first(&plan), &plan)),
        Err(e) if e.is::<NoRoute>() => Ok(Said::gave_up("no route", format!("{e:#}"))),
        Err(e) => Err(e),
    }
}

/// What a use calls while what it opened is open: the act's frame, saved
/// once in `turn`.
fn opening<'a>(
    turn: &'a mut Option<anyhow::Result<String>>,
    runner: &'a Runner,
    deadline: &'a Deadline,
) -> impl FnMut(&mut Box<dyn Input + Send>) -> anyhow::Result<()> + 'a {
    move |input| {
        turn.get_or_insert_with(|| runner.shots.taken_by(|to| shoot(input, deadline, to)));
        Ok(())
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
    let opened = opening(&mut turn, runner, deadline);
    let files = reader.files();
    let asked = Touching {
        files,
        target: &target,
        shot: None,
        under: false,
    };
    let touched = touched::touched(dev, gd, input, asked, opened)?;
    Ok(kept(turn, touch(&touched)))
}

/// A use's outcome: done as the word of what it came to, else given up as
/// nothing.
fn outcome(touched: &Touched) -> (bool, String) {
    let word = touched.outcome.map_or("nothing".into(), |o| o.to_string());
    (touched.outcome.is_some(), word)
}

/// `use`'s answer.
fn touch(touched: &Touched) -> Said {
    let (done, word) = outcome(touched);
    told(done, &word, first(touched), touched)
}

/// `go`'s walk, the warp beside the target when there was no route, and
/// the use after it when asked.
#[derive(Serialize)]
struct Walked {
    #[serde(flatten)]
    went: Went,
    /// The wall a bomb breaks that was in the way, and what came of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    breach: Option<Breach>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warped: Option<arrive::Arrived>,
    #[serde(skip_serializing_if = "Option::is_none")]
    used: Option<Touched>,
    /// The target is a ladder or a climbable wall.
    #[serde(skip)]
    climb: bool,
    /// For a walk that stalled, what the map holds ahead of Link.
    #[serde(skip_serializing_if = "Option::is_none")]
    in_way: Option<Entry>,
    /// Why what's ahead of him couldn't be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    unlooked: Option<String>,
}

impl fmt::Display for Walked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.went.said(self.climb))?;
        if let Some(breach) = &self.breach {
            write!(f, "; {breach}")?;
        }
        if let Some(why) = &self.unlooked {
            write!(f, "; what's in the way wasn't read: {why}")?;
        }
        match (&self.in_way, self.went.reason) {
            _ if self.unlooked.is_some() => {}
            (Some(there), _) => write!(f, "; in the way: {}", there.to_string().trim_start())?,
            (None, Some(Reason::Blocked)) => write!(
                f,
                "; nothing the map holds within {} m ahead: what stopped him is outside \
                 the route's map, as a closed gate or a live actor is",
                shove::LOOK
            )?,
            _ => {}
        }
        if let (Some(Reason::ThrownBack), Some(warped)) = (self.went.reason, &self.warped) {
            write!(f, "; {}", first(warped))?;
        }
        match &self.used {
            Some(touched) => write!(f, ", then {}", first(touched)),
            None => Ok(()),
        }
    }
}

/// `go`'s answer. With a use, the use's: done as its word only when it
/// came to one, else given up as nothing. Without one (not asked, or Link
/// never got near), the walk's: done as `arrived` or `warped`, else given
/// up as why it stopped. The walk is in the evidence either way.
fn walked_said(walked: &Walked) -> Said {
    let went = &walked.went;
    let (done, outcome) = match (&walked.used, went.result, went.reason) {
        (Some(touched), ..) => outcome(touched),
        (None, Done::GaveUp, Some(reason)) => (false, reason.to_string()),
        (None, done, _) => (done != Done::GaveUp, done.to_string()),
    };
    told(done, &outcome, first(walked), walked)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use zootr_live::dev::collect::Collected;
    use zootr_live::nav::scene::BorderKind;
    use zootr_live::nav::touched::Outcome;
    use zootr_live::nav::went::{Reason, Went};
    use zootr_live::target::Refused;

    use super::*;
    use crate::fake_world::{QUICK, call};
    use crate::server::played::{HASH, gated, playing, reached, unread};

    /// Each act once, as a game with no parts takes it.
    fn acts() -> Vec<(&'static str, Value)> {
        vec![
            ("warp", json!({ "to": "FakeHill_Child/FakeSpot" })),
            ("go", json!({ "target": "FakeDoor" })),
            ("use", json!({ "target": "1,2,3" })),
        ]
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
        let (tool, args) = acts().remove(0);
        let first = call(&client, tool, args).await;
        assert_eq!(first["frame"], "f001", "no refusal took a frame: {first}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn each_act_reaches_the_game_unless_the_box_is_over_or_the_screen_busy() {
        gated(&acts()).await;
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
    async fn a_plan_answers_on_a_busy_screen_and_past_the_box() {
        let (client, world) = playing().await;
        world.fakes.opening(true);
        let busy = call(&client, "warp", json!({ "to": "FakeHill_Child/FakeSpot" })).await;
        assert_eq!(busy["open"], true, "{busy}");
        let plan = json!({ "target": "FakeDoor", "plan": true });
        reached(&call(&client, "go", plan.clone()).await);
        world.pass(QUICK.minute * 20);
        reached(&call(&client, "go", plan).await);
        client.cancel().await.unwrap();
    }

    #[test]
    fn a_warp_the_game_threw_back_gives_up_saying_where_link_stands() {
        use zootr_derive::nav::bounds::Verdict;
        use zootr_live::dev::stand::{Thrown, Warped};
        let arrived = |thrown: Option<Thrown>| arrive::Arrived {
            to: "-38,96,100".into(),
            went: None,
            beside: Some(Warped {
                done: if thrown.is_some() {
                    "thrown back"
                } else {
                    "warped"
                },
                target: "-38,96,100".into(),
                placed: None,
                yaw: None,
                thrown,
                fell: None,
            }),
            held: vec![],
            landed: Landing::Unread(Verdict::Unknown("where: no game".into())),
        };
        let back = warped_said(&arrived(Some(Thrown {
            at: [-38.0, 104.8, 100.0],
            off: 0.0,
        })));
        let back = serde_json::to_value(&back).unwrap();
        assert_eq!(
            (&back["kind"], &back["outcome"]),
            (&json!("gave up"), &json!("thrown back")),
            "{back}"
        );
        assert!(
            back["why"]
                .as_str()
                .unwrap()
                .contains("to -38.0,104.8,100.0"),
            "{back}"
        );
        let held = serde_json::to_value(warped_said(&arrived(None))).unwrap();
        assert_eq!(
            (&held["kind"], &held["outcome"]),
            (&json!("done"), &json!("warped")),
            "{held}"
        );
        // The same warp, made by a `go` with no route.
        let gone = walked_said(&Walked {
            warped: Some(arrived(Some(Thrown {
                at: [-38.0, 104.8, 100.0],
                off: 0.0,
            }))),
            ..walked(went(Done::GaveUp, Some(Reason::ThrownBack)), None)
        });
        assert_eq!(gone.outcome, "thrown back");
        assert!(gone.why.contains("to -38.0,104.8,100.0"), "{gone}");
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

    fn walked(went: Went, used: Option<Touched>) -> Walked {
        Walked {
            went,
            breach: None,
            warped: None,
            used,
            climb: false,
            in_way: None,
            unlooked: None,
        }
    }

    /// `go`'s answer to `went`, and to `used` after it.
    fn gone(went: Went, used: Option<Touched>) -> Said {
        walked_said(&walked(went, used))
    }

    #[test]
    fn go_with_a_use_answers_as_the_use_and_without_one_as_the_walk() {
        // A warp beside a chest that the use then failed to open.
        let warped = went(Done::Warped, Some(Reason::NoRoute));
        let nothing = gone(warped, Some(touched(None)));
        assert_eq!(
            (nothing.kind, nothing.outcome.as_str()),
            (crate::Kind::GaveUp, "nothing")
        );
        let out = nothing.result().structured_content.unwrap();
        assert_eq!(
            out["evidence"]["result"], "warped",
            "the walk in the evidence"
        );
        assert_eq!(out["evidence"]["used"]["hash"], HASH.to_string());
        assert!(!nothing.why.contains('\n'), "{nothing}");
        let opened = gone(
            went(Done::Arrived, None),
            Some(touched(Some(Outcome::Opened))),
        );
        assert_eq!(
            (opened.kind, opened.outcome.as_str()),
            (crate::Kind::Done, "opened")
        );
        let then = format!(", then FakeRupee {HASH}: opened, by collect");
        assert!(opened.why.ends_with(&then), "{opened}");
        let evidence = opened.evidence.unwrap();
        assert_eq!(evidence["used"]["changed"], json!(["FakeRupees 0 -> 20"]));
        assert_eq!(evidence["used"]["unnamed"], 1);
        let stopped = gone(went(Done::GaveUp, Some(Reason::NoRoute)), None);
        assert_eq!(
            (stopped.kind, stopped.outcome.as_str()),
            (crate::Kind::GaveUp, "no route")
        );
        let arrived = gone(warped, None);
        assert_eq!(
            (arrived.kind, arrived.outcome.as_str()),
            (crate::Kind::Done, "warped")
        );
    }

    #[test]
    fn a_plan_with_no_route_says_no_route_and_any_other_failure_fails() {
        let said = planned(Err(NoRoute {
            why: Some("FakeLedge"),
            climb: false,
        }
        .into()))
        .unwrap();
        assert_eq!(
            (said.kind, said.outcome.as_str(), said.why.as_str()),
            (crate::Kind::GaveUp, "no route", "no route: FakeLedge")
        );
        assert!(planned(Err(anyhow!("the fake game stopped"))).is_err());
    }

    /// A Well run's walk stalled at a barred gate the route went through,
    /// and said only "blocked" with the metres left.
    #[test]
    fn a_stalled_walk_says_what_stands_in_the_way() {
        let stalled = |in_way, unlooked: Option<&str>| {
            walked_said(&Walked {
                went: went(Done::GaveUp, Some(Reason::Blocked)),
                breach: None,
                warped: None,
                used: None,
                climb: false,
                in_way,
                unlooked: unlooked.map(Into::into),
            })
        };
        let gate = Entry {
            hour: 12,
            what: "wall".into(),
            border: Some(BorderKind::Wall),
            distance: 0.4,
            height: 0.0,
            name: Some("Obj_FakeGate".into()),
            hash: Some(HASH),
            behind_wall: false,
        };
        let said = stalled(Some(gate), None);
        assert_eq!(said.outcome, "blocked");
        assert!(
            said.why
                .ends_with(", 4.0 m left; in the way: 12:00  wall 0.4 m (Obj_FakeGate)"),
            "{said}"
        );
        let json = said.result().structured_content.unwrap();
        assert_eq!(json["evidence"]["in_way"]["what"], "wall", "{json}");
        let unread = stalled(None, Some("the fake map is torn"));
        assert_eq!(unread.outcome, "blocked", "{unread}");
        assert!(unread.why.contains("the fake map is torn"), "{unread}");
        assert!(!unread.why.contains("nothing the map holds"), "{unread}");
        let unseen = stalled(None, None);
        assert!(
            unseen.why.ends_with(
                ", 4.0 m left; nothing the map holds within 3 m ahead: what stopped him is \
                 outside the route's map, as a closed gate or a live actor is"
            ),
            "{unseen}"
        );
        let arrived = walked_said(&Walked {
            went: went(Done::Arrived, None),
            breach: None,
            warped: None,
            used: None,
            climb: false,
            in_way: None,
            unlooked: None,
        });
        assert!(!arrived.why.contains("in the way"), "{arrived}");
    }

    #[test]
    fn go_with_no_route_to_a_climb_points_to_the_tool_that_rides_it() {
        let walked = |climb, went| Walked {
            went,
            breach: None,
            warped: None,
            used: None,
            climb,
            in_way: None,
            unlooked: None,
        };
        let stopped = went(Done::GaveUp, Some(Reason::NoRoute));
        let said = walked_said(&walked(true, stopped));
        assert_eq!(said.outcome, "no route");
        assert!(said.why.ends_with(", a climb: `climb` rides it"), "{said}");
        assert!(!said.why.contains('\n'), "{said}");
        let json = said.result().structured_content.unwrap();
        assert!(json["evidence"].get("climb").is_none(), "{json}");
        // Not a climb, or stopped for another reason: no pointer.
        for said in [
            walked_said(&walked(false, stopped)),
            walked_said(&walked(true, went(Done::GaveUp, Some(Reason::Blocked)))),
            walked_said(&walked(true, went(Done::Arrived, None))),
        ] {
            assert!(!said.why.contains("`climb`"), "{said}");
        }
        let plan = planned(Err(NoRoute {
            why: Some("FakeLedge"),
            climb: true,
        }
        .into()))
        .unwrap();
        assert_eq!(
            plan.why, "no route: FakeLedge, a climb: `climb` rides it",
            "{plan}"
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
            hash: Some(HASH),
            way: Way::Collect(Collected {
                hash: Some(HASH),
                name: "FakeRupee".into(),
                at: [1.0, 2.0, 3.0],
                tries: vec![],
                gone: outcome.is_some(),
                reload: None,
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
    fn a_plan_is_go_as_a_sense_and_a_use_has_a_uses_time() {
        let rows = |tool: &Tool| (tool.name, tool.role, tool.budget);
        assert_eq!(rows(&GO_PLAN), ("go", Role::Sense, None));
        assert_eq!(rows(&GO_USE), ("go", Role::Act, breached(touched::BUDGET)));
        assert_eq!(rows(&GO).0, "go");
        assert!(super::super::PLAYED.iter().any(|t| rows(t) == rows(&GO)));
    }
}
