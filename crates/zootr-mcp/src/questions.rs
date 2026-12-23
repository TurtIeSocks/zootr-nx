//! `answer`: a verdict on the open question, resting on frames of this
//! run, with the question's `yes` goals as they read at the answer.

use std::fmt;

use rmcp::schemars;
use serde::{Deserialize, Serialize};
use serde_json::json;
use zootr_live::dev::Goal;

use crate::boxes::asked;
use crate::frame::Play;
use crate::run::Runner;
use crate::said::Said;
use crate::shots::Evidenced;
use crate::start::Question;

/// What a player found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub enum Verdict {
    #[serde(rename = "yes")]
    Yes,
    #[serde(rename = "no")]
    No,
    #[serde(rename = "couldn't test")]
    CouldntTest,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Verdict::Yes => "yes",
            Verdict::No => "no",
            Verdict::CouldntTest => "couldn't test",
        })
    }
}

/// `answer`'s arguments.
#[derive(Clone, Deserialize, Serialize, schemars::JsonSchema)]
pub struct Answer {
    /// The open question's number, from 1. For example `1`.
    pub question: usize,
    /// Yes, no or couldn't test. For example `yes`.
    pub verdict: Verdict,
    /// The ids of this run's frames the verdict rests on: at least one. For
    /// example `["f003"]`.
    pub frames: Vec<String>,
    /// What was seen, in a line or two. For example `the door opened on the
    /// first press`.
    #[serde(default)]
    pub note: String,
}

/// A frame an answer rests on: its evidence, or why it couldn't be saved.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Cited {
    Saved(Evidenced),
    Unsaved { frame: String, unsaved: String },
}

impl fmt::Display for Cited {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Saved(saved) => {
                let file = saved.path.file_name().unwrap_or_default();
                write!(f, "{} ({})", saved.frame, file.display())
            }
            Self::Unsaved { frame, unsaved } => write!(f, "{frame} (not saved: {unsaved})"),
        }
    }
}

/// A question answered.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answered {
    pub question: usize,
    pub ask: String,
    pub verdict: Verdict,
    pub note: String,
    pub frames: Vec<Cited>,
    /// The question's `yes` goals as they read at the answer.
    pub goals: Vec<Goal>,
    /// Its minutes, from the answer before it.
    pub minutes: u32,
}

impl Answered {
    /// Question `n`, `question`, answered `verdict`, with nothing more.
    pub fn new(n: usize, question: &Question, verdict: Verdict) -> Self {
        Self {
            question: n,
            ask: question.ask.clone(),
            verdict,
            note: String::new(),
            frames: Vec::new(),
            goals: Vec::new(),
            minutes: 0,
        }
    }
}

impl fmt::Display for Answered {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "question {}: {}", self.question, self.verdict)?;
        if !self.goals.is_empty() {
            let met = self.goals.iter().filter(|g| g.met).count();
            write!(f, ", {met} of {} goals met as they read", self.goals.len())?;
        }
        Ok(())
    }
}

/// An answer that may be given: its question open, its frames this
/// run's.
pub(crate) struct Answerable {
    answer: Answer,
    question: Question,
    /// The frames it cites, by id.
    ids: Vec<String>,
}

impl Runner {
    /// `answer`, refused from the run's records alone unless it answers
    /// the open question and cites only frames of this run, at least
    /// one.
    pub(crate) fn answerable(&self, answer: Answer) -> Result<Answerable, Box<Said>> {
        let question = self.boxes.answering(answer.question)?;
        if answer.frames.is_empty() {
            let why = "an answer cites at least one frame of this run, by its id (f003) or the \
                       name frame gave it: every act saves one, and see and frame save one now";
            return Err(Said::refused("no frame", why).into());
        }
        let ids = (answer.frames.iter())
            .map(|cited| self.shots.cited(cited))
            .collect::<Result<_, _>>()?;
        Ok(Answerable {
            answer,
            question,
            ids,
        })
    }

    /// `answer` kept with no game to read, when it's a couldn't test: that's
    /// often said of a game that has quit or hung.
    pub(crate) fn answer_unread(&self, answer: Answer) -> Option<Said> {
        if answer.verdict != Verdict::CouldntTest {
            return None;
        }
        let answerable = self.answerable(answer).ok()?;
        self.answer_open(None, answerable).ok()
    }

    /// An `answerable` answer, given: its goals read from `game`, its
    /// frames made evidence, the next question opened.
    pub(crate) fn answer_open(
        &self,
        game: Option<&mut dyn Play>,
        answerable: Answerable,
    ) -> anyhow::Result<Said> {
        let Answerable {
            answer,
            question,
            ids,
        } = answerable;
        // Goals that can't be read give a yes or a no up: nothing is kept.
        let goals = match game {
            Some(game) if !question.yes.is_empty() => match game.goals(&question.yes) {
                Ok(goals) => goals,
                Err(e) if answer.verdict != Verdict::CouldntTest => return Err(e),
                Err(_) => Vec::new(),
            },
            _ => Vec::new(),
        };
        let caption = format!("question {}: {}", answer.question, answer.verdict);
        let frames = (ids.iter())
            .map(|id| match self.shots.evidence(id, id, &caption) {
                Ok(evidenced) => Cited::Saved(evidenced),
                Err(e) => Cited::Unsaved {
                    frame: id.clone(),
                    unsaved: format!("{e:#}"),
                },
            })
            .collect();
        let mut answered = Answered {
            note: answer.note,
            frames,
            goals,
            ..Answered::new(answer.question, &question, answer.verdict)
        };
        let next = self.boxes.answer(self.world.now(), &mut answered);
        let then = match &next {
            Some((n, question)) => format!("question {n} is open: {}", question.ask),
            None => "every question is answered: call finish".into(),
        };
        Ok(Said {
            evidence: Some(json!({
                "answered": answered,
                "next": next.map(|(n, q)| asked(n, &q)),
            })),
            ..Said::done("answered", format!("{answered}; {then}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use serde_json::{Value, json};

    use crate::fake::Act;
    use crate::fake_world::{Client, FakeWorld, QUICK, call, client, served};
    use crate::frame::SENSE;

    /// A run on a fake world, in play.
    async fn playing() -> (Client, FakeWorld) {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", json!({ "name": "fake-run" })).await;
        assert_eq!(said["kind"], "done", "{said}");
        (client, world)
    }

    fn answer(question: usize, frames: &[&str]) -> Value {
        json!({ "question": question, "verdict": "yes", "frames": frames, "note": "the fake door opened" })
    }

    #[tokio::test]
    async fn an_answer_reads_the_goals_makes_its_frame_evidence_and_opens_the_next() {
        let (client, world) = playing().await;
        let frame = call(&client, "dismiss", json!({})).await["frame"].clone();
        let frame = frame.as_str().unwrap().to_owned();
        world.pass(QUICK.minute * 3);
        let said = call(&client, "answer", answer(1, &[&frame])).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("done"), &json!("answered")),
            "{said}"
        );
        assert_eq!(said["evidence"]["answered"]["minutes"], 3, "{said}");
        let goals = &said["evidence"]["answered"]["goals"];
        assert_eq!(goals[0]["name"], "FakeDoor_Open", "{said}");
        assert_eq!(goals[0]["met"], true, "{said}");
        assert_eq!(said["evidence"]["next"]["question"], 2, "{said}");
        let path = said["evidence"]["answered"]["frames"][0]["path"]
            .as_str()
            .unwrap();
        assert!(path.ends_with(&format!("{frame}.jpg")), "{said}");
        assert!(std::path::Path::new(path).is_file());
        let captions = std::fs::read_to_string(world.evidence().join("captions.tsv")).unwrap();
        assert!(
            captions.contains(&format!("\t{frame}.jpg\tquestion 1: yes\n")),
            "{captions}"
        );
        let again = call(&client, "answer", answer(1, &[&frame])).await;
        assert_eq!(again["outcome"], "not the open question", "{again}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn an_answer_with_no_frame_of_this_run_is_refused_and_nothing_is_answered() {
        let (client, _) = playing().await;
        let none = call(&client, "answer", answer(1, &[])).await;
        assert_eq!(
            (&none["kind"], &none["outcome"]),
            (&json!("refused"), &json!("no frame"))
        );
        let unknown = call(&client, "answer", answer(1, &["f099"])).await;
        assert_eq!(unknown["outcome"], "unknown frame", "{unknown}");
        assert!(
            unknown["why"].as_str().unwrap().contains("f099"),
            "{unknown}"
        );
        let wrong = call(&client, "answer", answer(2, &["f099"])).await;
        assert_eq!(wrong["outcome"], "not the open question", "{wrong}");
        client.cancel().await.unwrap();
    }

    fn untested(frame: &Value) -> Value {
        json!({ "question": 1, "verdict": "couldn't test", "frames": [frame], "note": "the fake game hung" })
    }

    #[tokio::test]
    async fn a_couldnt_test_is_recorded_when_the_game_cant_be_read() {
        let (client, world) = playing().await;
        let frame = call(&client, "dismiss", json!({})).await["frame"].clone();
        world.fakes.failing_goals();
        let said = call(&client, "answer", untested(&frame)).await;
        assert_eq!(said["kind"], "done", "{said}");
        assert_eq!(said["evidence"]["answered"]["goals"], json!([]), "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_couldnt_test_is_recorded_when_the_game_cant_be_reached() {
        let (client, world) = playing().await;
        let frame = call(&client, "dismiss", json!({})).await["frame"].clone();
        world.fakes.acting([Act::Panics]);
        call(&client, "state", json!({})).await;
        world.fakes.quitting(true);
        let said = call(&client, "answer", untested(&frame)).await;
        assert_eq!(said["kind"], "done", "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn an_answer_whose_goals_cant_be_read_gives_up_and_keeps_nothing() {
        let (client, world) = playing().await;
        let frame = call(&client, "dismiss", json!({})).await["frame"].clone();
        world.fakes.failing_goals();
        let said = call(&client, "answer", answer(1, &[frame.as_str().unwrap()])).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("failed"))
        );
        assert!(
            said["why"]
                .as_str()
                .unwrap()
                .contains("the fake goals can't be read"),
            "{said}"
        );
        assert!(
            !world.evidence().join("captions.tsv").exists(),
            "nothing kept"
        );
        let again = call(&client, "start", json!({ "name": "fake-run" })).await;
        assert_eq!(
            again["evidence"]["open"]["question"], 1,
            "still open: {again}"
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn an_answer_cites_a_frame_by_the_name_frame_gave_it() {
        let (client, world) = playing().await;
        let saved = call(
            &client,
            "frame",
            json!({ "name": "forest", "caption": "fake" }),
        )
        .await;
        let said = call(&client, "answer", answer(1, &["forest"])).await;
        assert_eq!(said["kind"], "done", "{said}");
        assert_eq!(
            said["evidence"]["answered"]["frames"],
            json!([saved["evidence"]])
        );
        let captions = std::fs::read_to_string(world.evidence().join("captions.tsv")).unwrap();
        assert_eq!(
            captions.lines().count(),
            1,
            "made evidence once: {captions}"
        );
        client.cancel().await.unwrap();
    }
}
