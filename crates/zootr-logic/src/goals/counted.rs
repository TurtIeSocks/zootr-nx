//! Goal words the game keeps no count for: a bottle slot (`item:bottle-3`
//! holds once Link has three bottles, of any kind), hearts
//! (`item:hearts*10`, heart pieces included) and Triforce pieces
//! (`item:triforce-piece*20`), which the seed counts itself.

use anyhow::Result;

use super::Term;
use crate::bottles;
use crate::gamedata::GameData;
use crate::known::item;
use crate::rules::Need;
use crate::starting::{BASE_HEARTS, CONTAINERS, LIFE_PER_HEART, MAX_PIECES, PER_HEART};

/// The hearts word, counted as `item:hearts*N`.
pub const HEARTS: &str = "item:hearts";

/// A word the game keeps no count for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Counted {
    /// Bottle slot `0` to `4` filled: at least that many bottles, plus one.
    Slot(usize),
    /// At least this many hearts.
    Hearts(i32),
    /// At least this many Triforce pieces.
    Pieces(i32),
}

/// What `word` counts, if the game keeps no count for it.
pub(super) fn counted(word: &str) -> Option<Counted> {
    if let Some(n) = word.strip_prefix("item:bottle-") {
        let n: usize = n.parse().ok()?;
        return (1..=bottles::FIELDS.len())
            .contains(&n)
            .then(|| Counted::Slot(n - 1));
    }
    let count = |rest: &str| match rest {
        "" => Some(1),
        n => n.strip_prefix('*')?.parse().ok(),
    };
    if let Some(rest) = word.strip_prefix(crate::settings::PIECE_WORD) {
        return count(rest).map(Counted::Pieces);
    }
    count(word.strip_prefix(HEARTS)?).map(Counted::Hearts)
}

impl Counted {
    /// What it reads in the game: the slot's stock, or the hearts in
    /// quarters.
    pub(super) fn term(self, gd: &GameData, word: &str) -> Result<Term> {
        match self {
            Self::Slot(i) => super::held_term(gd, word, bottles::FIELDS[i].get(), 1),
            Self::Hearts(n) => Ok(Term {
                hash: crate::saved::MAX_HEARTS.id(),
                above: Some(i64::from(n * LIFE_PER_HEART - 1)),
            }),
            Self::Pieces(n) => Ok(Term {
                hash: crate::saved::TRIFORCE_PIECES.id(),
                above: Some(i64::from(n - 1)),
            }),
        }
    }

    /// What logic asks of Link for it.
    pub(super) fn need(self) -> Need {
        let items = |actors: &[&str], count: i32| Need::Items {
            actors: actors.iter().map(|a| a.to_string()).collect(),
            count: count.max(0) as u32,
        };
        match self {
            Self::Slot(i) => {
                let kinds = bottles::CONTENTS.iter().chain([&item::BOTTLE_LETTER]);
                let kinds: Vec<&str> = kinds.map(|k| k.get()).collect();
                items(&kinds, i as i32 + 1)
            }
            // Each split of the hearts past a new game's between containers
            // and pieces' hearts.
            Self::Hearts(n) => {
                let past = n - BASE_HEARTS;
                if past <= 0 {
                    return Need::Always;
                }
                let each = (0..=past.min(CONTAINERS))
                    .filter(|c| (past - c) * PER_HEART <= MAX_PIECES)
                    .map(|c| {
                        Need::All(vec![
                            items(&[item::OBJ_HEART_CONTAINER.get()], c),
                            items(&[item::OBJ_HEART_PIECE.get()], (past - c) * PER_HEART),
                        ])
                    });
                Need::Any(each.collect())
            }
            Self::Pieces(n) => items(&[crate::known::ours::TRIFORCE_PIECE], n),
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::gamedata::Op;
    use crate::goals::Goal;
    use crate::known::ours::TRIFORCE_PIECE;
    use crate::settings::{Hunt, NewGame};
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
        assert_eq!(
            goal.program(&gd).unwrap(),
            [Op::IntAbove(crate::saved::TRIFORCE_PIECES.id(), 19)]
        );
        let new_game = NewGame::from_settings(&Default::default()).unwrap();
        let book = crate::rules::Book::load().unwrap();
        let need = goal
            .need(&book, &crate::rules::Ctx::unrolled(&new_game))
            .unwrap();
        let holding = |n: usize| {
            let mut have = crate::rules::Have::default();
            (0..n).for_each(|_| have.add(TRIFORCE_PIECE));
            have
        };
        for era in [Era::Child, Era::Adult] {
            assert!(!need.met(&holding(19), era));
            assert!(need.met(&holding(20), era));
        }
    }
}
