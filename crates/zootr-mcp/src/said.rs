//! What every tool says back: one shape, whatever the tool.

use std::fmt;

use rmcp::model::{CallToolResult, ContentBlock};
use serde::Serialize;
use serde_json::Value;
use zootr_derive::nav::bounds::Where;
use zootr_game::gamedata::GameData;
use zootr_game::world::Era;
use zootr_live::dev::{Ungiven, UnknownPlace, arrive, climb, event, slay};
use zootr_live::gear;
use zootr_live::target;

/// The largest whole number every client reads exactly: most read a JSON
/// number as a double.
const EXACT: u64 = 1 << 53;

/// The keys whose numbers are ids (a placement's hash, a seed, a live
/// actor's model): text whatever their size, so a client sends back what
/// it read.
const IDS: [&str; 6] = ["hash", "seed", "abyss", "target", "holder", "model"];

/// How a call ended. Each is an answer, never a protocol error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Kind {
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "gave up")]
    GaveUp,
    /// The server didn't try.
    #[serde(rename = "refused")]
    Refused,
}

impl fmt::Display for Kind {
    /// The word it serializes as.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.serialize(f)
    }
}

/// A tool's answer. A field with nothing to say is left out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Said {
    pub kind: Kind,
    /// The verb's own word for how it went.
    pub outcome: String,
    /// One line on why.
    pub why: String,
    /// What moved, or what was read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    /// Whether an event is still playing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    /// The id of the frame saved as the call ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    /// Why an act's frame is missing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unframed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock: Option<Clock>,
    /// A JPEG the answer shows, beside its fields.
    #[serde(skip)]
    pub picture: Option<Vec<u8>>,
    /// The verb found Link's position unreadable, so the answer's finish
    /// doesn't wait on it again.
    #[serde(skip)]
    pub unplaced: bool,
}

/// Minutes used of the run's box and of the question's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Clock {
    pub run: u32,
    pub question: u32,
}

/// Where Link is and what he has, as far as it could be read.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Link {
    pub map: String,
    /// Where he stands, `x,y,z`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// The part of the map he stands in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    pub age: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hearts: Option<f32>,
    /// The menu's name for what ZR holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zr: Option<String>,
}

impl Link {
    /// Link where he stands, with nothing he has read yet.
    pub fn placed(placed: &Where) -> Self {
        Self {
            at: Some(placed.at.clone()),
            part: placed.part.clone(),
            ..Self::on(&placed.map, placed.child)
        }
    }

    /// Link on `map`, a child or not, his place unread.
    pub fn on(map: &str, child: bool) -> Self {
        Self {
            map: map.into(),
            at: None,
            part: None,
            age: Era::from(child).to_string(),
            hearts: None,
            zr: None,
        }
    }
}

/// The tool that begins the run.
pub(crate) const START: &str = "start";
/// The tool that ends it.
pub(crate) const FINISH: &str = "finish";
/// The tool that answers its open question.
pub(crate) const ANSWER: &str = "answer";

/// The outcome of a `start` or a `finish` that names another start than the
/// run's. The relay keeps the run open on it.
pub(crate) const ANOTHER_START: &str = "another start";

/// The outcome of a `start` whose slot had a game up, which ends the run.
/// The relay lets the run go on it.
pub(crate) const GAME_UP: &str = "a game is up";

impl Said {
    fn new(kind: Kind, outcome: &str, why: impl Into<String>) -> Self {
        Self {
            kind,
            outcome: outcome.into(),
            why: why.into(),
            evidence: None,
            link: None,
            open: None,
            frame: None,
            unframed: None,
            clock: None,
            picture: None,
            unplaced: false,
        }
    }

    pub fn done(outcome: &str, why: impl Into<String>) -> Self {
        Self::new(Kind::Done, outcome, why)
    }

    pub fn gave_up(outcome: &str, why: impl Into<String>) -> Self {
        Self::new(Kind::GaveUp, outcome, why)
    }

    pub fn refused(outcome: &str, why: impl Into<String>) -> Self {
        Self::new(Kind::Refused, outcome, why)
    }

    /// `zootr-live`'s typed refusal `err` is, as an answer: the server
    /// didn't try. Its line points to the tool that lists what it takes.
    /// `None` for any other error.
    pub fn refusal(err: &anyhow::Error) -> Option<Self> {
        let (evidence, why) = if let Some(refused) = err.downcast_ref::<target::Refused>() {
            (plain(refused), worded(refused))
        } else if let Some(refused) = err.downcast_ref::<arrive::Refused>() {
            (plain(refused), refused.to_string())
        } else if let Some(refused) = err.downcast_ref::<gear::Refused>() {
            (plain(refused), unwielded(refused))
        } else if let Some(refused) = err.downcast_ref::<slay::Refused>() {
            (plain(refused), unslain(refused))
        } else if let Some(refused) = err.downcast_ref::<climb::Refused>() {
            (plain(refused), refused.to_string())
        } else if let Some(ungiven) = err.downcast_ref::<Ungiven>() {
            let mut evidence = plain(ungiven);
            evidence["refused"] = "ungiven".into();
            (evidence, ungave(ungiven))
        } else if let Some(unknown) = err.downcast_ref::<event::Unknown>() {
            let mut evidence = plain(unknown);
            evidence["refused"] = "unknown event".into();
            (
                evidence,
                format!("{unknown}. `find` of kind event lists them"),
            )
        } else {
            let unknown = err.downcast_ref::<UnknownPlace>()?;
            let mut evidence = plain(unknown);
            evidence["refused"] = "unknown place".into();
            (evidence, unarrived(unknown))
        };
        let outcome = evidence["refused"].as_str().unwrap_or("refused");
        let outcome = outcome.replace('_', " ");
        Some(Self {
            evidence: Some(evidence),
            ..Self::refused(&outcome, why)
        })
    }

    /// The tool result: structured, every number past [`EXACT`] as text,
    /// its picture after, and never `isError`.
    pub fn result(&self) -> CallToolResult {
        let mut value = serde_json::to_value(self).expect("a Said is plain JSON");
        texted(&mut value);
        let mut result = CallToolResult::structured(value);
        if let Some(jpeg) = &self.picture {
            let image = ContentBlock::image(zootr_game::vision::base64(jpeg), "image/jpeg");
            result.content.push(image);
        }
        result
    }
}

/// `value` with every id ([`IDS`]) and every other whole number past
/// [`EXACT`] as its digits.
fn texted(value: &mut Value) {
    match value {
        Value::Number(n) if n.as_u64().is_some_and(|n| n > EXACT) => {
            *value = Value::String(n.to_string());
        }
        Value::Array(items) => items.iter_mut().for_each(texted),
        Value::Object(fields) => {
            (fields.iter_mut()).for_each(|(key, value)| match IDS.contains(&key.as_str()) {
                true => id(value),
                false => texted(value),
            })
        }
        _ => {}
    }
}

/// `value`, an id or a list of them, each whole number as its digits: a
/// point under an id's key stays numbers.
fn id(value: &mut Value) {
    match value {
        Value::Number(n) if !n.is_f64() => *value = Value::String(n.to_string()),
        Value::Array(items) => items.iter_mut().for_each(id),
        _ => texted(value),
    }
}

/// `evidence` with each list of values that changed (`changed`) cut to
/// those the game names, the rest counted beside it as `unnamed`: a
/// player reads no bare hash. Flags stay whole.
pub fn cut(evidence: &mut Value) {
    match evidence {
        Value::Object(fields) => {
            if let Some(Value::Array(changed)) = fields.get_mut("changed") {
                let all = changed.len();
                changed.retain(|line| line.as_str().is_some_and(|l| !GameData::unnamed(l)));
                let unnamed = all - changed.len();
                fields.insert("unnamed".into(), unnamed.into());
            }
            fields.values_mut().for_each(cut);
        }
        Value::Array(items) => items.iter_mut().for_each(cut),
        _ => {}
    }
}

/// A refusal as JSON.
fn plain(refused: &impl Serialize) -> Value {
    serde_json::to_value(refused).expect("a refusal is plain JSON")
}

/// A target `zootr-live` refuses, in a line that points to `find`.
fn worded(refused: &target::Refused) -> String {
    let find = "`find` of kind thing lists the placements of Link's map by part of a name, with \
                their hashes";
    match refused {
        target::Refused::Point { target } => {
            format!("{target} is a point: this takes a placement, by its hash or its name")
        }
        target::Refused::Loose { target } => format!(
            "{target} is a loose drop: this takes a placement, by its hash or its name. `use` and \
             `go` take a drop"
        ),
        target::Refused::Unplaced {
            target,
            map,
            nearest,
        } => match nearest.is_empty() {
            true => format!("{target} isn't placed in {map}: {find}"),
            false => format!(
                "{target} isn't placed in {map}. Closest it places: {}. {find}",
                nearest.join(", ")
            ),
        },
        target::Refused::Several {
            target,
            map,
            matches,
        } => format!(
            "{target} names {} placements in {map}: give one's hash, from the evidence's \
             matches, nearest Link first",
            matches.len()
        ),
    }
}

/// An item `zootr-live` refuses, in a line that points to `find` where a
/// name is wrong.
fn unwielded(refused: &gear::Refused) -> String {
    match refused {
        gear::Refused::Unnamed { .. } => {
            format!("{refused}. `find` of kind item lists the names it takes")
        }
        _ => refused.to_string(),
    }
}

/// An enemy `zootr-live` refuses, in a line that points to `find` where a
/// name is wrong.
fn unslain(refused: &slay::Refused) -> String {
    match refused {
        slay::Refused::Unnamed { .. } => format!(
            "{refused}. `find` of kind thing lists the placements of Link's map, its enemies \
             among them"
        ),
        _ => refused.to_string(),
    }
}

/// What can't be given, in a line that points to `find`.
fn ungave(ungiven: &Ungiven) -> String {
    let item = &ungiven.item;
    let find = "`find` of kind item lists the names it takes";
    if ungiven.instead.is_some() {
        return ungiven.to_string();
    }
    match ungiven.closest.is_empty() {
        true => format!("{item} isn't an item Link can be given: {find}"),
        false => format!(
            "{item} isn't an item Link can be given. Closest: {}. {find}",
            ungiven.closest.join(", ")
        ),
    }
}

/// A map spot no exit arrives at, in a line that points to `find`.
fn unarrived(unknown: &UnknownPlace) -> String {
    let place = &unknown.place;
    match unknown.close.is_empty() {
        true => format!("{place} isn't an arrival point: `find` of kind place lists them"),
        false => format!(
            "{place} isn't an arrival point. Close: {}",
            unknown.close.join(", ")
        ),
    }
}

impl fmt::Display for Said {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}, {}", self.kind, self.outcome, self.why)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_give_up_is_an_answer_with_nothing_unsaid_invented() {
        let said = Said::gave_up("out of time", "the game didn't answer within 10 s");
        assert_eq!(
            said.to_string(),
            "gave up: out of time, the game didn't answer within 10 s"
        );
        let result = said.result();
        assert_eq!(result.is_error, Some(false));
        assert_eq!(
            result.structured_content,
            Some(json!({
                "kind": "gave up",
                "outcome": "out of time",
                "why": "the game didn't answer within 10 s",
            }))
        );
    }

    #[test]
    fn an_id_goes_out_as_text_and_any_other_number_past_what_a_client_reads_exactly() {
        let big = EXACT + 1;
        let said = Said {
            evidence: Some(json!({
                "seed": 7,
                "things": [{ "hash": big }, { "hash": 7 }],
                "matches": [{ "hash": 9, "at": [1.0, 2.0, 3.0] }],
                "where": { "abyss": 12 },
                "near": [{ "model": 13 }],
                "count": big,
                "exact": EXACT,
            })),
            ..Said::done("FakeDone", "fake")
        };
        let evidence = &said.result().structured_content.unwrap()["evidence"];
        assert_eq!(evidence["seed"], "7");
        assert_eq!(evidence["things"][0]["hash"], big.to_string());
        assert_eq!(evidence["things"][1]["hash"], "7");
        assert_eq!(evidence["matches"][0]["hash"], "9");
        assert_eq!(evidence["matches"][0]["at"], json!([1.0, 2.0, 3.0]));
        assert_eq!(evidence["where"]["abyss"], "12");
        assert_eq!(evidence["near"][0]["model"], "13");
        assert_eq!(evidence["count"], big.to_string());
        assert_eq!(evidence["exact"], EXACT);
        let point = Said {
            evidence: Some(json!({ "target": [1.5, 2.0, 3.0] })),
            ..Said::done("FakeDone", "fake")
        };
        let evidence = &point.result().structured_content.unwrap()["evidence"];
        assert_eq!(
            evidence["target"],
            json!([1.5, 2.0, 3.0]),
            "a point is no id"
        );
    }

    #[test]
    fn an_item_the_library_refuses_is_refused_in_words_and_points_to_find_for_a_name() {
        let unnamed = gear::Refused::Unnamed {
            item: "FakeSlingshot".into(),
            closest: vec!["FakeSling".into()],
        };
        let said = Said::refusal(&anyhow::Error::new(unnamed)).unwrap();
        assert_eq!(
            (said.kind, said.outcome.as_str()),
            (Kind::Refused, "unnamed")
        );
        assert!(
            said.why
                .ends_with("`find` of kind item lists the names it takes")
        );
        let off = gear::Refused::OffMenu {
            item: "FakeBag".into(),
        };
        let said = Said::refusal(&anyhow::Error::new(off)).unwrap();
        assert_eq!(said.outcome, "off menu", "{said}");
        assert_eq!(said.evidence.unwrap()["refused"], "off_menu");
    }

    #[test]
    fn a_changed_list_keeps_what_the_game_names_and_counts_the_rest() {
        let mut evidence = json!({
            "flags": ["#63696a32 false -> true"],
            "changed": ["FakeRupees 0 -> 20", "#63696a32[2] 0 -> 1", "#FakeLabel 1 -> 2"],
            "report": { "changed": ["#0000beef (our label) 1 -> 2"] },
        });
        cut(&mut evidence);
        assert_eq!(
            evidence["changed"],
            json!(["FakeRupees 0 -> 20", "#FakeLabel 1 -> 2"])
        );
        assert_eq!(evidence["unnamed"], 1);
        assert_eq!(
            evidence["flags"],
            json!(["#63696a32 false -> true"]),
            "flags stay whole"
        );
        assert_eq!(evidence["report"]["changed"], json!([]));
        assert_eq!(evidence["report"]["unnamed"], 1);
    }

    #[test]
    fn a_typed_refusal_of_the_library_is_refused_with_its_list_and_points_to_a_tool() {
        let refused = target::Refused::Several {
            target: "FakeDoor".into(),
            map: "FakeHill_Child".into(),
            matches: vec![],
        };
        let said = Said::refusal(&anyhow::Error::new(refused).context("fake")).unwrap();
        assert_eq!(
            (said.kind, said.outcome.as_str()),
            (Kind::Refused, "several")
        );
        assert!(
            said.why.starts_with("FakeDoor names 0 placements"),
            "{said}"
        );
        assert_eq!(said.evidence.unwrap()["map"], "FakeHill_Child");
        assert!(Said::refusal(&anyhow::anyhow!("fake")).is_none());
        let unplaced = target::Refused::Unplaced {
            target: "FakeDoor".into(),
            map: "FakeHill_Child".into(),
            nearest: vec!["FakeDoorway".into()],
        };
        let other = arrive::Refused::OtherAge {
            target: "FakeDoor".into(),
            age: Era::Child,
            asked: Era::Adult,
        };
        let unknown = UnknownPlace {
            place: "FakeHill_Child/FakeNowhere".into(),
            close: vec![],
        };
        for (err, outcome, why) in [
            (
                anyhow::Error::new(unplaced),
                "unplaced",
                "Closest it places: FakeDoorway. `find` of kind thing",
            ),
            (
                anyhow::Error::new(other),
                "other age",
                "a warp as adult takes a MAP/SPOT",
            ),
            (
                anyhow::Error::new(unknown),
                "unknown place",
                "`find` of kind place lists them",
            ),
        ] {
            let said = Said::refusal(&err).unwrap();
            assert_eq!(said.outcome, outcome, "{said}");
            assert!(said.why.contains(why), "{said}");
            assert!(!said.why.contains("zootr"), "{said}");
            assert!(!said.why.contains('\n'), "{said}");
        }
    }

    #[test]
    fn each_kind_reads_as_its_word() {
        let words = [Kind::Done, Kind::GaveUp, Kind::Refused].map(|k| json!(k));
        assert_eq!(words, [json!("done"), json!("gave up"), json!("refused")]);
    }
}
