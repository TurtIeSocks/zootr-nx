//! A passing bug rock used once more, its map loaded again: it should give
//! nothing. The other kinds get one use, or a full pass takes four nights
//! (the maintainer's call).

use anyhow::Result;
use serde_json::json;

use super::report::{self, Outcome, row};
use super::{Cell, HOLDERS, cast, persist};
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::night::{Live, Night, Round};
use crate::sweep::plan::{Planned, Trigger};
use crate::sweep::rows::append;

/// Whether `c`'s holder is used a second time once it passes.
pub(super) fn twice(c: &Cell) -> bool {
    HOLDERS[c.holder_kind].name == cast::BUG_ROCK
}

impl<I: Input, J: Judge> Night<'_, I, J> {
    /// Use `p`, `c`'s holder, again on `live`'s game when it's a bug rock,
    /// and record a second give. How the cell came out. An event played by
    /// itself gives whatever its holder's check says, so it isn't asked.
    pub(super) fn reused(
        &mut self,
        live: &mut Live,
        at: &Round,
        (c, name): (&Cell, &str),
        p: &Planned,
    ) -> Result<Outcome> {
        if !twice(c) {
            return Ok(Outcome::Pass);
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sweep::gauntlet::grid::Run;

    #[test]
    fn only_a_bug_rock_is_used_twice() {
        let mut kinds: Vec<_> = (Run::Night.cells().iter())
            .filter(|c| twice(c))
            .map(|c| HOLDERS[c.holder_kind].name)
            .collect();
        kinds.dedup();
        assert_eq!(kinds, [cast::BUG_ROCK]);
    }
}
