//! Ganon's Boss Key from a goal (`ganons-boss-key`): the seed's half of
//! [`zootr_hook::goal_key`]. Every seed adds [`GOAL`], the goal's program
//! or false. With a goal, the map change flow gains [`EVENT`]: the grant of
//! Ganon's Castle's boss key copy, which the hook credits to the castle
//! wherever Link stands, then the get window.

use anyhow::Result;
use ounce_formats::{EntryPoint, Romfs, Value};
use zootr_hook::goal_key::{EVENT, GOAL};

use crate::flows::{self, Rewrites};
use crate::gamedata::{GameData, Op};
use crate::grant::Models;
use crate::rsdb;
use crate::settings::NewGame;
use crate::steps::{BANC, arg};

/// [`GOAL`]: `new_game`'s key goal, else false.
pub(crate) fn exp(gd: &GameData, new_game: &NewGame) -> Result<(String, Vec<Op>)> {
    let program = match new_game.key_goal() {
        Some(goal) => goal.program(gd)?,
        None => {
            // `x and not x`, of a Bool every save has.
            let x = Op::read(gd, crate::known::flag::SEQUENCE_IS_CHILDHOOD)?;
            vec![x, x, Op::Not, Op::And]
        }
    };
    Ok((GOAL.0.into(), program))
}

/// Add [`EVENT`] to the map change flow: grant the castle's boss key copy,
/// show the get window, end.
pub(crate) fn entry(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let models = Models::load(romfs)?;
    let key = crate::key_tints::boss(crate::keys::castle());
    flows::edit(romfs, rewrites, BANC, |flow| {
        let main = Models::of(&models.0, &models.1).push(flow, Value::String(vec![key]), None)?;
        flow.entry_points.push(EntryPoint {
            name: arg(EVENT),
            main: Some(main),
            vars: vec![],
        });
        Ok(())
    })
}

/// [`EVENT`]'s event row: the map change's own.
pub(crate) fn event(events: &mut rsdb::Events) -> Result<()> {
    events.copy(&arg(EVENT), BANC)
}

#[cfg(test)]
mod tests {
    use ounce_formats::murmur3;
    use zootr_hook::goal_key::HELD;

    use super::*;
    use crate::known::flag;

    #[test]
    fn the_hook_reads_the_goal_and_the_castle_key_by_their_hashes() {
        needs_names!();
        assert_eq!(murmur3(GOAL.0.as_bytes()), GOAL.1);
        let held = crate::keys::boss_flag(flag::INSIDE_GANON_CASTLE);
        assert_eq!(murmur3(held.as_bytes()), HELD, "{held}");
    }
}
