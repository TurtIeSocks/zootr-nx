//! Triforce Hunt (`win-condition`, Triforce Hunt spec): Link wins by
//! holding enough Triforce pieces. The pieces are an own item in the pool
//! ([`piece`]), each one more on a count of its own, and the win is a goal
//! over that count, which logic, the hook and the tracker each read. Once
//! it holds, the hook plays Ganon's ending ([`ending`]).

use crate::gamedata::Op;

pub(crate) mod ending;
mod look;
mod model;
pub mod piece;

/// [`zootr_hook::hunt::GOAL`]: the hunt's `goal` while Ganon's quest isn't
/// complete. Without a hunt the goal never holds.
pub(crate) fn exp(mut goal: Vec<Op>, hunts: bool) -> (String, Vec<Op>) {
    use zootr_hook::hunt::{GOAL, WON};
    if hunts {
        goal.extend([Op::Exp(WON), Op::Not, Op::And]);
    }
    (GOAL.0.into(), goal)
}

#[cfg(test)]
mod tests {
    use oot_api::DefeatGanon;
    use ounce_formats::murmur3;
    use zootr_hook::hunt::{GOAL, PIECES, WON};

    use crate::gamedata::GameData;

    #[test]
    fn the_hook_reads_the_goal_the_count_and_the_win_by_their_hashes() {
        assert_eq!(murmur3(GOAL.0), GOAL.1);
        assert_eq!(murmur3(PIECES.0), PIECES.1);
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let won = gd.expr_of(WON).unwrap();
        let last = DefeatGanon::Step09;
        let saved = crate::steps::saved(crate::steps::quest(last));
        let quest = gd.name(murmur3(saved));
        let want = format!("{quest} > {}", last.name());
        assert_eq!(won, Some(want), "Ganon's quest's last step but complete");
    }
}
