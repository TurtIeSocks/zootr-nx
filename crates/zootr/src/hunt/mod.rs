//! Triforce Hunt (`win-condition`, Triforce Hunt spec): Link wins by
//! holding enough Triforce pieces. The pieces are an own item in the pool
//! ([`piece`]), each one more on a count of its own, and the win is a goal
//! over that count, which logic, the hook and the tracker each read. Once
//! it holds, the hook plays Ganon's ending ([`ending`]).

use anyhow::{Result, ensure};

use crate::gamedata::{GameData, Op};
use crate::goals::Goal;

pub(crate) mod ending;
mod look;
mod model;
pub mod piece;
pub use look::FILES;

/// The most pieces a seed takes.
pub const MOST: i32 = 100;
/// The pieces a seed takes by default, and those Link needs.
pub const TOTAL: i32 = 30;
pub const NEEDED: i32 = 20;

/// A seed's hunt: its pieces in the pool, and those Link needs to win.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hunt {
    pub total: u32,
    pub needed: u32,
}

impl Hunt {
    /// The hunt the settings ask for, refused when it needs more pieces
    /// than the pool holds.
    pub fn new(total: i32, needed: i32) -> Result<Self> {
        ensure!(
            needed <= total,
            "Triforce Hunt needs {needed} pieces, but the pool holds only {total}"
        );
        Ok(Self {
            total: total as u32,
            needed: needed as u32,
        })
    }

    /// The win, as a goal.
    pub fn goal(self) -> Goal {
        Goal::parse(&self.text()).expect("a piece count parses")
    }

    /// The win in the goals' words.
    pub fn text(self) -> String {
        format!("{}*{}", piece::WORD, self.needed)
    }
}

/// [`zootr_hook::hunt::GOAL`]: the hunt's goal while Ganon's quest isn't
/// complete, else false.
pub(crate) fn exp(gd: &GameData, hunt: Option<Hunt>) -> Result<(String, Vec<Op>)> {
    use zootr_hook::hunt::{GOAL, WON};
    let program = match hunt {
        Some(hunt) => {
            let mut program = hunt.goal().program(gd)?;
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

    #[test]
    fn a_hunt_needing_more_than_the_pool_holds_is_refused() {
        let err = Hunt::new(10, 11).unwrap_err().to_string();
        assert!(err.contains("11") && err.contains("10"), "{err}");
        assert_eq!(Hunt::new(10, 10).unwrap().text(), "item:triforce-piece*10");
    }

    /// The game reads one term, the count above one fewer than needed, and
    /// logic counts pieces at either age.
    #[test]
    fn the_win_reads_the_count() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let goal = Hunt::new(30, 20).unwrap().goal();
        let gd = GameData::load(&romfs).unwrap();
        assert_eq!(goal.program(&gd).unwrap(), [Op::IntAbove(PIECES.1, 19)]);
        let new_game = NewGame::from_settings(&Default::default(), &[]).unwrap();
        let book = crate::rules::Book::load().unwrap();
        let need = goal
            .need(&book, &crate::rules::Ctx::new(&new_game))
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
        assert_eq!(murmur3(GOAL.0.as_bytes()), GOAL.1);
        assert_eq!(murmur3(PIECES.0.as_bytes()), PIECES.1);
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let won = gd.expr_of(WON).unwrap();
        let last = DefeatGanon::Step09;
        let saved = crate::steps::saved(crate::steps::quest(last));
        let quest = gd.name(murmur3(saved.as_bytes()));
        let want = format!("{quest} > {}", last.name());
        assert_eq!(won, Some(want), "Ganon's quest's last step but complete");
    }
}
