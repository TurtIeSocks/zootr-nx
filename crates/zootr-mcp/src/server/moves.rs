//! The acts that move Link by the stick and the buttons: `move`, `face`,
//! `act` and `press`.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zootr_live::dev::fight::{self, Fought};
use zootr_live::dev::moves::{self, Acted, Move};
use zootr_live::nav::act::{self, Faced};
use zootr_live::nav::drive::{self, Sense};
use zootr_live::nav::shove::{self, Contact, Moved};
use zootr_live::nav::trace::{self, Pressed, Step};
use zootr_live::play::Input;
use zootr_live::target::Target;

use super::{Server, Tool, argued, first, graced, targeted, told};
use crate::boxes::Role;
use crate::run::Runner;
use crate::said::Said;
use crate::slot::Reached;
use crate::world::Known;

pub(super) const MOVE: Tool = played!(move_it as "move", Role::Act, graced(shove::BUDGET));
pub(super) const FACE: Tool = played!(face, Role::Act, graced(drive::BUDGET));
pub(super) const ACT: Tool = played!(act, Role::Act, graced(moves::BUDGET));
/// `act`'s slash at a target, which walks to it first.
const ACT_AT: Tool = played!(act, Role::Act, graced(drive::BUDGET));
pub(super) const PRESS: Tool = played!(press, Role::Clears, graced(trace::BUDGET));

/// `move`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Moving {
    /// Which way to push the stick: a clock hour from the way Link faces
    /// as the call starts, 12 ahead, 3 to his right, 1 to 12. He turns to
    /// walk that way, so the next call's 12 is where this one went. For
    /// example `12`.
    pub hour: u8,
    /// How long to hold it, in s: above zero, at most 20. For example
    /// `1.5`.
    pub secs: f32,
}

/// `face`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Facing {
    /// What to face: a placement's hash, as `around` or `find` gives it, a
    /// point `x,y,z`, or a name Link's map places once. For example
    /// `-40,118,20`.
    pub target: String,
}

/// `act`'s arguments.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Acting {
    /// The trick to play. For example `backflip`.
    #[serde(rename = "move")]
    pub trick: Move,
    /// For a slash alone: what to walk up to and swing at, a placement's
    /// hash or a name Link's map places once. For example
    /// `"12345678901234567890"`.
    pub target: Option<String>,
}

/// `press`'s argument.
#[derive(Deserialize, Serialize, schemars::JsonSchema)]
pub struct Pressing {
    /// The steps, played back to back, in the control card's grammar:
    /// BUTTONS joined by `+`, held `~SECS` (0.15 s when left out), or
    /// `wait~SECS`. For example `["ZL~0.3", "ZL+LUp+X~0.3", "wait~0.5"]`.
    pub steps: Vec<String>,
}

/// What `act` plays: a trick, or a slash at a target.
enum Trick {
    Move(Move),
    Slash(Target),
}

#[tool_router(router = moves, vis = "pub(super)")]
impl Server {
    #[tool(
        name = "move",
        description = "Push the stick toward HOUR (a clock hour from the way Link faces as the call starts: 12 ahead, 3 to his right) for SECS, then judge it: free, slowed, blocked (and by what), dropped, climbed, cornered, left map or voided out, with how far he went of how far he should have. ZL first puts the camera behind him, so the hour is his, not the camera's; he turns to walk the hour's way, so hours keep no fixed heading across calls: `face` a point to set one."
    )]
    async fn move_it(
        &self,
        Parameters(moving): Parameters<Moving>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, moving: Moving| {
            let hour = argued("hour", shove::hour(moving.hour))?;
            Ok((hour, argued("secs", shove::held(moving.secs))?))
        };
        let verb = |game: Reached, _: &Runner, (hour, secs)| {
            let (romfs, dump) = game.reader.files();
            let moved_by = shove::moved(game.dev, game.input, romfs, dump, hour, secs)?;
            Ok(moved(&moved_by))
        };
        self.reaching(MOVE, moving, &context, ready, verb).await
    }

    #[tool(
        description = "Turn Link toward a target, then ZL so the camera sits behind him (or locks on). Swimming at the surface, a short stroke forward first finds which way he faces, as the game's heading is stale in water. The stick turns him by eighths, then the camera turns him finer, until he faces it within 4 degrees. Says whether he faces it, how far off it he stands, how many degrees off his facing it is, and whether he swam."
    )]
    async fn face(
        &self,
        Parameters(facing): Parameters<Facing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, facing: Facing| targeted("target", &facing.target);
        let verb = |game: Reached, _: &Runner, target: Target| {
            let (romfs, dump) = game.reader.files();
            let faced = act::faced(game.dev, game.input, romfs, dump, &target)?;
            Ok(face_said(&faced))
        };
        self.reaching(FACE, facing, &context, ready, verb).await
    }

    #[tool(
        description = "Play one of Link's tricks: a backflip, a sidehop, a roll, a jump attack or a slash. Says how far and which way it took him, by clock hour, and whether that was the trick's way; a slash swings where he stands and says the steps it pressed. A slash with TARGET walks up to it and swings, and says whether the evidence shows a hit on it: its Life, whether it went, the flags that moved."
    )]
    async fn act(
        &self,
        Parameters(acting): Parameters<Acting>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let tool = match (acting.trick, &acting.target) {
            (Move::Slash, Some(_)) => ACT_AT,
            _ => ACT,
        };
        let ready = |_: &Runner, _: &Known, acting: Acting| match (acting.trick, acting.target) {
            (Move::Slash, Some(target)) => Ok(Trick::Slash(targeted("target", &target)?)),
            (_, Some(_)) => Err(Said::refused("bad target", "only a slash takes a target").into()),
            (trick, None) => Ok(Trick::Move(trick)),
        };
        self.reaching(tool, acting, &context, ready, acted).await
    }

    #[tool(
        description = "Press the game's buttons: steps in the control card's grammar, played back to back, a button held through steps that name it, while Link's position is read. Says how far he went, his rise and his fall. In a paused game or a menu the steps are still pressed: the call says Link's position wasn't read and leaves out where he stands, with his map, age, hearts and ZR, and the frame shows the result. The fallback for what no other act does, and the one act besides dismiss a busy screen doesn't refuse."
    )]
    async fn press(
        &self,
        Parameters(pressing): Parameters<Pressing>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let ready = |_: &Runner, _: &Known, pressing: Pressing| stepped(&pressing.steps);
        let verb = |game: Reached, _: &Runner, steps: Vec<Step>| {
            press_steps(game.dev, game.input, &steps, trace::SETTLE)
        };
        self.reaching(PRESS, pressing, &context, ready, verb).await
    }
}

/// `move`'s answer: done where the push took Link somewhere, else given
/// up as what stopped it.
fn moved(moved: &Moved) -> Said {
    let (done, word) = match moved.contact {
        Contact::Free => (true, "free"),
        Contact::Slowed => (true, "slowed"),
        Contact::Dropped(_) => (true, "dropped"),
        Contact::Climbed(_) => (true, "climbed"),
        Contact::LeftMap => (true, "left map"),
        Contact::Blocked => (false, "blocked"),
        Contact::Cornered => (false, "cornered"),
        Contact::VoidedOut => (false, "voided out"),
    };
    told(done, word, first(moved), moved)
}

/// How far the taps must turn Link, in degrees, for a miss to be the
/// ground's or the target's rather than his never turning.
const TURNED: f32 = 5.0;

/// `face`'s answer. A miss says why: the taps never turned him (sand held
/// him), or they did and he ended off it (what he stands on moved).
fn face_said(faced: &Faced) -> Said {
    if faced.facing {
        return told(true, "facing", first(faced), faced);
    }
    let why = match faced.turned < TURNED {
        true => "the taps never turned him, as when sand or a hold keeps him; `move` turns \
                 him as he walks"
            .to_owned(),
        false => format!(
            "he turned {:.0} deg and ended off it, as when what he stands on moves or turns \
             him; face again once it stops, or `move` by the hour",
            faced.turned
        ),
    };
    told(
        false,
        "not facing",
        format!("{}: {why}", first(faced)),
        faced,
    )
}

/// `act`'s verb: the trick, or the slash at its target's placement.
fn acted(game: Reached, _: &Runner, trick: Trick) -> anyhow::Result<Said> {
    let Reached {
        dev,
        reader,
        gd,
        input,
        ..
    } = game;
    match trick {
        Trick::Move(trick) => Ok(tricked(&moves::act(dev, input, trick)?)),
        Trick::Slash(target) => {
            let files = reader.files();
            let hash = target.hash(dev, files.0)?;
            Ok(slashed(&fight::slash(dev, gd, input, files, hash)?))
        }
    }
}

/// A trick's answer: done as its word when it took Link its way. A
/// slash goes no way: done as swung, with the steps it pressed.
fn tricked(acted: &Acted) -> Said {
    if acted.hour.is_none() {
        let steps = &acted.trace.steps;
        let evidence = json!({ "move": acted.r#move, "steps": steps });
        return Said {
            evidence: Some(evidence),
            ..Said::done("swung", format!("pressed {}", steps.join(", ")))
        };
    }
    let word = serde_json::to_value(acted.r#move).expect("a move is a word");
    let word = match acted.went_right {
        true => word.as_str().unwrap_or("moved").to_owned(),
        false => "not its way".to_owned(),
    };
    unsampled(told(acted.went_right, &word, first(acted), acted))
}

/// A slash and whether the evidence shows it hit.
#[derive(Serialize)]
struct Slashed<'a> {
    #[serde(flatten)]
    fought: &'a Fought,
    hit: bool,
}

/// A slash's answer: done as a hit only on its evidence.
fn slashed(fought: &Fought) -> Said {
    let hit = fought.hit();
    let word = if hit { "hit" } else { "no hit" };
    told(hit, word, first(fought), &Slashed { fought, hit })
}

/// `press`'s steps, each read by the control grammar: refused when there
/// are none, one asks for a shot in any form, or together they outlast
/// the call.
fn stepped(texts: &[String]) -> Result<Vec<Step>, Box<Said>> {
    if texts.is_empty() {
        return Err(Said::refused("nothing to press", "give at least one step").into());
    }
    if texts.iter().any(|t| shot(t)) {
        let why = "a shot takes no picture here: every act saves a frame; `frame` saves one now";
        return Err(Said::refused("bad step", why).into());
    }
    let steps: Vec<Step> = argued("step", texts.iter().map(|t| Step::parse(t)).collect())?;
    argued("steps", trace::timed(&steps, trace::SETTLE))?;
    Ok(steps)
}

/// Whether a step's `text` asks for a shot: alone, held, with a button
/// or with a file after it.
fn shot(text: &str) -> bool {
    let head = text.split('~').next().unwrap_or(text);
    let word = |part: &str| part.split_whitespace().next().unwrap_or("").to_owned();
    head.split('+')
        .any(|part| word(part).eq_ignore_ascii_case("shot"))
}

/// `press`'s verb: the steps played, as far as Link's position can be read.
fn press_steps(
    dev: &impl Sense,
    input: &mut impl Input,
    steps: &[Step],
    settle: f32,
) -> anyhow::Result<Said> {
    Ok(pressed(&trace::pressed(dev, input, steps, settle)?))
}

/// `press`'s answer: how far Link went, his rise and his fall, for as
/// much of the call as his position could be read. The call is done
/// either way: its steps were pressed.
fn pressed(done: &Pressed) -> Said {
    let paused = "nothing answered, as when the game is paused, in a menu or loading";
    let why = match (&done.traced, done.cut) {
        (None, _) => format!(
            "pressed {} steps; Link's position wasn't read: {paused}",
            done.steps.len()
        ),
        (Some(traced), cut) => {
            let numbers = format!(
                "went {:.2} m, {:.2} m at the farthest, rose {:.2} m, fell {:.2} m",
                traced.flat, traced.farthest, traced.rise, traced.fall
            );
            match cut {
                true => format!("{numbers}, as far as it was read; the rest wasn't: {paused}"),
                false => numbers,
            }
        }
    };
    Said {
        unplaced: done.cut,
        ..unsampled(told(true, "pressed", why, done))
    }
}

/// `said` with no trace samples in its evidence, nor the empty list of
/// shots a tool never asks for.
fn unsampled(mut said: Said) -> Said {
    if let Some(Value::Object(fields)) = &mut said.evidence {
        fields.remove("samples");
        fields.remove("shots");
    }
    said
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;
    use zootr_live::nav::trace::{Sample, Traced};

    use super::*;
    use crate::fake_world::call;
    use crate::server::played::{gated, playing, unread};

    /// A placement hash past what a client reads as a number exactly.
    const HASH: u64 = 0xfa4e_0000_0000_0001;

    /// Each tool once, as a game with no parts takes it.
    fn acts() -> Vec<(&'static str, Value)> {
        vec![
            ("move", json!({ "hour": 12, "secs": 1.0 })),
            ("face", json!({ "target": "1,2,3" })),
            ("act", json!({ "move": "backflip" })),
            ("act", json!({ "move": "slash", "target": "FakeDoor" })),
            ("press", json!({ "steps": ["ZL~0.3", "ZL+LUp+X~0.3"] })),
        ]
    }

    #[tokio::test]
    async fn a_bad_argument_is_refused_before_the_game_is_read_and_saves_no_frame() {
        let (client, world) = playing().await;
        for (tool, args, outcome) in [
            ("move", json!({ "hour": 0, "secs": 1.0 }), "bad hour"),
            ("move", json!({ "hour": 13, "secs": 1.0 }), "bad hour"),
            ("move", json!({ "hour": 3, "secs": 0.0 }), "bad secs"),
            ("move", json!({ "hour": 3, "secs": 25.0 }), "bad secs"),
            ("face", json!({ "target": " " }), "bad target"),
            (
                "act",
                json!({ "move": "backflip", "target": "FakeDoor" }),
                "bad target",
            ),
            (
                "act",
                json!({ "move": "slash", "target": "" }),
                "bad target",
            ),
            ("press", json!({ "steps": [] }), "nothing to press"),
            ("press", json!({ "steps": ["FakeButton"] }), "bad step"),
            ("press", json!({ "steps": ["A~0"] }), "bad step"),
            ("press", json!({ "steps": ["wait~70"] }), "bad steps"),
        ] {
            unread(&client, &world, tool, args, outcome).await;
        }
        for steps in [
            json!(["A", "shot"]),
            json!(["Shot~0.1"]),
            json!(["A+shot"]),
            json!(["shot frame.png"]),
        ] {
            let shot = json!({ "steps": steps });
            let said = unread(&client, &world, "press", shot, "bad step").await;
            let why = said["why"].as_str().unwrap();
            assert!(
                why.contains("every act saves a frame; `frame` saves one now"),
                "{said}"
            );
        }
        let (tool, args) = acts().remove(0);
        let first = call(&client, tool, args).await;
        assert_eq!(first["frame"], "f001", "no refusal took a frame: {first}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn each_reaches_the_game_unless_the_box_is_over_or_the_screen_busy_but_press() {
        gated(&acts()).await;
    }

    #[test]
    fn a_slash_at_a_target_has_its_own_time() {
        let rows = |tool: &Tool| (tool.name, tool.role, tool.budget);
        assert_eq!(rows(&ACT_AT), ("act", Role::Act, graced(drive::BUDGET)));
        assert_eq!(rows(&ACT), ("act", Role::Act, graced(moves::BUDGET)));
        assert_eq!(rows(&PRESS).1, Role::Clears);
    }

    fn moved_by(contact: Contact) -> Moved {
        Moved {
            hour: 12,
            secs: 1.0,
            expected: 5.0,
            moved: 1.0,
            contact,
            link: [1.0, 2.0, 3.0],
            on_mesh: true,
            there: None,
        }
    }

    #[test]
    fn move_is_done_where_it_went_and_gives_up_where_it_was_stopped() {
        let free = moved(&moved_by(Contact::Free));
        assert_eq!(
            (free.kind, free.outcome.as_str()),
            (crate::Kind::Done, "free")
        );
        assert_eq!(free.evidence.unwrap()["verdict"], "free");
        let dropped = moved(&moved_by(Contact::Dropped(1.5)));
        assert_eq!(dropped.outcome, "dropped");
        assert!(dropped.why.contains("dropped 1.5 m"), "{dropped}");
        for (contact, word) in [
            (Contact::Blocked, "blocked"),
            (Contact::Cornered, "cornered"),
            (Contact::VoidedOut, "voided out"),
        ] {
            let said = moved(&moved_by(contact));
            assert_eq!(
                (said.kind, said.outcome.as_str()),
                (crate::Kind::GaveUp, word)
            );
        }
    }

    #[test]
    fn face_says_whether_link_faces_it() {
        let faced = |facing| Faced {
            target: HASH.to_string(),
            facing,
            off: 2.5,
            swimming: false,
            turned: 40.0,
            astray: 5.0,
        };
        let facing = face_said(&faced(true)).result().structured_content.unwrap();
        assert_eq!(
            (&facing["kind"], &facing["outcome"]),
            (&json!("done"), &json!("facing"))
        );
        assert_eq!(facing["evidence"]["target"], HASH.to_string());
        let not = face_said(&faced(false));
        assert_eq!(
            (not.kind, not.outcome.as_str()),
            (crate::Kind::GaveUp, "not facing")
        );
    }

    /// A run's `face` said facing, 0 turned, with Link 17 degrees off, and
    /// the next `move` went that far astray (2026-12-07).
    #[test]
    fn face_says_how_far_off_his_facing_he_stands_even_facing() {
        let faced = Faced {
            target: "1,2,3".into(),
            facing: true,
            off: 18.9,
            swimming: false,
            turned: 12.0,
            astray: 3.0,
        };
        assert_eq!(
            face_said(&faced).why,
            "facing 1,2,3, 18.9 m off, 3 deg off his facing"
        );
    }

    /// A run's `face` gave up four times in the Wasteland's sand with no
    /// word of why, and lagged on moving platforms.
    #[test]
    fn face_that_fails_says_plainly_why() {
        let faced = |turned| Faced {
            target: "1,2,3".into(),
            facing: false,
            off: 18.9,
            swimming: false,
            turned,
            astray: 70.0,
        };
        let held = face_said(&faced(1.0));
        assert_eq!(
            held.why,
            "not facing 1,2,3, 18.9 m off, 70 deg off his facing: the taps never turned \
             him, as when sand or a hold keeps him; `move` turns him as he walks"
        );
        let swung = face_said(&faced(35.0));
        assert_eq!(
            swung.why,
            "not facing 1,2,3, 18.9 m off, 70 deg off his facing: he turned 35 deg and \
             ended off it, as when what he stands on moves or turns him; face again once \
             it stops, or `move` by the hour"
        );
    }

    fn traced() -> Traced {
        let samples = vec![
            Sample {
                t: 0.0,
                at: [0.0; 3],
            },
            Sample {
                t: 1.0,
                at: [3.0, 0.5, 4.0],
            },
        ];
        Traced {
            steps: vec!["ZL~0.3".into()],
            start: [0.0; 3],
            end: [3.0, 0.5, 4.0],
            flat: 5.0,
            farthest: 5.0,
            rise: 0.5,
            fall: 0.0,
            level: None,
            level_flat: None,
            shots: vec![],
            samples,
        }
    }

    #[test]
    fn press_and_a_trick_say_where_link_went_without_their_samples() {
        let said = pressed(&Pressed {
            steps: traced().steps,
            traced: Some(traced()),
            cut: false,
        });
        assert_eq!(
            (said.kind, said.outcome.as_str(), said.why.as_str()),
            (
                crate::Kind::Done,
                "pressed",
                "went 5.00 m, 5.00 m at the farthest, rose 0.50 m, fell 0.00 m"
            )
        );
        let evidence = said.evidence.unwrap();
        assert!(evidence.get("samples").is_none(), "{evidence}");
        assert!(evidence.get("shots").is_none(), "{evidence}");
        assert_eq!(evidence["end"], json!([3.0, 0.5, 4.0]));
        let trick = |went_right| Acted {
            r#move: Move::SidehopLeft,
            hour: Some(9),
            went_right,
            trace: traced(),
        };
        let hopped = tricked(&trick(true));
        assert_eq!(
            (hopped.kind, hopped.outcome.as_str()),
            (crate::Kind::Done, "sidehop-left")
        );
        assert!(!hopped.why.contains('\n'), "{hopped}");
        assert!(hopped.evidence.unwrap().get("samples").is_none());
        let astray = tricked(&trick(false));
        assert_eq!(
            (astray.kind, astray.outcome.as_str()),
            (crate::Kind::GaveUp, "not its way")
        );
    }

    #[test]
    fn press_in_a_menu_is_done_and_says_what_it_could_not_read() {
        let steps: Vec<String> = ["Minus", "wait~2"].map(Into::into).into();
        let menu = |traced, cut| {
            pressed(&Pressed {
                steps: steps.clone(),
                traced,
                cut,
            })
        };
        let none = menu(None, true);
        assert_eq!(
            (none.kind, none.outcome.as_str(), none.why.as_str()),
            (
                crate::Kind::Done,
                "pressed",
                "pressed 2 steps; Link's position wasn't read: nothing answered, as when the game is paused, in a menu or loading"
            )
        );
        assert_eq!(
            none.evidence.unwrap(),
            json!({ "steps": steps, "cut": true })
        );
        assert!(none.unplaced, "no position read after the act");
        let part = menu(Some(traced()), true);
        assert!(part.unplaced);
        assert!(!menu(Some(traced()), false).unplaced);
        assert_eq!(
            (part.kind, part.outcome.as_str()),
            (crate::Kind::Done, "pressed")
        );
        assert_eq!(
            part.why,
            "went 5.00 m, 5.00 m at the farthest, rose 0.50 m, fell 0.00 m, as far as it was \
             read; the rest wasn't: nothing answered, as when the game is paused, in a menu or loading"
        );
        let evidence = part.evidence.unwrap();
        assert_eq!(
            (&evidence["end"], &evidence["cut"]),
            (&json!([3.0, 0.5, 4.0]), &json!(true))
        );
        assert!(evidence.get("samples").is_none(), "{evidence}");
    }

    /// A game nothing answers Link's position in.
    struct Silent;

    impl Sense for Silent {
        fn link(&self) -> anyhow::Result<[f32; 3]> {
            Err(zootr_live::dev::Unpicked.into())
        }

        fn yaw(&self) -> anyhow::Result<f32> {
            unreachable!()
        }

        fn state(&self) -> anyhow::Result<zootr_live::dev::State> {
            unreachable!()
        }

        fn hearts(&self) -> anyhow::Result<i32> {
            unreachable!()
        }

        fn busy(&self) -> anyhow::Result<bool> {
            unreachable!()
        }

        fn shown(&self) -> anyhow::Result<String> {
            unreachable!()
        }
    }

    /// Hands that note each line queued.
    struct Noting(Vec<String>);

    impl Input for Noting {
        fn running(&self) -> bool {
            true
        }

        fn launch(&mut self, _: Option<&std::path::Path>) -> anyhow::Result<()> {
            Ok(())
        }

        fn keys(&self) -> anyhow::Result<()> {
            Ok(())
        }

        fn hold(&mut self, _: &str, _: u64) -> anyhow::Result<()> {
            unreachable!()
        }

        fn stick(&mut self, _: &str, _: u64) -> anyhow::Result<()> {
            unreachable!()
        }

        fn shot(&mut self, _: &std::path::Path) -> anyhow::Result<()> {
            unreachable!()
        }

        fn queue(&mut self, line: &str) -> anyhow::Result<()> {
            self.0.push(line.into());
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_press_nothing_answers_is_done_and_no_read_of_where_link_stands_follows() {
        let (run, fakes) = crate::fake::Fakes::run([]);
        let frame = crate::frame::Frame::default();
        frame.hold(run).await;
        let verb = |game: &mut dyn crate::frame::Play, steps: Vec<Step>| {
            let mut hands = Noting(vec![]);
            let said = press_steps(&Silent, &mut hands, &steps, 0.0)?;
            Ok((crate::frame::completed(game, said, &mut false), hands.0))
        };
        let steps = stepped(&["Minus".into(), "wait~0.1".into()]).unwrap();
        let ended = std::future::pending();
        let ran = frame.gated("press", Duration::from_secs(10), ended, |_| Ok(steps), verb);
        let (said, queued) = ran.await.unwrap();
        assert_eq!(
            (said.kind, said.outcome.as_str()),
            (crate::Kind::Done, "pressed")
        );
        assert!(
            said.why
                .starts_with("pressed 2 steps; Link's position wasn't read"),
            "{said}"
        );
        assert_eq!(queued, ["Minus~0.15"]);
        assert_eq!(fakes.states.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(said.link.is_none(), "{said}");
    }

    #[test]
    fn a_bare_slash_is_done_as_swung_with_its_steps_and_no_way() {
        let slash = Acted {
            r#move: Move::Slash,
            hour: None,
            went_right: true,
            trace: Traced {
                steps: vec!["ZL~0.3".into(), "ZL+Y~0.2".into()],
                ..traced()
            },
        };
        let said = tricked(&slash);
        assert_eq!(
            (said.kind, said.outcome.as_str(), said.why.as_str()),
            (crate::Kind::Done, "swung", "pressed ZL~0.3, ZL+Y~0.2")
        );
        let evidence = said.evidence.unwrap();
        assert_eq!(
            evidence,
            json!({ "move": "slash", "steps": ["ZL~0.3", "ZL+Y~0.2"] }),
            "no way, no distance"
        );
    }

    #[test]
    fn a_slash_is_done_on_the_evidence_of_a_hit_its_target_as_text() {
        let fought = |life| Fought {
            r#move: Move::Slash,
            target: HASH,
            off: 1.0,
            life,
            live: true,
            there: true,
            hearts: (12, 12),
            flags: vec![],
            changed: vec!["FakeRupees 0 -> 5".into(), "#63696a32 1 -> 2".into()],
        };
        let hit = slashed(&fought(Some((2, 0)))).result();
        let hit = hit.structured_content.unwrap();
        assert_eq!(
            (&hit["kind"], &hit["outcome"]),
            (&json!("done"), &json!("hit"))
        );
        assert_eq!(hit["evidence"]["target"], HASH.to_string(), "{hit}");
        assert_eq!(hit["evidence"]["hit"], true);
        assert_eq!(hit["evidence"]["changed"], json!(["FakeRupees 0 -> 5"]));
        assert_eq!(hit["evidence"]["unnamed"], 1);
        assert_eq!(hit["why"], format!("Slash at {HASH}: hit, 1.0 m off"));
        let missed = slashed(&fought(Some((2, 2))));
        assert_eq!(
            (missed.kind, missed.outcome.as_str()),
            (crate::Kind::GaveUp, "no hit")
        );
        let never = Fought {
            live: false,
            there: false,
            ..fought(None)
        };
        let never = slashed(&never);
        assert_eq!(
            (never.kind, never.outcome.as_str()),
            (crate::Kind::GaveUp, "no hit"),
            "a target never there wasn't hit: {never}"
        );
        assert!(
            never.why.contains("no live target before the swing"),
            "{}",
            never.why
        );
    }
}
