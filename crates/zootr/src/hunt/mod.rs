//! Triforce Hunt (`win-condition`, Triforce Hunt spec): Link wins by
//! holding enough Triforce pieces. The pieces are an own item in the pool
//! ([`piece`]), each one more on a count of its own, and the win is a goal
//! over that count, which logic, the hook and the tracker each read. Once
//! it holds, the hook plays Ganon's ending ([`ending`]).

use anyhow::Result;

use crate::gamedata::{GameData, Op};
use crate::goals::Goal;
use crate::settings::Hunt;

pub(crate) mod ending;
mod look;
mod model;
pub mod piece;

/// [`zootr_hook::hunt::GOAL`]: the hunt's goal while Ganon's quest isn't
/// complete, else false.
pub(crate) fn exp(gd: &GameData, hunt: Option<Hunt>) -> Result<(String, Vec<Op>)> {
    use zootr_hook::hunt::{GOAL, WON};
    let program = match hunt {
        Some(hunt) => {
            let mut program = Goal::parse(&hunt.text())?.program(gd)?;
            program.extend([Op::Exp(WON), Op::Not, Op::And]);
            program
        }
        None => crate::goals::never(gd)?,
    };
    Ok((GOAL.0.into(), program))
}

#[cfg(test)]
mod tests {
    use oot_api::DefeatGanon;
    use ounce_formats::murmur3;
    use zootr_hook::hunt::{GOAL, PIECES, WON};

    use super::*;
    use crate::settings::NewGame;
    use crate::world::Era;

    /// The game reads one term, the count above one fewer than needed, and
    /// logic counts pieces at either age.
    #[test]
    fn the_win_reads_the_count() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let goal = Goal::parse(&Hunt::new(30, 20).unwrap().text()).unwrap();
        let gd = GameData::load(&romfs).unwrap();
        assert_eq!(goal.program(&gd).unwrap(), [Op::IntAbove(PIECES.1, 19)]);
        let new_game = NewGame::from_settings(&Default::default(), &[]).unwrap();
        let book = crate::rules::Book::load().unwrap();
        let need = goal
            .need(&book, &crate::rules::Ctx::unrolled(&new_game))
            .unwrap();
        let holding = |n: usize| {
            let mut have = crate::rules::Have::default();
            (0..n).for_each(|_| have.add(piece::NAME));
            have
        };
        for era in [Era::Child, Era::Adult] {
            assert!(!need.met(&holding(19), era));
            assert!(need.met(&holding(20), era));
        }
    }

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
