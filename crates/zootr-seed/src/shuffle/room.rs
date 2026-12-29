//! Room in the pool for the souls settings add: with too few rupees to
//! trade, Link starts with the souls nothing in his seed waits on, the
//! enemies' before the people's.

use std::collections::HashSet;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::{Fixed, deal, deal_keeping};
use crate::checks::ItemCheck;
use crate::logic::World;
use crate::rules::{Book, Ctx};
use crate::settings::NewGame;
use zootr_ids::living::{self, Soul};

/// Starts Link with as few idle souls as let `new_game` deal `checks`
/// around `fixed`, and returns them. None when it deals as it is, or when
/// every idle one still leaves it short: the deal then refuses it for all
/// it lacks.
pub fn make_room(
    romfs: &Romfs,
    book: &Book,
    checks: &[ItemCheck],
    fixed: &Fixed,
    new_game: &mut NewGame,
) -> Result<Vec<&'static Soul>> {
    // An impossible check takes its own item out of the pool, which can be a
    // rupee. Which are on this seed waits on its doors, so all count.
    let listed: HashSet<u64> = (checks.iter().map(|c| c.hash))
        .filter(|h| crate::impossible::listed(*h))
        .collect();
    let fits = |g: &NewGame| deal_keeping(checks, fixed, g, &listed).is_ok();
    if fits(new_game) || living::waiting(new_game).next().is_none() {
        return Ok(Vec::new());
    }
    let world = World::build(romfs, book, &Ctx::unrolled(new_game), checks)?;
    let asked = world.items();
    let started = first_idle(new_game, |s| !asked.contains(s.actor.get()), fixed, fits)?;
    if !started.is_empty() {
        let names: Vec<&str> = started.iter().map(|s| s.english).collect();
        log::info!(
            "The pool is short, so Link starts with {}",
            names.join(", ")
        );
    }
    Ok(started)
}

/// [`make_room`] for an Archipelago slot, whose world picks from the souls
/// its options' rules don't ask for ([`Soul::idle`]) and so do we:
/// `pool.roomy`.
pub fn make_ap_room(checks: &[ItemCheck], new_game: &mut NewGame) -> Result<()> {
    let fixed = Fixed::new();
    let fits = |g: &NewGame| deal(checks, &fixed, g).is_ok();
    if !fits(new_game) {
        let game = new_game.clone();
        first_idle(new_game, |s| s.idle(&game), &fixed, fits)?;
    }
    Ok(())
}

/// [`make_room`], with whether a soul is `idle` and whether a game `fits`.
fn first_idle(
    new_game: &mut NewGame,
    idle: impl Fn(&Soul) -> bool,
    fixed: &Fixed,
    fits: impl Fn(&NewGame) -> bool,
) -> Result<Vec<&'static Soul>> {
    let before = new_game.start.clone();
    let mut started = Vec::new();
    for soul in living::by_turn() {
        let placed = fixed.values().any(|i| soul.actor == i.as_str());
        let idle = soul.shuffled(new_game) && idle(soul);
        if !idle || placed || new_game.start.holds(soul.item) {
            continue;
        }
        new_game.start.add(soul.item, 1)?;
        started.push(soul);
        if fits(new_game) {
            return Ok(started);
        }
    }
    new_game.start = before;
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Setting, Words};
    use crate::vocab::Item;

    fn small() -> NewGame {
        NewGame {
            on: Words::of([Setting::EnemySoulsSmall]),
            ..NewGame::default()
        }
    }

    /// The souls Link starts with when nothing waits on those of `idle` and
    /// the pool is `short` of that many places.
    fn started(game: &mut NewGame, idle: &[Item], fixed: &Fixed, short: usize) -> Vec<Item> {
        let held = |g: &NewGame| idle.iter().filter(|&&i| g.start.holds(i)).count();
        let souls = first_idle(
            game,
            |s| idle.contains(&s.item),
            fixed,
            |g| held(g) >= short,
        )
        .unwrap();
        souls.iter().map(|s| s.item).collect()
    }

    #[test]
    fn link_starts_with_as_few_idle_souls_as_make_room() {
        needs_names!();
        let idle = [Item::GuaySoul, Item::TektiteSoul, Item::LeeverSoul];
        let mut game = small();
        let two = started(&mut game, &idle, &Fixed::new(), 2);
        assert_eq!(two.len(), 2);
        assert!(
            two.iter()
                .all(|&i| idle.contains(&i) && game.start.holds(i))
        );
    }

    #[test]
    fn the_enemies_make_room_before_the_people() {
        needs_names!();
        let idle = [Item::KnowItAllBrothersSoul, Item::ZorasSoul, Item::GuaySoul];
        let mut game = small();
        game.on.insert(Setting::NpcSoulsOthers);
        let started = started(&mut game, &idle, &Fixed::new(), 2);
        assert_eq!(started, [Item::GuaySoul, Item::ZorasSoul]);
    }

    #[test]
    fn a_pool_the_idle_souls_cant_fit_is_left_as_it_was() {
        needs_names!();
        let mut game = small();
        assert!(started(&mut game, &[Item::GuaySoul], &Fixed::new(), 2).is_empty());
        assert_eq!(game, small());
    }

    #[test]
    fn a_soul_a_check_holds_or_no_setting_shuffles_stays_put() {
        needs_names!();
        let guay = Item::GuaySoul.held().unwrap().to_string();
        let fixed = Fixed::from([(1, guay)]);
        // Small doesn't shuffle the Moblin's, a Tough one.
        let idle = [Item::GuaySoul, Item::MoblinSoul];
        assert!(started(&mut small(), &idle, &fixed, 1).is_empty());
    }
}
