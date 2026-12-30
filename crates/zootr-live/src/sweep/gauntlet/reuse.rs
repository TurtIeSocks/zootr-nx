//! A passing cell's holder used once more, its map loaded again: it should
//! give nothing.

use anyhow::Result;
use serde_json::json;

use super::report::{self, Outcome, row};
use super::{Cell, persist};
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::night::{Live, Night, Round};
use crate::sweep::plan::{Planned, Trigger};
use crate::sweep::rows::append;

impl<I: Input, J: Judge> Night<'_, I, J> {
    /// Use `p`, `c`'s holder, again on `live`'s game and record a second
    /// give. How the cell came out. An event played by itself gives
    /// whatever its holder's check says, so it isn't asked.
    pub(super) fn reused(
        &mut self,
        live: &mut Live,
        at: &Round,
        (c, name): (&Cell, &str),
        p: &Planned,
    ) -> Result<Outcome> {
        let flags = at.ticks.and_then(|t| t.flags(c.holder));
        let (Some(flags), false) = (flags, matches!(p.trigger, Trigger::Play { .. })) else {
            return Ok(Outcome::Pass);
        };
        self.spend(live, &flags)?;
        let at = Round { spent: true, ..*at };
        let tag = json!({"gauntlet": row::REUSE, "cell": c.name()});
        let verdict = self.spot(&live.dev, &at, p, &format!("{name} (use again)"), &tag)?;
        let outcome = match persist::gave(p, &verdict) {
            Some(false) => Outcome::Pass,
            Some(true) => Outcome::Fail(format!("gave again: {verdict}")),
            None => report::outcome(&verdict, false).during("the use again"),
        };
        if outcome != Outcome::Pass {
            let row = json!({"gauntlet": row::AGAIN, "name": c.name(), "outcome": outcome});
            append(at.rows, &row)?;
        }
        if live.after(&verdict) {
            *live = self.start()?;
        }
        Ok(outcome)
    }
}
