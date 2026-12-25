//! Where a seed is beaten: each exit into Ganondorf's stage with what it
//! needs, the win condition and the tower's keys included.

use anyhow::{Result, ensure};
use oot_api::Ability;

use super::{Scan, eras_of};
use crate::known::{MapName, map};
use crate::rules::{Book, Ctx, Need};
use crate::world::{Era, NO_START_POS};

/// Where the seed is beaten: Ganondorf's stage.
pub const GOAL: &MapName = map::GANONDORF_STAGE;

/// Where `ctx`'s seed is won: with Triforce Hunt, at `start`, once its
/// goal holds, wherever Link stands. Otherwise each exit into [`GOAL`]:
/// the room it leaves from, which `at` finds, and what it needs.
pub(super) fn exits(
    book: &Book,
    ctx: &Ctx,
    scan: &Scan,
    rooms: &super::rooms::RoomPlaces,
    at: &impl Fn(&str, Era) -> Result<usize>,
    start: usize,
) -> Result<Vec<(usize, Need)>> {
    if let Some(win) = &ctx.win {
        let need = crate::goals::Goal::parse(win)?.need(book, ctx)?;
        return Ok(vec![(start, need)]);
    }
    let mut goal = Vec::new();
    for rule in book.exits.iter().filter(|r| r.to == GOAL) {
        // He waits past it once his soul is found.
        let soul = book.resolve(Ability::SoulGanon, ctx)?;
        let need = Need::All(vec![book.need(&rule.expr, ctx)?, soul]);
        for era in eras_of(&scan.places, &rule.from) {
            // The tower's boss key door, as on the exit's own edge.
            let need = match super::worst::boss_door_need(book, rooms, &rule.to, era, ctx)? {
                Some(keys) => Need::All(vec![need.clone(), keys]),
                None => need.clone(),
            };
            for from in rooms.leave(&rule.from, &rule.to, NO_START_POS)? {
                goal.push((at(&from, era)?, need.clone()));
            }
        }
    }
    ensure!(!goal.is_empty(), "no exit into {GOAL}");
    Ok(goal)
}

#[cfg(test)]
mod tests {
    use super::super::rooms::RoomPlaces;
    use super::*;
    use crate::settings::{Hunt, NewGame};

    /// A hunt is won wherever Link stands, so its goal is asked at the
    /// start. Any other seed is won through an exit into Ganondorf's stage,
    /// and a world with none can't be.
    #[test]
    fn a_hunt_is_won_where_link_starts() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let goal = |hunt| {
            let new_game = NewGame {
                hunt,
                ..Default::default()
            };
            let (scan, rooms) = (Scan::default(), RoomPlaces::default());
            let ctx = Ctx::unrolled(&new_game);
            exits(book, &ctx, &scan, &rooms, &|_, _| Ok(0), 3)
        };
        let hunt = goal(Some(Hunt::new(30, 20).unwrap())).unwrap();
        assert!(
            matches!(&hunt[..], [(3, Need::Items { count: 20, .. })]),
            "{hunt:?}"
        );
        assert!(goal(None).is_err());
    }
}
