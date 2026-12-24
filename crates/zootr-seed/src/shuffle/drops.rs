//! What each check's actor gets written: its drop, and which checks need
//! one at all.

use std::collections::{HashMap, HashSet};

use super::Placement;
use crate::checks::{self, Dropped, ItemCheck};
use crate::known::ItemName;
use crate::progressive::Lines;
use crate::{ammo, gifts};

/// What a chest holding `item` drops. The one place a drop is decided.
/// Lines need nothing here: the hook upgrades them in the game, as it does
/// a magic jar's copy.
pub fn drop(item: &ItemName, lines: Lines) -> Dropped {
    if let Some(copy) = ammo::chest_copy(item, lines) {
        return Dropped::from(copy);
    }
    match ammo::swap(item, lines) {
        Some(swap) => Dropped {
            item: *ammo::without(lines),
            swap: Some(swap),
        },
        None => Dropped::from(item),
    }
}

/// The drops a mod has to write, shuffled or not: chests whose item
/// changed, whose drop swaps, or whose vanilla swap needs clearing.
pub fn drops(
    checks: &[ItemCheck],
    placements: &[Placement],
    lines: Lines,
) -> HashMap<u64, Dropped> {
    let entry = |c: &ItemCheck, item: &ItemName, placed: bool| {
        // The bean is given as the pack of ten.
        let given = crate::beans::given(item);
        let d = if gifts::is_prize(c) {
            // A minigame's chest can't be a substitute chest.
            Dropped::from(ammo::copy(item, lines).unwrap_or(*given))
        } else if !gifts::is_gift(c) && checks::is_chest(&c.holder) {
            drop(given, lines)
        } else {
            // The deal keeps swaps off gifts, and off the Boss Rush's pots:
            // a swap turns its holder into a substitute chest, which breaks
            // a pot. Inside, Link carries the Hall's pouch anyway.
            Dropped::from(given)
        };
        // A placed trap chest turns plain even holding its own Red Rupee:
        // left a trap, it would break and never give the check.
        let trap = placed && c.holder == **crate::checks::TRAP_CHEST;
        // A placed sale is rewritten holding its own item too: it sells
        // once, at Merchant Price, and Granny's shop opens for it.
        let sale = placed && gifts::of(c).is_some_and(gifts::Gift::is_sale);
        let changed = d.swap.is_some() || *item != c.item || c.substitute.is_some() || trap || sale;
        changed.then_some((c.hash, d))
    };
    let unmoved = checks.iter().filter_map(|c| entry(c, &c.item, false));
    let placed = placements
        .iter()
        .filter_map(|p| entry(p.check, &p.item, true));
    // Placements come last so they win.
    unmoved.chain(placed).collect()
}

/// Leaves a Vanilla+ game's chests as the game has them: of `drops`, only
/// a check `placements` gives another item. A randomizer's handling of a
/// check holding its own (the swaps, the opened traps) stays out.
pub fn moved(drops: &mut HashMap<u64, Dropped>, placements: &[Placement]) {
    let moved: HashSet<u64> = (placements.iter())
        .filter(|p| p.item != p.check.item)
        .map(|p| p.check.hash)
        .collect();
    drops.retain(|hash, _| moved.contains(hash));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Swap;
    use crate::checks::chest;
    use crate::keys;
    use crate::known::flow;
    use crate::settings::{self, NewGame};
    use crate::shuffle::tests::{game, holding, line, with_keys};
    use crate::shuffle::{Fixed, shuffle};

    #[test]
    fn a_key_chest_that_changes_gets_a_drop_and_one_that_doesnt_is_left() {
        needs_names!();
        let (checks, none) = (with_keys(), Fixed::new());
        let on = NewGame {
            keys: settings::DungeonKeys::Start,
            boss_keys: settings::BossKeys::Start,
            ..game(false, &[])
        };
        let p = shuffle(&checks, 7, &none, &on).unwrap();
        let d = drops(&checks, &p, Lines::default());
        for (hash, item) in [(3, keys::SMALL), (4, keys::BOSS)] {
            let now = holding(&p, hash);
            assert_eq!(d.contains_key(&hash), now != item);
        }
        let p = shuffle(&checks, 7, &none, &game(false, &[])).unwrap();
        assert!(drops(&checks, &p, Lines::default()).is_empty());
    }

    /// A swap turns its holder into a substitute chest, which would break
    /// a pot: a Boss Rush pot, which no gift takes, keeps its ammo.
    #[test]
    fn only_a_chest_takes_a_swap() {
        needs_names!();
        let arrows = crate::known::item::T_BOX_ARROW_BUNDLE_SMALL;
        let pot = ItemCheck {
            holder: "Obj_Pot_FakeDream".into(),
            ..chest(1, arrows)
        };
        let stand_ins = Lines::widest(false);
        let lines = Lines {
            stand_ins: false,
            ..stand_ins
        };
        let placed = |check| {
            [Placement {
                check,
                item: *arrows,
            }]
        };
        let d = drops(std::slice::from_ref(&pot), &placed(&pot), lines);
        assert_eq!(d.get(&pot.hash), None);
        let box_ = chest(2, &ItemName::of("Item_A"));
        let d = drops(std::slice::from_ref(&box_), &placed(&box_), lines);
        assert_eq!(d[&box_.hash].item, *ammo::without(lines));
        assert!(d[&box_.hash].swap.is_some());
        // The swap knows only the one rupee: a seed whose ammo gives what
        // Link is low on drops the copy, which the hook gives by.
        let d = drops(std::slice::from_ref(&box_), &placed(&box_), stand_ins);
        let copy = ammo::copy(arrows, stand_ins).unwrap();
        assert_eq!(d[&box_.hash], Dropped::from(copy));
    }

    /// The game's swap checks one item, and many turn magic on: a chest
    /// holding a magic jar drops its copy, which the hook levels.
    #[test]
    fn a_chest_holding_a_magic_jar_drops_its_copy() {
        needs_names!();
        let jar = crate::known::item::OBJ_MAGIC_JAR_SMALL;
        let box_ = chest(1, &ItemName::of("Item_A"));
        for lines in [Lines::default(), Lines::widest(false)] {
            let placed = [Placement {
                check: &box_,
                item: *jar,
            }];
            let d = drops(std::slice::from_ref(&box_), &placed, lines);
            let want = Dropped::from(ammo::copy(jar, lines).unwrap());
            assert_eq!(d.get(&box_.hash), Some(&want));
        }
    }

    /// A minigame's chest can't turn into a substitute one, so it drops
    /// the ammo's Red Rupee copy, with no swap.
    #[test]
    fn a_prize_chest_drops_ammos_copy() {
        needs_names!();
        let prize = ItemCheck {
            hash: gifts::PRIZE_CHESTS[0],
            ..chest(1, &ItemName::of("Item_A"))
        };
        for (ammo, _) in ammo::NEEDS {
            let placed = [Placement {
                check: &prize,
                item: *ammo,
            }];
            let lines = Lines::widest(false);
            let drops = drops(std::slice::from_ref(&prize), &placed, lines);
            let want = Dropped::from(ammo::copy(ammo, lines).unwrap());
            assert_eq!(drops.get(&prize.hash), Some(&want), "{ammo}");
        }
    }

    #[test]
    fn a_placed_sale_is_dealt_even_holding_its_own_item() {
        needs_names!();
        let sales = gifts::GIFTS.iter().filter(|g| g.is_sale());
        for gift in sales {
            let check = ItemCheck {
                hash: gift.hash(),
                ..chest(1, gift.item)
            };
            let placed = [Placement {
                check: &check,
                item: *gift.item,
            }];
            let one = std::slice::from_ref(&check);
            assert!(drops(one, &placed, Lines::default()).contains_key(&check.hash));
            assert!(
                drops(one, &[], Lines::default()).is_empty(),
                "{}",
                gift.giver
            );
        }
    }

    #[test]
    fn a_placed_trap_chest_is_dealt_even_holding_its_own_item() {
        let trap = ItemCheck {
            holder: crate::checks::TRAP_CHEST.to_string(),
            ..chest(1, &ItemName::of("Item_A"))
        };
        let placed = [Placement {
            check: &trap,
            item: ItemName::of("Item_A"),
        }];
        let d = drops(std::slice::from_ref(&trap), &placed, Lines::default());
        assert_eq!(d.get(&1).map(|d| d.item), Some(ItemName::of("Item_A")));
        // Unplaced (chests left vanilla), it stays the trap.
        assert!(drops(std::slice::from_ref(&trap), &[], Lines::default()).is_empty());
    }

    #[test]
    fn an_unmoved_line_chest_is_left_to_the_hook() {
        let ([_, (long, _)], none) = (line(0), Fixed::new());
        let race = ItemCheck {
            get_event: Some(flow::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX.to_string()),
            ..chest(3, long)
        };
        let checks = [chest(1, long), chest(2, &ItemName::of("Item_B")), race];
        let p = shuffle(&checks, 7, &none, &game(true, &[])).unwrap();
        assert!(p.iter().all(|p| p.check.hash != 3));
        assert!(drops(&checks, &p, Lines::default()).is_empty());
    }

    #[test]
    fn a_vanilla_substitute_chest_keeps_its_item_and_loses_its_swap() {
        needs_names!();
        let owned = ItemCheck {
            substitute: Some(ItemName::of("Item_B")),
            ..chest(1, &ItemName::of("Item_A"))
        };
        let (checks, none) = ([owned, chest(2, &ItemName::of("Item_B"))], Fixed::new());
        let p = shuffle(&checks, 7, &none, &game(true, &[])).unwrap();
        assert_eq!(p.len(), 2);
        let d = drops(&checks, &p, Lines::default());
        assert_eq!(
            d,
            HashMap::from([(1, Dropped::from(ItemName::of("Item_A")))])
        );
    }

    #[test]
    fn only_ammo_swaps() {
        needs_names!();
        let [(hook, _), _] = line(0);
        let (bombs, bag) = ammo::NEEDS[0];
        let swap = Swap {
            check: *bag,
            then: *bombs,
        };
        assert_eq!(
            drop(bombs, Lines::default()),
            Dropped {
                item: *ammo::without(Lines::default()),
                swap: Some(swap)
            }
        );
        for item in [*hook, ItemName::of("Item_A")] {
            assert_eq!(drop(&item, Lines::default()), Dropped::from(item));
        }
    }

    #[test]
    fn an_unshuffled_bomb_chest_gives_a_rupee_until_link_has_the_bag() {
        needs_names!();
        let (bombs, none) = (ammo::NEEDS[0].0, Fixed::new());
        let checks = [chest(1, bombs), chest(2, &ItemName::of("Item_B"))];
        let p = shuffle(&checks, 7, &none, &game(true, &[])).unwrap();
        let d = drops(&checks, &p, Lines::default());
        assert_eq!(d, HashMap::from([(1, drop(bombs, Lines::default()))]));
        assert_eq!(d[&1].item, *ammo::without(Lines::default()));
    }
}
