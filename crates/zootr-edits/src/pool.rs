//! What settings add to the pool, and what each added item takes the place
//! of there.

use anyhow::{Result, ensure};

use crate::english::same;
use crate::keys::INSTEAD;
use crate::known::{ItemName, item};
use crate::settings::{NewGame, Setting};

/// The items `new_game` adds to the pool, each taking a junk item's place:
/// the bags, wallet, bracelet, scale and feathers it shuffles, the Magic Meter
/// when magic doesn't come with the first magic item or progressive items
/// climb the magic line, a dungeon's spare small key, and what each other
/// feature adds.
pub fn added(new_game: &NewGame) -> Vec<ItemName> {
    let dealt = |id: Setting, name: &ItemName| new_game.on.has(id).then_some(*name);
    let bracelet = dealt(Setting::ShuffleLift, crate::power_bracelet::BRACELET);
    let scale = dealt(Setting::ShuffleSwim, crate::bronze_scale::SCALE);
    let feathers = [crate::feathers::KOKIRIS, crate::feathers::ROCS]
        .into_iter()
        .filter_map(|f| dealt(Setting::ShuffleJump, f));
    let meter = crate::progressive::Lines::of(new_game)
        .magic_meter
        .then_some(*crate::magic::meter::METER);
    crate::starter_bags::pooled(new_game)
        .chain(bracelet)
        .chain(scale)
        .chain(feathers)
        .chain(crate::bombchu_bags::pooled(new_game))
        .chain(meter)
        .chain(crate::masks::pooled(new_game))
        .chain(crate::souls::pooled(new_game).copied())
        .chain(crate::door_keys::pooled(new_game).copied())
        .chain(crate::carpenters::pooled(&new_game.on).copied())
        .chain(crate::npc_souls::pooled(new_game).copied())
        .chain(crate::hunt::piece::pooled(new_game).copied())
        .chain(crate::keys::KeyModes::of(new_game).spares())
        .collect()
}

/// The junk an added item takes the place of, cheapest first.
pub const JUNK: [&ItemName; 4] = [
    item::T_BOX_RUPEE_GREEN,
    item::T_BOX_RUPEE_BLUE,
    item::T_BOX_RUPEE_RED,
    item::T_BOX_RUPEE_PURPLE,
];

/// Where `pool` holds what an added item takes with no [`JUNK`] left: a
/// Recovery Heart, then ammo in the order of [`forms`](crate::packs::forms),
/// which Archipelago's world takes it in too. The last pack of a kind stays,
/// since a check can need it. Each counts by its name, as that world has them.
fn spare(pool: &[ItemName]) -> Option<usize> {
    let heart = pool.iter().position(|i| same(i) == item::OBJ_HEART);
    heart.or_else(|| {
        crate::packs::forms().find_map(|form| {
            let mut held = (0..pool.len()).filter(|&at| same(&pool[at]) == same(form));
            held.next().filter(|_| held.next().is_some())
        })
    })
}

/// Put each of `added` in `pool` in place of the cheapest rupee it holds,
/// or of what it can [`spare`]. The last `copies` Red Rupees ([`INSTEAD`])
/// are the places of the key and silver rupee copies dealt later, so they
/// go after all else. Returns the slot each one took, with what it held, or
/// refuses the seed when one finds nothing, naming it: left out, the item
/// would never come.
/// An empty pool trades nothing: plando placed every check (an
/// Archipelago seed's world traded before it did).
pub fn swap_in(
    pool: &mut [ItemName],
    added: &[ItemName],
    copies: usize,
) -> Result<Vec<(usize, ItemName)>> {
    let mut reds = pool.iter().filter(|i| *i == INSTEAD).count();
    let mut traded = Vec::new();
    let mut left = Vec::new();
    for &item in added {
        let at = JUNK
            .iter()
            .filter(|j| **j != INSTEAD || reds > copies)
            .find_map(|j| pool.iter().position(|i| i == *j))
            .or_else(|| spare(pool))
            .or_else(|| pool.iter().position(|i| i == INSTEAD));
        match at {
            Some(at) => {
                reds -= usize::from(pool[at] == *INSTEAD);
                traded.push((at, pool[at]));
                pool[at] = item;
            }
            None => match left.last_mut() {
                // Many copies of one item, as Triforce pieces, name it once.
                Some((last, n)) if *last == item => *n += 1,
                _ => left.push((item, 1)),
            },
        }
    }
    let left: Vec<String> = (left.into_iter())
        .map(|(item, n)| match n {
            1 => crate::names::pretty(&item),
            n => format!("{n} × {}", crate::names::pretty(&item)),
        })
        .collect();
    ensure!(
        left.is_empty() || pool.is_empty(),
        "no junk left in the pool for {}: {}",
        left.join(", "),
        crate::keys::NEEDS_ROOM
    );
    Ok(traded)
}

/// `added` less what Link starts with, and `owned` less those: each of
/// `owned` that `added` holds, as itself or its `level`, leaves both. An
/// added item Link owns never joins the pool, so it takes no junk rupee.
pub fn less_owned(
    mut added: Vec<ItemName>,
    owned: Vec<ItemName>,
    level: impl Fn(&ItemName) -> ItemName,
) -> (Vec<ItemName>, Vec<ItemName>) {
    let slots = crate::starting::swap_out(&mut added, &owned, level);
    let added = (added.into_iter().enumerate())
        .filter(|(at, _)| !slots.contains(&Some(*at)))
        .map(|(_, i)| i)
        .collect();
    let owned = (owned.into_iter().zip(slots))
        .filter(|(_, at)| at.is_none())
        .map(|(i, _)| i)
        .collect();
    (added, owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bombchu_bags;
    use crate::keys::KeyModes;
    use crate::known::item;
    use crate::known::ours::name;
    use crate::settings::{At, Bombchus, DungeonKeys, Settings, Words};

    /// A new game with each of `on` turned on.
    fn game(on: &[Setting]) -> NewGame {
        let settings: Settings = (on.iter()).map(|&id| (id, true.into())).collect();
        NewGame::from_settings(&settings).unwrap()
    }

    #[test]
    fn an_added_item_link_starts_with_leaves_both_lists() {
        needs_names!();
        let meter = *crate::magic::meter::METER;
        let bags = bombchu_bags::BAGS.map(|b| *b);
        let added = vec![bags[0], bags[2], meter];
        // Progressive items hold Double Magic at the meter's level.
        let double = *item::FAIRY_BLESS_MP_DOUBLE;
        let owned = vec![bags[0], double, *item::SWORD_KOKIRI];
        let level = |i: &ItemName| if *i == double { meter } else { *i };
        let (added, owned) = less_owned(added, owned, level);
        assert_eq!(added, [bags[2]]);
        assert_eq!(owned, [*item::SWORD_KOKIRI]);
    }

    #[test]
    fn each_setting_adds_its_items() {
        needs_names!();
        let meter = crate::magic::meter::METER;
        let shuffled = NewGame {
            on: Words::of([Setting::ShuffleMagicMeter]),
            ..Default::default()
        };
        assert_eq!(added(&shuffled), [meter]);
        let game = NewGame::default();
        assert!(added(&game).is_empty());
        // Progressive items keep the meter in the pool, so the line climbs.
        let climbing = NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..game.clone()
        };
        assert_eq!(added(&climbing), [meter]);
        // Swimming shuffled puts the Bronze Scale in the pool.
        let swim = NewGame {
            on: Words::of([Setting::ShuffleSwim]),
            ..game.clone()
        };
        assert_eq!(added(&swim), [crate::bronze_scale::SCALE]);
        // Jumping shuffled puts both feathers in it.
        let jump = NewGame {
            on: Words::of([Setting::ShuffleJump]),
            ..game.clone()
        };
        let feathers = [crate::feathers::KOKIRIS, crate::feathers::ROCS];
        assert_eq!(added(&jump), feathers.map(|f| *f));
        // A spare small key for each temple that gets one.
        let spare = NewGame {
            keys: DungeonKeys::Singles,
            on: Words::of([Setting::SpareSmallKeys]),
            ..game.clone()
        };
        assert_eq!(added(&spare), KeyModes::of(&spare).spares());
        assert_eq!(added(&spare).len(), 2);
        let all = NewGame {
            on: Words::of([
                Setting::ShuffleNutBag,
                Setting::ShuffleStickBag,
                Setting::ShuffleMagicMeter,
            ]),
            bombchus: Bombchus::Bag,
            ..Default::default()
        };
        let mut want = vec![item::NUT_BAG_SMALL.get(), item::STICK_BAG_SMALL.get()];
        want.extend(bombchu_bags::BAGS.map(|b| b.get()));
        want.push(meter);
        assert_eq!(added(&all), want);
    }

    const BAGS: [&str; 3] = ["Item_FakeBag", "Item_FakeBag2", "Item_FakeBag3"];

    #[test]
    fn a_bag_takes_the_cheapest_rupee() {
        needs_names!();
        let (red, green) = (*item::T_BOX_RUPEE_RED, *item::T_BOX_RUPEE_GREEN);
        let mut pool = [red, ItemName::of("Item_A"), green, green];
        let bags = BAGS.map(ItemName::of);
        let traded = swap_in(&mut pool, &bags, 0).unwrap();
        assert_eq!(pool, [BAGS[2], "Item_A", BAGS[0], BAGS[1]]);
        assert_eq!(traded, [(2, green), (3, green), (0, red)]);
    }

    #[test]
    fn a_bag_takes_a_copy_s_red_rupee_last() {
        needs_names!();
        let (red, purple) = (*INSTEAD, *item::T_BOX_RUPEE_PURPLE);
        let mut pool = [red, red, purple];
        let bags = BAGS.map(ItemName::of);
        let traded = swap_in(&mut pool, &bags, 1).unwrap();
        assert_eq!(traded, [(0, red), (2, purple), (1, red)]);
    }

    #[test]
    fn a_bag_takes_a_heart_then_ammo_once_the_rupees_are_gone() {
        needs_names!();
        let green = *item::T_BOX_RUPEE_GREEN;
        let heart = *item::OBJ_HEART;
        let [bombs, chus] = [0, 1].map(|n| crate::packs::AMMO[n].pack);
        let mut pool = [*chus, *bombs, *bombs, heart, green];
        let bags = BAGS.map(ItemName::of);
        let traded = swap_in(&mut pool, &bags, 0).unwrap();
        assert_eq!(traded, [(4, green), (3, heart), (1, *bombs)]);
        // The last pack of a kind stays: a check can need it.
        assert_eq!(pool, [*chus, bags[2], *bombs, bags[1], bags[0]]);
        assert!(swap_in(&mut pool, &bags[..1], 0).is_err());
        // The kinds go in one order, wherever the pool holds them.
        let mut pool = [*chus, *chus, *bombs, *bombs];
        let traded = swap_in(&mut pool, &bags[..2], 0).unwrap();
        assert_eq!(traded, [(2, *bombs), (0, *chus)]);
    }

    #[test]
    fn a_bag_with_no_rupee_left_refuses_the_seed() {
        needs_names!();
        let green = *item::T_BOX_RUPEE_GREEN;
        let mut pool = [green, ItemName::of("Item_A")];
        let bags = BAGS.map(ItemName::of);
        let err = swap_in(&mut pool, &bags, 0).unwrap_err().to_string();
        assert!(err.contains("for Fake Bag2, Fake Bag3:"), "{err}");
        assert_eq!(swap_in(&mut [], &bags[..1], 0).unwrap(), []);
        // Many of one item name it once, with how many found no rupee.
        let mut pool = [green];
        let err = swap_in(&mut pool, &[ItemName::of("Item_FakePiece"); 4], 0).unwrap_err();
        assert!(err.to_string().contains("for 3 × Fake Piece:"), "{err}");
    }

    #[test]
    fn the_keys_join_the_pool_only_with_the_doors_locked() {
        needs_names!();
        let keys = |g: &NewGame| {
            let added = crate::pool::added(g);
            added.into_iter().filter(crate::buildings::is_key).count()
        };
        let vanilla = NewGame::from_settings(&Settings::default()).unwrap();
        assert_eq!(keys(&vanilla), 0);
        assert_eq!(keys(&game(&[])), 0);
        assert_eq!(
            keys(&game(&[Setting::LockOverworldDoors])),
            crate::buildings::COUNT
        );
        assert!(vanilla.on.has(At::Off(Setting::LockOverworldDoors)));
    }

    fn souls(new_game: &NewGame) -> Vec<ItemName> {
        let added = crate::pool::added(new_game);
        added.into_iter().filter(crate::souls::is_soul).collect()
    }

    #[test]
    fn each_setting_pools_its_own_souls_and_neither_is_on_by_default() {
        needs_names!();
        assert!(souls(&game(&[])).is_empty());
        assert_eq!(souls(&game(&[Setting::ShuffleBossSouls])).len(), 8);
        assert_eq!(
            souls(&game(&[Setting::ShuffleGanonsSoul])),
            [*name::SOUL_GANON]
        );
        assert_eq!(
            souls(&game(&[
                Setting::ShuffleBossSouls,
                Setting::ShuffleGanonsSoul
            ]))
            .len(),
            9
        );
    }
}
