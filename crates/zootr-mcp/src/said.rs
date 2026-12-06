//! What every tool says back: one shape, whatever the tool.

use std::fmt;

use rmcp::model::{CallToolResult, ContentBlock};
use serde::Serialize;
use serde_json::Value;
use zootr::world::Era;
use zootr_live::nav::bounds::Where;
use zootr_live::target;

/// The largest whole number every client reads exactly: most read a JSON
/// number as a double.
const EXACT: u64 = 1 << 53;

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
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Kind::Done => "done",
            Kind::GaveUp => "gave up",
            Kind::Refused => "refused",
        })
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

    /// The library's typed refusal `err` is, as an answer: the server
    /// didn't try. `None` for any other error.
    pub fn refusal(err: &anyhow::Error) -> Option<Self> {
        let refused = err.downcast_ref::<target::Refused>()?;
        let evidence = serde_json::to_value(refused).expect("a refusal is plain JSON");
        let outcome = evidence["refused"].as_str().unwrap_or("refused").to_owned();
        Some(Self {
            evidence: Some(evidence),
            ..Self::refused(&outcome, refused.to_string())
        })
    }

    /// The tool result: structured, every number past [`EXACT`] as text,
    /// its picture after, and never `isError`.
    pub fn result(&self) -> CallToolResult {
        let mut value = serde_json::to_value(self).expect("a Said is plain JSON");
        texted(&mut value);
        let mut result = CallToolResult::structured(value);
        if let Some(jpeg) = &self.picture {
            let image = ContentBlock::image(zootr::vision::base64(jpeg), "image/jpeg");
            result.content.push(image);
        }
        result
    }
}

/// `value` with every whole number past [`EXACT`] as its digits.
fn texted(value: &mut Value) {
    match value {
        Value::Number(n) if n.as_u64().is_some_and(|n| n > EXACT) => {
            *value = Value::String(n.to_string());
        }
        Value::Array(items) => items.iter_mut().for_each(texted),
        Value::Object(fields) => fields.values_mut().for_each(texted),
        _ => {}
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
    fn a_number_past_what_a_client_reads_exactly_goes_out_as_text_wherever_it_is() {
        let big = EXACT + 1;
        let said = Said {
            evidence: Some(json!({ "hash": big, "things": [{ "hash": big }, { "hash": 7 }] })),
            ..Said::done("FakeDone", "fake")
        };
        let evidence = &said.result().structured_content.unwrap()["evidence"];
        let text = json!(big.to_string());
        assert_eq!(evidence["hash"], text);
        assert_eq!(evidence["things"][0]["hash"], text);
        assert_eq!(evidence["things"][1]["hash"], 7);
        let exact = Said {
            evidence: Some(json!({ "seed": EXACT })),
            ..Said::done("FakeDone", "fake")
        };
        let evidence = &exact.result().structured_content.unwrap()["evidence"];
        assert_eq!(evidence["seed"], EXACT);
    }

    #[test]
    fn a_typed_refusal_of_the_library_is_refused_with_its_list() {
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
    }

    #[test]
    fn each_kind_reads_as_its_word() {
        let words = [Kind::Done, Kind::GaveUp, Kind::Refused].map(|k| json!(k));
        assert_eq!(words, [json!("done"), json!("gave up"), json!("refused")]);
    }
}
