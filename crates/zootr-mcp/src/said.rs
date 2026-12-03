//! What every tool says back: one shape, whatever the tool.

use std::fmt;

use rmcp::model::CallToolResult;
use serde::Serialize;
use serde_json::Value;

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
    pub link: Option<Value>,
    /// Whether an event is still playing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    /// The id of the frame saved as the call ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock: Option<Clock>,
}

/// Minutes used of the run's box and of the question's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Clock {
    pub run: u32,
    pub question: u32,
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
            clock: None,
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

    /// The tool result: structured, and never `isError`.
    pub fn result(&self) -> CallToolResult {
        CallToolResult::structured(serde_json::to_value(self).expect("a Said is plain JSON"))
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
    fn each_kind_reads_as_its_word() {
        let words = [Kind::Done, Kind::GaveUp, Kind::Refused].map(|k| json!(k));
        assert_eq!(words, [json!("done"), json!("gave up"), json!("refused")]);
    }
}
