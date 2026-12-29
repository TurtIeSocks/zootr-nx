//! The hunts (`win-condition`). Dog Hunt's win is every dog found, which its
//! counter ([`dog`]) shows. Triforce Hunt (its own spec): Link wins by
//! holding enough Triforce pieces. The pieces are an own item in the pool
//! ([`piece`]), each one more on a count of its own, and the win is a goal
//! over that count, which logic, the hook and the tracker each read. Once
//! it holds, the hook plays Ganon's ending ([`ending`]).

use crate::gamedata::Op;
use crate::saved::{GANON_BEATEN, TRIFORCE_DUE};

pub mod dog;
pub mod ending;
pub(crate) mod look;
pub(crate) mod model;
pub mod piece;

/// [`TRIFORCE_DUE`]: the hunt's `goal` while Ganon's quest isn't
/// complete. Without a hunt the goal never holds.
pub fn exp(mut goal: Vec<Op>, hunts: bool) -> (String, Vec<Op>) {
    if hunts {
        goal.extend([Op::Exp(GANON_BEATEN.id()), Op::Not, Op::And]);
    }
    (TRIFORCE_DUE.name().into(), goal)
}

#[cfg(test)]
mod tests {
    use oot_api::DefeatGanon;
    use ounce_formats::murmur3;

    use crate::gamedata::GameData;

    #[test]
    fn the_hook_reads_the_win_past_the_quests_last_step() {
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let won = gd.expr_of(crate::saved::GANON_BEATEN.id()).unwrap();
        let last = DefeatGanon::Step09;
        let saved = crate::steps::saved(crate::steps::quest(last));
        let quest = gd.name(murmur3(saved));
        let want = format!("{quest} > {}", last.name());
        assert_eq!(won, Some(want), "Ganon's quest's last step but complete");
    }
}
