//! The random half of the shuffle: a deal's items to its free checks at
//! random, then trades for any a check can't hold.

use anyhow::{Context, Result};

use super::{Deal, Placement};
use crate::boss_rewards;
use crate::checks::ItemCheck;
use crate::narrowing::{Let, holds};
use crate::rng::Rng;
use crate::settings::{NewGame, Setting};

/// `deal`'s placements, then its items at random, or left where they are
/// in vanilla mode.
pub fn scatter<'a>(deal: Deal<'a>, seed: u64, new_game: &NewGame) -> Result<Vec<Placement<'a>>> {
    let Deal {
        mut placed,
        mut free,
        mut items,
        ..
    } = deal;
    if !new_game.vanilla {
        let mut rng = Rng::new(seed);
        rng.shuffle(&mut items);
        let pocket = boss_rewards::pocket(&mut free, &mut items, new_game, &mut rng);
        let seats = |c: &ItemCheck| boss_rewards::seats(c, new_game, pocket.is_some());
        let seated = seat(&mut free, &mut items, seats);
        placed.extend(pocket.into_iter().chain(seated));
    }
    let mut dealt: Vec<_> = free
        .into_iter()
        .zip(items)
        .map(|(check, item)| Placement { check, item })
        .collect();
    if !new_game.vanilla {
        trade(
            &mut dealt,
            Let::of(new_game),
            new_game.on.has(Setting::ProgressiveItems),
        )?;
    }
    placed.extend(dealt);
    Ok(placed)
}

/// Take each check that `seats` a reward out of `free` and a stone or
/// medallion out of the shuffled `items` for it, while both last.
fn seat<'a>(
    free: &mut Vec<&'a ItemCheck>,
    items: &mut Vec<&'a str>,
    seats: impl Fn(&ItemCheck) -> bool,
) -> Vec<Placement<'a>> {
    let mut seated = Vec::new();
    while let Some(at) = free.iter().position(|c| seats(c))
        && let Some(i) = items.iter().position(|i| boss_rewards::is_reward(i))
    {
        let (check, item) = (free.remove(at), items.remove(i));
        seated.push(Placement { check, item });
    }
    seated
}

/// Trade each item its check may not hold for the next one's (wrapping)
/// that it may, where the other check may hold this one too: a gift's item
/// it can't give, or a map or compass outside where the pick lets it land.
fn trade(dealt: &mut [Placement], open: Let, progressive: bool) -> Result<()> {
    let n = dealt.len();
    let may = |p: &Placement, item| holds(p.check, item, progressive, open);
    for g in 0..n {
        let item = dealt[g].item;
        if may(&dealt[g], item) {
            continue;
        }
        let fits = |j: &usize| may(&dealt[g], dealt[*j].item) && may(&dealt[*j], item);
        let to = (1..n).map(|k| (g + k) % n).find(fits);
        let to = to.with_context(|| format!("no check left to trade {item} to"))?;
        dealt[g].item = dealt[to].item;
        dealt[to].item = item;
    }
    Ok(())
}
