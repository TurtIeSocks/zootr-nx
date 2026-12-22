//! The acts on the things of Link's map: `push`, `climb`, `slay` and
//! `fish`.

use std::time::Duration;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use zootr_live::dev::climb::{self, Climbed};
use zootr_live::dev::push::{self, Ended, Pushed, Way};
use zootr_live::dev::{self, Lines, Quarry, Slain};
use zootr_live::nav::fish::{self, Fished};
use zootr_live::nav::shove;
use zootr_live::target::Target;

use super::{Server, Tool, argued, first, graced, targeted, told, typed};
use crate::boxes::Role;
use crate::run::Runner;
use crate::said::Said;
use crate::slot::Reached;
use crate::world::Known;

pub(super) const PUSH: Tool = played!(push, Role::Act, graced(push::BUDGET));
pub(super) const CLIMB: Tool = played!(climb, Role::Act, graced(climb::BUDGET));
pub(super) const SLAY: Tool = played!(slay, Role::Act, graced(dev::BUDGET));
pub(super) const FISH: Tool = played!(fish, Role::Act, graced(fish::BUDGET));

/// `push`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Pushing {
    /// The block: a placement's hash, as `around` or `find` gives it, or a
    /// name Link's map places once. For example `"12345678901234567890"`.
    pub target: String,
    /// Where to move it: a placement's hash, a point `x,y,z`, or a name
    /// Link's map places once. Give this or `dir`. For example
    /// `-40,118,20`.
    pub to: Option<String>,
    /// Which way to move it: a clock hour from Link's facing, 1 to 12.
    /// Give this or `to`. For example `12`.
    pub dir: Option<u8>,
    /// Pull it toward Link rather than push it away. For example `true`.
    #[serde(default)]
    pub pull: bool,
}

/// `climb`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Climbing {
    /// The ladder or climbable wall: a placement's hash, as `around` or
    /// `find` gives it, or a name Link's map places once. For example
    /// `"12345678901234567890"`.
    pub target: String,
    /// Up or down. Away from the end Link is nearer to when left out. For
    /// example `up`.
    pub way: Option<climb::Way>,
}

/// `slay`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Slaying {
    /// The enemy: a placement's hash, or a name, for every enemy of it near
    /// Link. Every enemy near him when left out. For example
    /// `"12345678901234567890"`.
    pub target: Option<String>,
}

/// `fish`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Fishing {
    /// The pond fish to land: its placement's hash, as `around` or `find`
    /// gives it. For example `"12345678901234567890"`.
    pub target: String,
    /// How long to keep casting, in minutes, 1 to 10. 10 when left out.
    /// For example `5`.
    pub minutes: Option<u64>,
}

/// Where `push` moves the block: toward a target, or an hour.
enum Toward {
    Goal(Target),
    Hour(u8),
}

#[tool_router(router = things, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Push or pull a block a step at a time, toward a target or a clock hour from Link's facing, from where its live actor stands. Says how it ended (reached, stuck, climbed, no grab, left map, gone, max steps), how many steps it took and where the block is."
    )]
    async fn push(
        &self,
        Parameters(pushing): Parameters<Pushing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, pushing: Pushing| {
            let target = targeted("target", &pushing.target)?;
            let toward = match (&pushing.to, pushing.dir) {
                (Some(to), None) => Toward::Goal(targeted("to", to)?),
                (None, Some(dir)) => Toward::Hour(argued("dir", shove::hour(dir))?),
                _ => return Err(Said::refused("bad way", "give to or dir, one of them").into()),
            };
            let way = if pushing.pull { Way::Pull } else { Way::Push };
            Ok((target, toward, way))
        };
        self.reaching(PUSH, pushing, &context, ready, pushed).await
    }

    #[tool(
        description = "Ride a ladder or a climbable wall of Link's map, up or down: walk to the end he starts from (unless he stands on a block under it), then mount and climb. Answers climbed, or gives up as no hold (with how far the bottom rung hangs over the floor), fell, no route, out of time, stuck, left map or event; a placement that is no climb, or an end Link already stands at, is refused before anything is pressed."
    )]
    async fn climb(
        &self,
        Parameters(climbing): Parameters<Climbing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, climbing: Climbing| {
            let target = targeted("target", &climbing.target)?;
            if target.point().is_some() {
                let why = format!(
                    "{} is a point: this takes a placement's hash or a name",
                    climbing.target
                );
                return Err(Said::refused("bad target", why).into());
            }
            Ok((target, climbing.way))
        };
        self.reaching(CLIMB, climbing, &context, ready, climbed)
            .await
    }

    #[tool(
        description = "Beat enemies for real, so each runs its own death (its drop, its token, its defeat event): the one a placement's hash names, every one of a name, or every one near Link, within 30 m. A name no enemy of the game has is refused, and so is a call with no enemy in reach, before anything is written. Says each enemy and what became of it: died, felled, never woke or out of time. A slain Deku Baba drops nothing: slay can't settle a question about its drop."
    )]
    async fn slay(
        &self,
        Parameters(slaying): Parameters<Slaying>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, known: &Known, slaying: Slaying| {
            let Some(text) = slaying.target else {
                return Ok(None);
            };
            if targeted("target", &text)?.point().is_some() {
                let why = format!("{text} is a point: this takes a placement's hash or a name");
                return Err(Said::refused("bad target", why).into());
            }
            let quarry = Quarry::parse(&text);
            if let Quarry::Name(name) = &quarry {
                dev::hunted(name, &known.enemies).map_err(typed)?;
            }
            Ok(Some(quarry))
        };
        let verb = |game: Reached, _: &Runner, quarry: Option<Quarry>| {
            let (dev, romfs) = (game.dev, game.reader.romfs());
            let slain = match &quarry {
                Some(quarry) => dev.slay(romfs, quarry, dev::WITHIN, dev::BUDGET)?,
                None => dev.slay_all(romfs, dev::WITHIN, dev::BUDGET)?,
            };
            Ok(slain_said(&slain))
        };
        self.reaching(SLAY, slaying, &context, ready, verb).await
    }

    #[tool(
        description = "Land a pond fish by its placement's hash, as `dev fish` does: Link rents the rod from the fishman when he holds none (10 rupees), then casts from the shore toward the fish, strikes on a bite and reels it in, cast after cast, for up to `minutes`. It can take most of them. Any fish that bites is landed, so the one landed may not be the one asked for: the answer names it. Says landed, landed another (a fish with a check of its own, not the one asked for), no fish (no live fish has that placement), no bite, escaped (hooked, then lost) or event. After a landing the get, then the fishman's tips, keep the screen busy: dismiss them."
    )]
    async fn fish(
        &self,
        Parameters(fishing): Parameters<Fishing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, fishing: Fishing| {
            let target = targeted("target", &fishing.target)?;
            if target.point().is_some() {
                let why = format!("{} is a point: this takes a fish's hash", fishing.target);
                return Err(Said::refused("bad target", why).into());
            }
            Ok((target, argued("minutes", cast_for(fishing.minutes))?))
        };
        self.reaching(FISH, fishing, &context, ready, fished).await
    }
}

/// How long `fish` casts: `minutes`, 1 up to its budget, or all of it.
fn cast_for(minutes: Option<u64>) -> anyhow::Result<Duration> {
    let most = fish::BUDGET.as_secs() / 60;
    match minutes {
        None => Ok(fish::BUDGET),
        Some(m) if (1..=most).contains(&m) => Ok(Duration::from_secs(m * 60)),
        Some(m) => anyhow::bail!("{m} minutes: give 1 to {most}"),
    }
}

/// `fish`'s verb: the fish by its placement, fished for until one is
/// landed, its time runs out or the call's deadline passes.
fn fished(game: Reached, _: &Runner, (target, budget): (Target, Duration)) -> anyhow::Result<Said> {
    let Reached {
        dev,
        reader,
        input,
        deadline,
        ..
    } = game;
    let (romfs, dump) = reader.files();
    let hash = target.hash(dev, romfs)?;
    let lost = || deadline.left().is_err();
    let fished = fish::fish(dev, input, romfs, dump, hash, budget, &lost)?;
    Ok(caught(&fished))
}

/// `fish`'s answer: done once a fish is landed, given up otherwise.
fn caught(fished: &Fished) -> Said {
    let word = match fished {
        Fished::Landed {
            hash: Some(_),
            target: false,
            ..
        } => "landed another",
        Fished::Landed { .. } => "landed",
        Fished::NoFish => "no fish",
        Fished::NoBite { .. } => "no bite",
        Fished::Escaped { .. } => "escaped",
        Fished::Event => "event",
    };
    let done = matches!(fished, Fished::Landed { .. });
    told(done, word, fished.to_string(), fished)
}

/// `push`'s verb: the block by its placement, moved toward the goal's
/// spot or the hour.
fn pushed(
    game: Reached,
    _: &Runner,
    (target, toward, way): (Target, Toward, Way),
) -> anyhow::Result<Said> {
    let Reached {
        dev, reader, input, ..
    } = game;
    let (romfs, dump) = reader.files();
    let hash = target.hash(dev, romfs)?;
    let toward = match toward {
        Toward::Goal(goal) => push::Toward::Goal(goal.spot(dev, romfs, dump)?),
        Toward::Hour(hour) => push::Toward::Hour(hour),
    };
    let pushed = push::push(dev, input, romfs, hash, toward, way, push::STEPS)?;
    Ok(shoved(&pushed))
}

/// `climb`'s verb: the placement's climb ridden, `way` or away from the
/// nearer end.
fn climbed(
    game: Reached,
    _: &Runner,
    (target, way): (Target, Option<climb::Way>),
) -> anyhow::Result<Said> {
    let Reached {
        dev, reader, input, ..
    } = game;
    let (romfs, dump) = reader.files();
    let hash = target.hash(dev, romfs)?;
    Ok(rode(&climb::climb(dev, input, romfs, dump, hash, way)?))
}

/// `climb`'s answer: done when it climbed, given up as how it ended
/// otherwise, the ride in the evidence.
fn rode(climbed: &Climbed) -> Said {
    let ended = climbed.ended;
    told(
        ended == climb::Ended::Climbed,
        &ended.to_string(),
        first(climbed),
        climbed,
    )
}

/// `push`'s answer: done at its goal, or with no goal once the block
/// moved; given up as how it ended otherwise. Its steps are counted, and
/// the block is where the last left it.
fn shoved(pushed: &Pushed) -> Said {
    let done = match pushed.goal {
        Some(_) => pushed.ended == Ended::Reached,
        None => matches!(pushed.ended, Ended::Stuck | Ended::Max),
    };
    let mut said = told(done, &pushed.ended.to_string(), first(pushed), pushed);
    if let Some(evidence) = &mut said.evidence {
        let block = (pushed.steps.last()).map_or(Some(pushed.start), |s| s.block);
        evidence["steps"] = pushed.steps.len().into();
        evidence["block"] = json!(block);
    }
    said
}

/// `slay`'s answer: done when any enemy was beaten, each one's fate in
/// the evidence.
fn slain_said(slain: &Lines<Slain>) -> Said {
    let beaten = slain.0.iter().filter(|s| s.fate.beaten()).count();
    let lines = slain.to_string().replace('\n', "; ");
    let why = format!("{beaten} of {} beaten: {lines}", slain.0.len());
    let word = if beaten > 0 { "slain" } else { "none slain" };
    told(beaten > 0, word, why, slain)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use zootr_live::dev::Fate;
    use zootr_live::dev::push::Stepped;
    use zootr_live::target::Refused;

    use zootr_live::dev::slay;

    use super::*;
    use crate::fake_world::call;
    use crate::said::Kind;
    use crate::server::played::{gated, playing, unread};

    /// A placement hash past what a client reads as a number exactly.
    const HASH: u64 = 0xfa4e_0000_0000_0001;

    /// Each act once, as a game with no parts takes it.
    fn acts() -> Vec<(&'static str, Value)> {
        vec![
            ("push", json!({ "target": "FakeBlock", "dir": 12 })),
            (
                "push",
                json!({ "target": "FakeBlock", "to": "1,2,3", "pull": true }),
            ),
            ("climb", json!({ "target": "FakeLadder" })),
            (
                "climb",
                json!({ "target": HASH.to_string(), "way": "down" }),
            ),
            ("slay", json!({ "target": "Enemy_FakeFoe" })),
            ("slay", json!({ "target": HASH.to_string() })),
            ("slay", json!({})),
            ("fish", json!({ "target": HASH.to_string() })),
            ("fish", json!({ "target": HASH.to_string(), "minutes": 1 })),
        ]
    }

    #[tokio::test]
    async fn a_bad_argument_is_refused_before_the_game_is_read_and_saves_no_frame() {
        let (client, world) = playing().await;
        for (tool, args, outcome) in [
            ("push", json!({ "target": " ", "dir": 3 }), "bad target"),
            ("push", json!({ "target": "FakeBlock" }), "bad way"),
            (
                "push",
                json!({ "target": "FakeBlock", "dir": 3, "to": "1,2,3" }),
                "bad way",
            ),
            (
                "push",
                json!({ "target": "FakeBlock", "dir": 0 }),
                "bad dir",
            ),
            ("push", json!({ "target": "FakeBlock", "to": "" }), "bad to"),
            ("climb", json!({ "target": " " }), "bad target"),
            ("climb", json!({ "target": "1,2,3" }), "bad target"),
            ("slay", json!({ "target": " " }), "bad target"),
            ("slay", json!({ "target": "1,2,3" }), "bad target"),
            ("fish", json!({ "target": "1,2,3" }), "bad target"),
            (
                "fish",
                json!({ "target": HASH.to_string(), "minutes": 0 }),
                "bad minutes",
            ),
            (
                "fish",
                json!({ "target": HASH.to_string(), "minutes": 11 }),
                "bad minutes",
            ),
        ] {
            unread(&client, &world, tool, args, outcome).await;
        }
        let made_up = json!({ "target": "Enemy_FakeFoes" });
        let said = unread(&client, &world, "slay", made_up, "unnamed").await;
        assert_eq!(said["evidence"]["closest"], json!(["Enemy_FakeFoe"]));
        assert!(
            said["why"]
                .as_str()
                .unwrap()
                .contains("`find` of kind thing"),
            "{said}"
        );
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
    async fn no_enemy_in_reach_and_a_hash_no_placement_has_are_refused_with_no_frame() {
        let (client, world) = playing().await;
        let unreached = slay::Refused::Unreached {
            quarry: format!("placement {HASH}"),
            within: dev::WITHIN,
            room: false,
        };
        let unplaced = Refused::Unplaced {
            target: HASH.to_string(),
            map: "FakeHill_Child".into(),
            nearest: vec![],
        };
        let refusals: [(crate::fake::Refusal, &str); 2] = [
            (unreached.into(), "unreached"),
            (unplaced.into(), "unplaced"),
        ];
        for (refusal, outcome) in refusals {
            world.fakes.refusing(refusal);
            let said = call(&client, "slay", json!({ "target": HASH.to_string() })).await;
            assert_eq!(
                (&said["kind"], &said["outcome"]),
                (&json!("refused"), &json!(outcome)),
                "{said}"
            );
            assert!(said.get("frame").is_none(), "{said}");
        }
        let said = call(&client, "slay", json!({ "target": HASH.to_string() })).await;
        assert!(said["why"].as_str().unwrap().contains("`find`"), "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_block_the_library_cant_place_is_refused_with_its_list() {
        let (client, world) = playing().await;
        world.fakes.refusing(Refused::Point {
            target: "1,2,3".into(),
        });
        let said = call(&client, "push", json!({ "target": "1,2,3", "dir": 6 })).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("point")),
            "{said}"
        );
        assert!(said.get("frame").is_none(), "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_placement_with_no_climb_link_is_refused_with_the_nearest_climbs_and_no_frame() {
        let (client, world) = playing().await;
        let nearby = |name: &str, hash| climb::Nearby {
            name: name.into(),
            hash,
        };
        world.fakes.refusing(climb::Refused::NotAClimb {
            name: "Obj_FakePot".into(),
            hash: HASH,
            why: None,
            nearest: vec![
                nearby("Obj_FakeLadder", HASH + 1),
                nearby("Obj_FakeWall", 7),
            ],
        });
        let said = call(&client, "climb", json!({ "target": HASH.to_string() })).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("not a climb")),
            "{said}"
        );
        assert!(said.get("frame").is_none(), "{said}");
        let why = said["why"].as_str().unwrap();
        assert!(why.contains("Obj_FakeLadder"), "{why}");
        assert_eq!(said["evidence"]["nearest"][0]["name"], "Obj_FakeLadder");
        assert_eq!(
            said["evidence"]["nearest"][0]["hash"],
            (HASH + 1).to_string()
        );
        assert_eq!(said["evidence"]["nearest"][1]["hash"], "7");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_way_to_the_end_link_is_at_is_refused_with_no_frame() {
        let (client, world) = playing().await;
        world.fakes.refusing(climb::Refused::AlreadyAtEnd {
            name: "Obj_FakeLadder".into(),
            hash: HASH,
            way: climb::Way::Up,
        });
        let said = call(&client, "climb", json!({ "target": HASH.to_string() })).await;
        assert_eq!(
            (&said["kind"], &said["outcome"], &said["why"]),
            (
                &json!("refused"),
                &json!("already at end"),
                &json!("Obj_FakeLadder: Link is already at its top")
            ),
            "{said}"
        );
        assert!(said.get("frame").is_none(), "{said}");
        client.cancel().await.unwrap();
    }

    fn ridden(ended: climb::Ended) -> Climbed {
        Climbed {
            hash: HASH,
            name: "Obj_FakeLadder".into(),
            way: climb::Way::Up,
            ended,
            gained: 3.5,
            lost: 0.0,
            secs: 4.0,
            at: [1.0, 2.0, 3.0],
            gap: Some(1.5),
            walk: None,
            ride: None,
        }
    }

    #[test]
    fn climb_is_done_only_when_it_climbed_and_says_how_else_it_ended() {
        let climbed = rode(&ridden(climb::Ended::Climbed));
        assert_eq!(
            (climbed.kind, climbed.outcome.as_str()),
            (crate::Kind::Done, "climbed")
        );
        assert!(climbed.why.starts_with("climbed up 3.5 m"), "{climbed}");
        assert_eq!(climbed.evidence.unwrap()["hash"], json!(HASH));
        for (ended, word) in [
            (climb::Ended::NoHold, "no hold"),
            (climb::Ended::Fell, "fell"),
            (climb::Ended::NoRoute, "no route"),
            (climb::Ended::OutOfTime, "out of time"),
        ] {
            let said = rode(&ridden(ended));
            assert_eq!(
                (said.kind, said.outcome.as_str()),
                (crate::Kind::GaveUp, word)
            );
            assert!(!said.why.contains('\n'), "{said}");
        }
        let hung = rode(&ridden(climb::Ended::NoHold));
        assert!(hung.why.contains("1.5 m over the floor"), "{hung}");
    }

    #[test]
    fn climb_says_stuck_left_map_and_event_in_a_line_each() {
        for (ended, word, line) in [
            (
                climb::Ended::Stuck,
                "stuck",
                "stuck: up 3.5 m, then no further",
            ),
            (climb::Ended::LeftMap, "left map", "left map after 3.5 m up"),
            (climb::Ended::Event, "event", "event after 3.5 m up"),
        ] {
            let said = rode(&ridden(ended));
            assert_eq!(
                (said.kind, said.outcome.as_str(), said.why.as_str()),
                (crate::Kind::GaveUp, word, line)
            );
        }
    }

    fn block(goal: Option<[f32; 3]>, ended: Ended, steps: Vec<Stepped>) -> Pushed {
        Pushed {
            hash: HASH,
            name: "FakeBlock".into(),
            way: Way::Push,
            axis: "+x".into(),
            start: [0.0, 0.0, 0.0],
            goal,
            half: 1.0,
            tries: 1,
            link: [-3.0, 0.0, 0.0],
            off: 0.2,
            steps,
            ended,
        }
    }

    fn step(block: Option<[f32; 3]>) -> Stepped {
        Stepped {
            block,
            link: [0.0; 3],
            moved: 1.0,
            left: false,
        }
    }

    #[test]
    fn push_is_done_at_its_goal_and_says_where_the_block_is() {
        let goal = Some([2.0, 0.0, 0.0]);
        let steps = vec![step(Some([1.0, 0.0, 0.0])), step(Some([2.0, 0.0, 0.0]))];
        let reached = shoved(&block(goal, Ended::Reached, steps)).result();
        let reached = reached.structured_content.unwrap();
        assert_eq!(
            (&reached["kind"], &reached["outcome"]),
            (&json!("done"), &json!("reached"))
        );
        assert_eq!(reached["evidence"]["hash"], HASH.to_string());
        assert_eq!(reached["evidence"]["steps"], 2, "counted, not listed");
        assert_eq!(reached["evidence"]["block"], json!([2.0, 0.0, 0.0]));
        assert!(!reached["why"].as_str().unwrap().contains('\n'));
        let stuck = shoved(&block(goal, Ended::Stuck, vec![step(Some([1.0; 3]))]));
        assert_eq!(
            (stuck.kind, stuck.outcome.as_str()),
            (crate::Kind::GaveUp, "stuck")
        );
        let toward = shoved(&block(None, Ended::Stuck, vec![step(Some([1.0; 3]))]));
        assert_eq!(toward.kind, crate::Kind::Done, "an hour has no goal");
        let none = shoved(&block(None, Ended::NoGrab, vec![]));
        assert_eq!(
            (none.kind, none.outcome.as_str()),
            (crate::Kind::GaveUp, "no grab")
        );
        assert_eq!(none.evidence.unwrap()["block"], json!([0.0, 0.0, 0.0]));
        let gone = shoved(&block(goal, Ended::Gone, vec![step(None)]));
        assert_eq!(gone.evidence.unwrap()["block"], Value::Null);
    }

    #[test]
    fn slay_is_done_when_any_enemy_was_beaten() {
        let slain = |fates: &[Fate]| {
            Lines(
                (fates.iter())
                    .map(|&fate| Slain {
                        name: "FakeEnemy".into(),
                        distance: 3.0,
                        fate,
                    })
                    .collect(),
            )
        };
        let some = slain_said(&slain(&[Fate::Died, Fate::NeverWoke]));
        assert_eq!(
            (some.kind, some.outcome.as_str()),
            (crate::Kind::Done, "slain")
        );
        assert!(some.why.starts_with("1 of 2 beaten: "), "{some}");
        assert!(!some.why.contains('\n'), "{some}");
        assert_eq!(some.evidence.unwrap()[1]["fate"], "never_woke");
        let none = slain_said(&slain(&[Fate::OutOfTime]));
        assert_eq!(
            (none.kind, none.outcome.as_str()),
            (crate::Kind::GaveUp, "none slain")
        );
    }

    #[test]
    fn fish_is_done_only_on_a_landing() {
        let landed = |target| Fished::Landed {
            hash: Some(HASH),
            target,
            casts: 3,
        };
        let cases = [
            (landed(true), Kind::Done, "landed"),
            (landed(false), Kind::Done, "landed another"),
            (
                Fished::Landed {
                    hash: None,
                    target: false,
                    casts: 1,
                },
                Kind::Done,
                "landed",
            ),
            (Fished::NoBite { casts: 7 }, Kind::GaveUp, "no bite"),
            (Fished::Escaped { casts: 2 }, Kind::GaveUp, "escaped"),
            (Fished::NoFish, Kind::GaveUp, "no fish"),
        ];
        for (fished, kind, outcome) in cases {
            let said = caught(&fished);
            assert_eq!((said.kind, said.outcome.as_str()), (kind, outcome));
        }
    }

    #[test]
    fn fishing_minutes_run_from_one_to_the_budget() {
        assert_eq!(cast_for(None).unwrap(), fish::BUDGET);
        assert_eq!(cast_for(Some(1)).unwrap(), Duration::from_secs(60));
        assert_eq!(cast_for(Some(10)).unwrap(), fish::BUDGET);
        assert!(cast_for(Some(0)).is_err());
        assert!(cast_for(Some(11)).is_err());
    }
}
