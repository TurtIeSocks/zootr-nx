//! `zootr dev step`: move a quest to one of its steps.

use std::fmt;

use anyhow::Result;
use serde::Serialize;

use super::Dev;
use crate::live::Memory;
use zootr_game::gamedata::GameData;
use zootr_ids::steps;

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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::tests::hooked;
    use oot_api::GotoHyruleCastle;
    use zootr_game::known::flow;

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

    /// The fake game answers the request but has no event manager to wait
    /// on, so only `Dev::step` fails, on its wait for the event.
    #[test]
    fn a_step_waits_for_its_event_through_dev_step() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let dev = hooked();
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
