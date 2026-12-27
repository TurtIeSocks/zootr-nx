//! The random half of the shuffle: a deal's items to its free checks at
//! random, then trades for any a check can't hold.

use std::collections::{BTreeSet, HashSet};

use anyhow::{Context, Result, ensure};

use super::{Deal, Placement};
use crate::boss_rewards;
use crate::checks::ItemCheck;
use crate::known::ItemName;
use crate::logic::scope::Inside;
use crate::narrowing::{Let, holds};
use crate::rng::Rng;
use crate::settings::NewGame;

/// `deal`'s placements, then its items at random, or left where they are
/// in vanilla mode. `inside` says which dungeon each check is in, for the
/// copies a pick keeps to a region.
pub fn scatter<'a>(
    deal: Deal<'a>,
    seed: u64,
    new_game: &NewGame,
    inside: &Inside,
) -> Result<Vec<Placement<'a>>> {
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
        let open = Let::of(new_game);
        kept_inside(&placed, open, inside)?;
        trade(&mut dealt, open, inside)?;
    }
    placed.extend(dealt);
    Ok(placed)
}

/// Refuse a key set by hand outside the dungeon a pick keeps it in
/// ([`crate::keys::KeyModes::pinned`]): nothing else could put it back.
pub fn kept_inside(placed: &[Placement], open: Let, inside: &Inside) -> Result<()> {
    for p in placed {
        let Some(own) = open.modes.pinned(&p.item) else {
            continue;
        };
        ensure!(
            inside.dungeon(p.check.hash) == Some(own),
            "{} is set at {} in {}, outside {}, where this seed keeps it",
            p.item,
            p.check.holder,
            p.check.area,
            own.label()
        );
    }
    Ok(())
}

/// Leave filler alone at the checks `new_game` excludes: each item logic
/// reads (`needed`) there trades for the next check's of `free` (wrapping)
/// that is filler, where each may hold the other's.
pub fn keep_off(
    placed: &mut [Placement],
    free: &HashSet<u64>,
    needed: &BTreeSet<&str>,
    new_game: &NewGame,
    inside: &Inside,
) -> Result<()> {
    let open = Let::of(new_game);
    let may = |p: &Placement, item: &ItemName| holds(p.check, item, open, inside);
    let excluded = |p: &Placement| new_game.excluded.contains(&p.check.hash);
    let n = placed.len();
    for g in 0..n {
        let (at, item) = (&placed[g], placed[g].item);
        if !excluded(at) || !free.contains(&at.check.hash) || !needed.contains(item.get()) {
            continue;
        }
        let takes = |j: &usize| {
            let p = &placed[*j];
            let filler = !excluded(p) && !needed.contains(p.item.get());
            filler && free.contains(&p.check.hash) && may(at, &p.item) && may(p, &item)
        };
        let to = (1..n).map(|k| (g + k) % n).find(takes);
        let to = to.with_context(|| {
            format!(
                "the exclusion list leaves no filler to trade {item} for, off {}",
                at.check.holder
            )
        })?;
        placed[g].item = placed[to].item;
        placed[to].item = item;
    }
    Ok(())
}

/// Take each check that `seats` a reward out of `free` and a stone or
/// medallion out of the shuffled `items` for it, while both last.
fn seat<'a>(
    free: &mut Vec<&'a ItemCheck>,
    items: &mut Vec<ItemName>,
    seats: impl Fn(&ItemCheck) -> bool,
) -> Vec<Placement<'a>> {
    let mut seated = Vec::new();
    while let Some(at) = free.iter().position(|c| seats(c))
        && let Some(i) = items.iter().position(boss_rewards::is_reward)
    {
        let (check, item) = (free.remove(at), items.remove(i));
        seated.push(Placement { check, item });
    }
    seated
}

/// Trade each item its check may not hold for the next one's (wrapping)
/// that it may, where the other check may hold this one too: a gift's item
/// it can't give, or a key, map or compass outside where a pick lets it
/// land.
fn trade(dealt: &mut [Placement], open: Let, inside: &Inside) -> Result<()> {
    let n = dealt.len();
    let may = |p: &Placement, item: &ItemName| holds(p.check, item, open, inside);
    for g in 0..n {
        let item = dealt[g].item;
        if may(&dealt[g], &item) {
            continue;
        }
        let fits = |j: &usize| may(&dealt[g], &dealt[*j].item) && may(&dealt[*j], &item);
        let to = (1..n).map(|k| (g + k) % n).find(fits);
        let to = to.with_context(|| format!("no check left to trade {item} to"))?;
        dealt[g].item = dealt[to].item;
        dealt[to].item = item;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::chest;
    use crate::dungeon::Dungeon;
    use crate::keys;
    use crate::known::item;
    use crate::settings::{DungeonKeys, Setting, Settings};

    #[test]
    fn an_excluded_check_trades_what_logic_reads_for_the_next_filler() {
        needs_names!();
        let (hook, bow, rupee) = (
            *item::HOOKSHOT,
            *item::WEAPON_RANGE_BOW,
            *item::T_BOX_RUPEE_GREEN,
        );
        let checks = [1, 2, 3].map(|hash| chest(hash, &rupee));
        let needed = BTreeSet::from([hook.get(), bow.get()]);
        let free = HashSet::from([1, 2, 3]);
        let new_game = NewGame {
            excluded: [1].into(),
            ..NewGame::default()
        };
        let kept_off = |items: [ItemName; 3]| {
            let mut placed: Vec<Placement> = (checks.iter().zip(items))
                .map(|(check, item)| Placement { check, item })
                .collect();
            keep_off(&mut placed, &free, &needed, &new_game, &Inside::default())?;
            Ok::<_, anyhow::Error>(placed.iter().map(|p| p.item).collect::<Vec<_>>())
        };
        assert_eq!(kept_off([hook, bow, rupee]).unwrap(), [rupee, bow, hook]);
        assert_eq!(kept_off([rupee, bow, hook]).unwrap(), [rupee, bow, hook]);
        let refused = kept_off([hook, bow, bow]).unwrap_err().to_string();
        assert!(refused.contains("leaves no filler"), "{refused}");
    }

    /// Nothing moves a key set by hand, so one set outside the dungeon its
    /// row keeps it in is an error that names both, and one inside stands.
    #[test]
    fn a_key_set_by_hand_outside_its_dungeon_is_refused() {
        needs_names!();
        let settings = Settings::from([
            (Setting::Chests, true.into()),
            (Setting::Keys, DungeonKeys::Singles.into()),
            (Setting::KeysOwnDungeon, true.into()),
        ]);
        let new_game = NewGame::from_settings(&settings).unwrap();
        let (forest, water) = (Dungeon::ForestTemple, Dungeon::WaterTemple);
        let key = keys::ring(forest);
        let inside = Inside::from_iter([(1, forest), (2, water)]);
        let checks = [1, 2, 3].map(|hash| chest(hash, &key));
        let set = |n: usize| {
            let (check, item) = (&checks[n], key);
            kept_inside(&[Placement { check, item }], Let::of(&new_game), &inside)
        };
        set(0).unwrap();
        for out in [1, 2] {
            let refused = set(out).unwrap_err().to_string();
            assert!(refused.contains("outside Forest Temple"), "{refused}");
        }
    }
}
