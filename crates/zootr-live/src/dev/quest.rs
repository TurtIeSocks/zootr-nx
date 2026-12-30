//! `zootr dev step`: move a quest to one of its steps.

use std::fmt;
use std::time::Duration;

use anyhow::{Result, ensure};
use serde::Serialize;

use super::{Dev, Request, TICK, poll};
use crate::live::{self, Memory};
use zootr_game::gamedata::GameData;
use zootr_ids::steps;

/// How long after its event a quest gets to show the step it moved to.
const MOVES: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 2_000 });

/// A quest moved to a step, with the hook's word for it.
#[derive(Debug, Serialize)]
pub struct QuestStepped {
    pub done: &'static str,
    pub challenge: String,
    pub step: String,
}

impl fmt::Display for QuestStepped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {}={}", self.done, self.challenge, self.step)
    }
}

impl<M: Memory> Dev<M> {
    /// Move quest `challenge` to `step`, once GameData says it is one of
    /// its steps, and wait for the step's event to end.
    pub fn stepped(&self, gd: &GameData, challenge: &str, step: &str) -> Result<QuestStepped> {
        steps::check(gd, challenge, step)?;
        let done = self.step(challenge, step)?;
        Ok(QuestStepped {
            done,
            challenge: challenge.into(),
            step: step.into(),
        })
    }

    /// Run quest `challenge`'s `step` through the quest system, and wait
    /// for its event to end and the quest to move: on past `step` counts,
    /// as one whose own wait is over already goes on by itself. The hook's
    /// word for it.
    pub fn step(&self, challenge: &str, step: &str) -> Result<&'static str> {
        let saved = live::hash(&steps::saved(challenge))?;
        let before = self.word(saved)?;
        let done = self.ask_run(&Request::Step(challenge.into(), step.into()))?;
        self.settle()?;
        let to = live::hash(step)?.to_le_bytes();
        let moved = poll(MOVES, TICK, || {
            let now = self.word(saved)?;
            Ok(now == to || now != before)
        })?;
        ensure!(
            moved,
            "the game left {challenge} where it was, not at {step}"
        );
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::Declined;
    use crate::dev::tests::{Hook, hooked_game, hooked_with, no_event};
    use crate::live::tests::holding;
    use oot_api::GotoHyruleCastle;
    use ounce_formats::murmur3;
    use zootr_game::known::flow;
    use zootr_hook::Outcome;

    #[test]
    fn a_step_says_what_the_hook_did() {
        let step = GotoHyruleCastle::Step01;
        let (challenge, name) = steps::named(step);
        let stepped = QuestStepped {
            done: "ran",
            challenge,
            step: name,
        };
        assert_eq!(stepped.to_string(), format!("ran {}", steps::line(step)));
    }

    /// A game with no event playing and FakeQuest at `step`.
    fn quest_at(step: &str) -> Dev<Hook> {
        let quest = murmur3(steps::saved("FakeQuest"));
        let held = murmur3(step).to_le_bytes();
        let game = holding(&[("Enum", quest, &held)]).blocks();
        Dev {
            global: 0x1000,
            ..hooked_with(|main| [no_event(main), game].concat())
        }
    }

    #[test]
    fn a_step_the_game_ignores_fails() {
        let err = quest_at("FakeWas").step("FakeQuest", "FakeStep");
        let err = err.unwrap_err().to_string();
        assert!(err.contains("left FakeQuest where it was"), "{err}");
        quest_at("FakeStep").step("FakeQuest", "FakeStep").unwrap();
        let mut dev = quest_at("FakeWas");
        dev.game.3 = vec![Outcome::Unanswered];
        let err = dev.step("FakeQuest", "FakeStep").unwrap_err();
        assert!(err.is::<Declined>(), "{err:#}");
    }

    /// The fake game answers the request but has no event manager to wait
    /// on, so only `Dev::step` fails, on its wait for the event.
    #[test]
    fn a_step_waits_for_its_event_through_dev_step() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let saved = murmur3(steps::saved(flow::GOTO_HYRULE_CASTLE));
        let dev = hooked_game(holding(&[("Enum", saved, &[0; 4])]), 0x1000);
        let err = dev
            .stepped(
                &gd,
                flow::GOTO_HYRULE_CASTLE.get(),
                GotoHyruleCastle::Step01.name(),
            )
            .unwrap_err();
        assert!(
            format!("{err:#}").contains("the request's event never ended"),
            "{err:#}"
        );
        let err = dev
            .stepped(&gd, flow::GOTO_HYRULE_CASTLE.get(), "FakeStep")
            .unwrap_err();
        assert!(err.to_string().contains("isn't a step"), "{err:#}");
    }
}
