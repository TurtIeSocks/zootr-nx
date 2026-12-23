//! The run's clock and its boxes: the minutes of the run and of the open
//! question, from when Link is first in play, and the one gate every
//! call passes: what an act may not do once a box is over or the screen
//! is busy.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::json;

use crate::questions::Answered;
use crate::said::{Clock, Said};
use crate::start::Question;

/// What to call when a screen is busy, said wherever a busy screen stops
/// an act.
pub const BUSY_THEN: &str = "dismiss closes it, or state looks again";

/// What a tool is, for the gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Reads the game, or a frame of it: works past the boxes.
    Sense,
    /// Changes the game.
    Act,
    /// An act that closes what keeps the screen busy, so a busy screen
    /// doesn't refuse it.
    Clears,
    /// Neither: `answer`, which works past the boxes.
    Neither,
}

/// The run's minutes and its questions, once the clock runs.
struct Boxed {
    began: Instant,
    minutes: u32,
    questions: Vec<Question>,
    answers: Vec<Answered>,
    /// When the open question's minutes began: the answer before it.
    opened: Instant,
}

impl Boxed {
    /// The open question and its number from 1, while one is.
    fn open(&self) -> Option<(usize, &Question)> {
        let at = self.answers.len();
        self.questions.get(at).map(|q| (at + 1, q))
    }
}

/// The run's boxes, and whether the screen was busy after the last act.
pub(crate) struct Boxes {
    minute: Duration,
    boxed: Mutex<Option<Boxed>>,
    busy: Mutex<bool>,
}

impl Boxes {
    /// Boxes whose minute is `minute` long.
    pub fn new(minute: Duration) -> Self {
        Self {
            minute,
            boxed: Mutex::default(),
            busy: Mutex::default(),
        }
    }

    fn boxed(&self) -> MutexGuard<'_, Option<Boxed>> {
        self.boxed.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Start the clock at `now`, for a run of `minutes` asking
    /// `questions` in order. Once.
    pub fn begin(&self, now: Instant, minutes: u32, questions: &[Question]) {
        self.boxed().get_or_insert_with(|| Boxed {
            began: now,
            minutes,
            questions: questions.to_vec(),
            answers: Vec::new(),
            opened: now,
        });
    }

    /// Minutes used at `now`, once the clock runs.
    pub fn clock(&self, now: Instant) -> Option<Clock> {
        let boxed = self.boxed();
        let boxed = boxed.as_ref()?;
        Some(Clock {
            run: self.minutes(boxed.began, now),
            question: self.minutes(boxed.opened, now),
        })
    }

    /// Whole minutes from `since` to `now`.
    fn minutes(&self, since: Instant, now: Instant) -> u32 {
        let took = now.saturating_duration_since(since).as_secs_f64();
        (took / self.minute.as_secs_f64()) as u32
    }

    /// Whether `minutes` from `since` are over at `now`.
    fn over(&self, since: Instant, minutes: u32, now: Instant) -> bool {
        now.saturating_duration_since(since) >= self.minute * minutes
    }

    /// Why a call of `role` is refused at `now`, if it is: the one place
    /// every tool's call is checked.
    pub fn gate(&self, role: Role, now: Instant) -> Option<Said> {
        if matches!(role, Role::Sense | Role::Neither) {
            return None;
        }
        let boxed = self.boxed();
        let Some(boxed) = boxed.as_ref() else {
            let why = "Link isn't in play yet: start puts him there and starts the clock";
            return Some(Said::refused("not in play", why));
        };
        if self.over(boxed.began, boxed.minutes, now) {
            let why = format!(
                "the run's {} minutes are over: the senses, answer and finish still work",
                boxed.minutes
            );
            return Some(Said::refused("box over", why));
        }
        if let Some((n, question)) = boxed.open()
            && self.over(boxed.opened, question.minutes, now)
        {
            let why = format!(
                "question {n}'s {} minutes are over: answer it, and acts work again",
                question.minutes
            );
            return Some(Said::refused("question over", why));
        }
        if role == Role::Act && *self.busy() {
            let why = format!("the screen was still busy after the last act: {BUSY_THEN}");
            return Some(Said::refused("screen busy", why));
        }
        None
    }

    fn busy(&self) -> MutexGuard<'_, bool> {
        self.busy.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A call of `role` begins: an act counts the screen busy until it
    /// reads it quiet, so one cancelled or crashed leaves it busy. What
    /// the latch was before.
    pub fn acting(&self, role: Role) -> bool {
        let mut busy = self.busy();
        let was = *busy;
        *busy |= matches!(role, Role::Act | Role::Clears);
        was
    }

    /// The call refused: it did nothing, so the latch is as it `was`.
    pub fn refused(&self, was: bool) {
        *self.busy() = was;
    }

    /// A call of `role` read the screen as `open`: after an act it is
    /// clear only when read quiet, and quiet after any call lets it go.
    pub fn saw(&self, role: Role, open: Option<bool>) {
        let mut busy = self.busy();
        match role {
            Role::Act | Role::Clears => *busy = open != Some(false),
            Role::Sense | Role::Neither => *busy &= open != Some(false),
        }
    }

    /// The open question and its number from 1, while one is.
    pub fn open(&self) -> Option<(usize, Question)> {
        let boxed = self.boxed();
        let (n, question) = boxed.as_ref()?.open()?;
        Some((n, question.clone()))
    }

    /// `said` with the open question in its evidence, for `start`.
    pub fn opened(&self, said: Said) -> Said {
        let mut evidence = said.evidence.unwrap_or_else(|| json!({}));
        evidence["open"] = json!(self.open().map(|(n, q)| asked(n, &q)));
        Said {
            evidence: Some(evidence),
            ..said
        }
    }

    /// Question `n`, if it is the open one; else why an answer to it is
    /// refused.
    pub fn answering(&self, n: usize) -> Result<Question, Box<Said>> {
        let boxed = self.boxed();
        let Some(boxed) = boxed.as_ref() else {
            let why = "Link isn't in play yet, so no question is open: call start";
            return Err(Said::refused("not in play", why).into());
        };
        match boxed.open() {
            Some((open, question)) if open == n => Ok(question.clone()),
            Some((open, _)) => {
                let why = format!("question {open} is the open one: answer them in order");
                Err(Said::refused("not the open question", why).into())
            }
            None => {
                let why = "every question is answered: call finish";
                Err(Said::refused("no question open", why).into())
            }
        }
    }

    /// Keep `answer` to the open question at `now`, its minutes filled in,
    /// and open the next. The next, if any.
    pub fn answer(&self, now: Instant, answer: &mut Answered) -> Option<(usize, Question)> {
        let mut boxed = self.boxed();
        let boxed = boxed.as_mut()?;
        answer.minutes = self.minutes(boxed.opened, now);
        boxed.answers.push(answer.clone());
        boxed.opened = now;
        let (n, question) = boxed.open()?;
        Some((n, question.clone()))
    }

    /// The answers so far, in order, and the run's minutes used at `now`,
    /// once the clock runs.
    pub fn answers(&self, now: Instant) -> Option<(Vec<Answered>, u32)> {
        let boxed = self.boxed();
        let boxed = boxed.as_ref()?;
        Some((boxed.answers.clone(), self.minutes(boxed.began, now)))
    }
}

/// Question `n` as a player reads it.
pub(crate) fn asked(n: usize, question: &Question) -> serde_json::Value {
    json!({
        "question": n,
        "ask": question.ask,
        "minutes": question.minutes,
        "guide": question.guide,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::questions::Verdict;

    const MINUTE: Duration = Duration::from_secs(60);

    fn question(minutes: u32) -> Question {
        Question {
            ask: "Does the fake door open?".into(),
            minutes,
            yes: vec![],
            guide: String::new(),
        }
    }

    fn outcome(said: Option<Said>) -> Option<String> {
        said.map(|said| said.outcome)
    }

    #[test]
    fn acts_are_refused_past_the_questions_minutes_until_it_is_answered() {
        let boxes = Boxes::new(MINUTE);
        let now = Instant::now();
        boxes.begin(now, 60, &[question(5), question(10)]);
        assert_eq!(outcome(boxes.gate(Role::Act, now + MINUTE * 4)), None);
        let late = now + MINUTE * 5;
        assert_eq!(
            outcome(boxes.gate(Role::Act, late)).as_deref(),
            Some("question over")
        );
        assert_eq!(outcome(boxes.gate(Role::Sense, late)), None);
        let mut answer = Answered::new(1, &question(5), Verdict::No);
        let next = boxes.answer(late, &mut answer).unwrap();
        assert_eq!(next.0, 2);
        assert_eq!(outcome(boxes.gate(Role::Act, late)), None);
        assert_eq!(
            boxes.clock(late + MINUTE),
            Some(Clock {
                run: 6,
                question: 1
            })
        );
        assert_eq!(boxes.answers(late).unwrap().0[0].minutes, 5);
    }

    #[test]
    fn past_the_runs_box_only_the_senses_and_answer_pass() {
        let boxes = Boxes::new(MINUTE);
        let now = Instant::now();
        boxes.begin(now, 30, &[question(60)]);
        let late = now + MINUTE * 30;
        for (role, refused) in [
            (Role::Act, Some("box over")),
            (Role::Clears, Some("box over")),
            (Role::Sense, None),
            (Role::Neither, None),
        ] {
            assert_eq!(
                outcome(boxes.gate(role, late)).as_deref(),
                refused,
                "{role:?}"
            );
        }
    }

    #[test]
    fn before_play_acts_are_refused_and_senses_pass() {
        let boxes = Boxes::new(MINUTE);
        let now = Instant::now();
        let said = boxes.gate(Role::Act, now).unwrap();
        assert_eq!(said.outcome, "not in play");
        assert_eq!(outcome(boxes.gate(Role::Sense, now)), None);
        assert_eq!(boxes.answering(1).unwrap_err().outcome, "not in play");
    }

    #[test]
    fn a_busy_screen_after_an_act_refuses_acts_but_the_clearing_one_until_quiet() {
        let boxes = Boxes::new(MINUTE);
        let now = Instant::now();
        boxes.begin(now, 60, &[question(60)]);
        boxes.saw(Role::Act, Some(true));
        let said = boxes.gate(Role::Act, now).unwrap();
        assert_eq!(said.outcome, "screen busy");
        assert!(said.why.contains("dismiss"), "{said}");
        assert_eq!(outcome(boxes.gate(Role::Clears, now)), None);
        boxes.saw(Role::Sense, Some(true));
        assert!(
            boxes.gate(Role::Act, now).is_some(),
            "a sense never sets it"
        );
        boxes.saw(Role::Sense, Some(false));
        assert_eq!(outcome(boxes.gate(Role::Act, now)), None);
        boxes.saw(Role::Clears, Some(true));
        assert!(boxes.gate(Role::Act, now).is_some());
        boxes.saw(Role::Clears, Some(false));
        assert_eq!(outcome(boxes.gate(Role::Act, now)), None);
    }

    #[test]
    fn an_act_that_never_read_the_screen_quiet_leaves_it_busy() {
        let boxes = Boxes::new(MINUTE);
        let now = Instant::now();
        boxes.begin(now, 60, &[question(60)]);
        boxes.saw(Role::Act, None);
        assert_eq!(
            outcome(boxes.gate(Role::Act, now)).as_deref(),
            Some("screen busy")
        );
        boxes.saw(Role::Sense, Some(false));
        // Cancelled mid-verb: begun, never seen.
        assert!(!boxes.acting(Role::Act));
        assert_eq!(
            outcome(boxes.gate(Role::Act, now)).as_deref(),
            Some("screen busy")
        );
        boxes.saw(Role::Sense, Some(false));
        // Refused: as it was.
        let was = boxes.acting(Role::Act);
        boxes.refused(was);
        assert_eq!(outcome(boxes.gate(Role::Act, now)), None);
        assert!(!boxes.acting(Role::Sense));
        assert_eq!(outcome(boxes.gate(Role::Act, now)), None);
    }

    #[test]
    fn only_the_open_question_is_answered() {
        let boxes = Boxes::new(MINUTE);
        let now = Instant::now();
        boxes.begin(now, 60, &[question(5)]);
        assert_eq!(
            boxes.answering(2).unwrap_err().outcome,
            "not the open question"
        );
        assert!(boxes.answering(1).is_ok());
        let next = boxes.answer(now, &mut Answered::new(1, &question(5), Verdict::Yes));
        assert!(next.is_none());
        assert_eq!(boxes.answering(1).unwrap_err().outcome, "no question open");
    }
}
