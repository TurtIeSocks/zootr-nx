//! Ganon's Boss Key from a goal (`ganons-boss-key`): the seed's half of
//! [`zootr_hook::goal_key`]. Every seed adds [`GOAL`], the goal's program
//! or false. With a goal, the map change flow gains [`EVENT`]: Link holds
//! up Ganon's Castle's boss key copy, which the hook credits to the castle
//! wherever Link stands, as a gift with no giver does (Skull Kid's heart
//! piece). Its event row binds the getting flows, which the map change's
//! own never does: an inline grant there shows the get text alone.

use anyhow::Result;
use ounce_formats::{EntryPoint, Romfs};
use zootr_hook::goal_key::{EVENT, GOAL};

use crate::flows::{self, Rewrites};
use crate::gamedata::{GameData, Op};
use crate::grant;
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

/// Add [`EVENT`] to the map change flow: Link holds up the castle's boss
/// key copy, as a gift with no giver does ([`grant::held`]).
pub(crate) fn entry(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let key = crate::key_tints::boss(crate::keys::castle());
    let call = grant::holding(&grant::held(romfs)?, &key, None)?;
    flows::edit(romfs, rewrites, BANC, |flow| {
        let main = flow.push(call);
        flow.entry_points.push(EntryPoint {
            name: arg(EVENT),
            main: Some(main),
            vars: vec![],
        });
        Ok(())
    })
}

/// [`EVENT`]'s event row: the map change's own, binding the getting flows.
pub(crate) fn event(romfs: &Romfs, events: &mut rsdb::Events) -> Result<()> {
    events.copy_binding(&arg(EVENT), BANC, &grant::held_binds(romfs)?, &[])
}

#[cfg(test)]
mod tests {
    use ounce_formats::murmur3;
    use zootr_hook::goal_key::HELD;

    use super::*;
    use crate::known::flag;

    #[test]
    fn the_key_s_event_binds_the_getting_flows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut events = rsdb::Events::load(&romfs).unwrap();
        event(&romfs, &mut events).unwrap();
        let bound = events.sub_flows(&arg(EVENT)).unwrap();
        let want = [
            crate::known::scene::SY_GET_IN_EVENT,
            crate::known::flow::GET_POUCH_CONTENT,
            crate::known::flow::ACTION_GUIDE,
        ];
        assert!(
            want.iter().all(|b| bound.contains(&b.to_string())),
            "{bound:?}"
        );
    }

    #[test]
    fn the_hook_reads_the_goal_and_the_castle_key_by_their_hashes() {
        needs_names!();
        assert_eq!(murmur3(GOAL.0.as_bytes()), GOAL.1);
        let held = crate::keys::boss_flag(flag::INSIDE_GANON_CASTLE);
        assert_eq!(murmur3(held.as_bytes()), HELD, "{held}");
    }
}
