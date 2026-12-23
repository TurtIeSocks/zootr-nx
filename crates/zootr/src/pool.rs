//! What settings add to the pool, and what each added item takes the place
//! of there.

use anyhow::{Result, ensure};

use crate::known::{Name, actor};
use crate::settings::{NewGame, Setting};

/// The items `new_game` adds to the pool, each taking a junk item's place:
/// the bags, wallet, bracelet, scale and feather it shuffles, the Magic Meter
/// when magic doesn't come with the first magic item or progressive items
/// climb the magic line, and what each other feature adds.
pub fn added(new_game: &NewGame) -> Vec<&'static str> {
    let dealt = |id: Setting, name| new_game.on.has(id).then_some(name);
    let bracelet = dealt(Setting::ShuffleLift, crate::power_bracelet::NAME);
    let scale = dealt(Setting::ShuffleSwim, crate::bronze_scale::NAME);
    let feather = dealt(Setting::ShuffleJump, crate::rocs_feather::NAME);
    let meter = crate::progressive::Lines::of(new_game)
        .magic_meter
        .then_some(crate::magic::meter::NAME);
    crate::starter_bags::pooled(new_game)
        .chain(bracelet)
        .chain(scale)
        .chain(feather)
        .chain(crate::bombchu_bags::pooled(new_game))
        .chain(meter)
        .chain(crate::masks::pooled(new_game))
        .chain(crate::souls::pooled(new_game))
        .chain(crate::door_keys::pooled(new_game))
        .chain(crate::carpenters::pooled(&new_game.on))
        .chain(crate::hunt::piece::pooled(new_game))
        .collect()
}

/// The junk an added item takes the place of, cheapest first.
pub const JUNK: [&Name; 4] = [
    actor::T_BOX_RUPEE_GREEN,
    actor::T_BOX_RUPEE_BLUE,
    actor::T_BOX_RUPEE_RED,
    actor::T_BOX_RUPEE_PURPLE,
];

/// Where `pool` holds what an added item takes with no [`JUNK`] left: a
/// Recovery Heart, then ammo. The last pack of a kind stays, since a check
/// can need it.
fn spare(pool: &[&str]) -> Option<usize> {
    let heart = pool.iter().position(|i| *actor::OBJ_HEART == **i);
    let twice = |i: &&&str| pool.iter().filter(|o| o == i).count() > 1;
    heart.or_else(|| {
        let mut slots = pool.iter().enumerate();
        slots.find_map(|(at, i)| (crate::packs::is_ammo(i) && twice(&i)).then_some(at))
    })
}

/// Put each of `added` in `pool` in place of the cheapest rupee it holds,
/// or of what it can [`spare`]. Returns each one with what it took, or
/// refuses the seed when one finds nothing, naming it: left out, the item
/// would never come.
/// An empty pool trades nothing: plando placed every check (an
/// Archipelago seed's world traded before it did).
pub fn swap_in<'a>(pool: &mut [&'a str], added: &[&'a str]) -> Result<Vec<(&'a str, &'a str)>> {
    let mut traded = Vec::new();
    let mut left = Vec::new();
    for &item in added {
        let at = JUNK
            .iter()
            .find_map(|j| pool.iter().position(|i| *i == j.get()))
            .or_else(|| spare(pool));
        match at {
            Some(at) => {
                traded.push((item, pool[at]));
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
            1 => crate::names::pretty(item),
            n => format!("{n} × {}", crate::names::pretty(item)),
        })
        .collect();
    ensure!(
        left.is_empty() || pool.is_empty(),
        "no junk left in the pool for {}: turn on Chests, whose rupees make room for what settings add",
        left.join(", ")
    );
    Ok(traded)
}

/// `added` less what Link starts with, and `owned` less those: each of
/// `owned` that `added` holds, as itself or its `level`, leaves both. An
/// added item Link owns never joins the pool, so it takes no junk rupee.
pub fn less_owned<'a>(
    mut added: Vec<&'a str>,
    owned: Vec<&'static str>,
    level: impl Fn(&'a str) -> &'a str,
) -> (Vec<&'a str>, Vec<&'static str>) {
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
    use crate::known::item;
    use crate::known::ours::name;
    use crate::settings::{At, Bombchus, Settings, Words};

    /// A new game with each of `on` turned on.
    fn game(on: &[Setting]) -> NewGame {
        let settings: Settings = (on.iter()).map(|&id| (id, true.into())).collect();
        NewGame::from_settings(&settings).unwrap()
    }

    #[test]
    fn an_added_item_link_starts_with_leaves_both_lists() {
        needs_names!();
        let meter = crate::magic::meter::NAME;
        let added = vec![bombchu_bags::BAGS[0], bombchu_bags::BAGS[2], meter];
        // Progressive items hold Double Magic at the meter's level.
        let double = item::FAIRY_BLESS_MP_DOUBLE.get();
        let owned = vec![bombchu_bags::BAGS[0], double, item::SWORD_KOKIRI.get()];
        let level = |i| if i == double { meter } else { i };
        let (added, owned) = less_owned(added, owned, level);
        assert_eq!(added, [bombchu_bags::BAGS[2]]);
        assert_eq!(owned, [item::SWORD_KOKIRI.get()]);
    }

    #[test]
    fn each_setting_adds_its_items() {
        needs_names!();
        let meter = crate::magic::meter::NAME;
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
        assert_eq!(added(&swim), [crate::bronze_scale::NAME]);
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
        want.extend(bombchu_bags::BAGS);
        want.push(meter);
        assert_eq!(added(&all), want);
    }

    #[test]
    fn a_bag_takes_the_cheapest_rupee() {
        needs_names!();
        let (red, green) = (actor::T_BOX_RUPEE_RED.get(), actor::T_BOX_RUPEE_GREEN.get());
        let mut pool = [red, "Item_A", green, green];
        let traded = swap_in(
            &mut pool,
            &["Item_FakeBag", "Item_FakeBag2", "Item_FakeBag3"],
        )
        .unwrap();
        assert_eq!(
            pool,
            ["Item_FakeBag3", "Item_A", "Item_FakeBag", "Item_FakeBag2"]
        );
        assert_eq!(
            traded,
            [
                ("Item_FakeBag", green),
                ("Item_FakeBag2", green),
                ("Item_FakeBag3", red)
            ]
        );
    }

    #[test]
    fn a_bag_takes_a_heart_then_ammo_once_the_rupees_are_gone() {
        needs_names!();
        let green = actor::T_BOX_RUPEE_GREEN.get();
        let heart = actor::OBJ_HEART.get();
        let [bombs, chus] = [0, 1].map(|n| crate::packs::AMMO[n].pack.get());
        let mut pool = [chus, bombs, bombs, heart, green];
        let bags = ["Item_FakeBag", "Item_FakeBag2", "Item_FakeBag3"];
        let traded = swap_in(&mut pool, &bags).unwrap();
        assert_eq!(
            traded,
            [(bags[0], green), (bags[1], heart), (bags[2], bombs)]
        );
        // The last pack of a kind stays: a check can need it.
        assert_eq!(pool, [chus, bags[2], bombs, bags[1], bags[0]]);
        assert!(swap_in(&mut pool, &bags[..1]).is_err());
    }

    #[test]
    fn a_bag_with_no_rupee_left_refuses_the_seed() {
        needs_names!();
        let green = actor::T_BOX_RUPEE_GREEN.get();
        let mut pool = [green, "Item_A"];
        let err = swap_in(
            &mut pool,
            &["Item_FakeBag", "Item_FakeBag2", "Item_FakeBag3"],
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("for Fake Bag2, Fake Bag3:"), "{err}");
        assert_eq!(swap_in(&mut [], &["Item_FakeBag"]).unwrap(), []);
        // Many of one item name it once, with how many found no rupee.
        let mut pool = [green];
        let err = swap_in(&mut pool, &["Item_FakePiece"; 4]).unwrap_err();
        assert!(err.to_string().contains("for 3 × Fake Piece:"), "{err}");
    }

    #[test]
    fn the_keys_join_the_pool_only_with_the_doors_locked() {
        needs_names!();
        let keys = |g: &NewGame| {
            let added = crate::pool::added(g);
            added
                .into_iter()
                .filter(|i| crate::buildings::is_key(i))
                .count()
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

    fn souls(new_game: &NewGame) -> Vec<&'static str> {
        let added = crate::pool::added(new_game);
        added
            .into_iter()
            .filter(|i| crate::souls::is_soul(i))
            .collect()
    }

    #[test]
    fn each_setting_pools_its_own_souls_and_neither_is_on_by_default() {
        needs_names!();
        assert_eq!(souls(&game(&[])), Vec::<&str>::new());
        assert_eq!(souls(&game(&[Setting::ShuffleBossSouls])).len(), 8);
        assert_eq!(
            souls(&game(&[Setting::ShuffleGanonsSoul])),
            [name::SOUL_GANON.get()]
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
