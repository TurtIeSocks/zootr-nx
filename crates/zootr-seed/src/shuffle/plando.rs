//! Plando's placements: what a plando and the settings pin before the
//! deal, each at the level the pool holds it.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail};

use super::{Dealer, Placement};
use crate::holders::links::Links;
use crate::known::ItemName;
use crate::narrowing::shuffleable;
use crate::settings::Setting;
use crate::{gifts, progressive};

impl<'a> Dealer<'a, '_> {
    /// A pinned item at the level the pool holds it. A line's id
    /// (`Rando_Progressive_Hookshot`) pins the line, which only a seed with
    /// progressive items deals.
    fn pinned(&self, item: &str) -> Result<ItemName> {
        let Some(line) = progressive::by_id(item) else {
            return Ok(self.level(&self.packed(&ItemName::of(item))));
        };
        if !self.new_game.on.has(Setting::ProgressiveItems) {
            let levels: Vec<_> = line.levels.iter().map(|(d, _)| d.get()).collect();
            bail!(
                "{item} needs progressive items on: pin one level instead ({})",
                levels.join(", ")
            );
        }
        let levels = self.lines.climbs(line.top());
        let levels = levels.with_context(|| format!("this seed has no {}", line.label))?;
        Ok(*levels[0].0)
    }

    /// Plando's placements, each at the level the pool holds it.
    pub(super) fn plando(&self) -> Result<Vec<Placement<'a>>> {
        let mut placed = Vec::new();
        let mut seen = HashSet::new();
        // Reversed, so a hash's first check wins.
        let checks: HashMap<u64, _> = self.checks.iter().rev().map(|c| (c.hash, c)).collect();
        let links = Links::of(self.new_game);
        for (&hash, item) in self.fixed {
            let main = links.main(hash);
            let check = checks.get(&main).copied();
            let check = check.with_context(|| format!("no check with hash {hash}"))?;
            let item = self.pinned(item)?;
            if !seen.insert(main) {
                bail!("check {main} has more than one fixed placement");
            }
            placed.push(Placement { check, item });
        }
        Ok(placed)
    }

    /// Place the story items a setting starts Link with at their checks,
    /// so the pool holds no second.
    pub(super) fn pin_story(&self, placed: &mut Vec<Placement<'a>>) -> Result<()> {
        for (hash, item) in gifts::pinned(&self.new_game.on) {
            match self.fixed.get(&hash) {
                Some(own) if own == item.get() => continue,
                Some(own) => {
                    bail!("check {hash} holds {item} with this game's settings, not {own}")
                }
                None => {}
            }
            let check = (self.checks.iter()).find(|c| c.hash == hash && shuffleable(c, self.open));
            if let Some(check) = check {
                placed.push(Placement { check, item: *item });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::super::tests::{game, holding};
    use super::super::{Fixed, shuffle};
    use crate::checks::chest;
    use crate::known::{ItemName, item};
    use crate::settings::{NewGame, Setting, Words};
    use crate::vocab::Item;
    use crate::{pool, progressive};

    #[test]
    fn plando_takes_its_item_out_of_the_pool() {
        needs_names!();
        let checks = [
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
            chest(3, &ItemName::of("Item_C")),
        ];
        let fixed = Fixed::from([(1, "Item_C".into())]);
        let p = shuffle(&checks, 7, &fixed, &game(false, &[])).unwrap();
        assert_eq!(p.len(), 3);
        assert_eq!(holding(&p, 1), "Item_C");
        let mut rest = [holding(&p, 2), holding(&p, 3)];
        rest.sort();
        assert_eq!(rest, ["Item_A", "Item_B"]);
    }

    #[test]
    fn a_pin_on_a_merged_spot_s_copy_lands_on_its_check() {
        needs_names!();
        let main = Check::KFRockCircleChildBush1.hash();
        let copy = Check::KFRockCircleAdultBush1.hash();
        let checks = [
            chest(main, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
        ];
        let fixed = Fixed::from([(copy, "Item_B".into())]);
        let on = NewGame {
            on: Words::of([Setting::MergeAges]),
            ..game(false, &[])
        };
        let p = shuffle(&checks, 7, &fixed, &on).unwrap();
        assert_eq!(holding(&p, main), "Item_B");
        assert!(shuffle(&checks, 7, &fixed, &game(false, &[])).is_err());
    }

    #[test]
    fn a_lines_id_pins_its_first_level_with_progressive_items_alone() {
        needs_names!();
        // A rupee for the Magic Meter progressive items add.
        let green = pool::JUNK[0];
        let checks = [chest(1, &ItemName::of("Item_A")), chest(2, green)];
        let hookshot = progressive::named(item::HOOKSHOT.get()).unwrap();
        let fixed = Fixed::from([(1, hookshot.id())]);
        let on = NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..game(false, &[])
        };
        let p = shuffle(&checks, 7, &fixed, &on).unwrap();
        assert_eq!(holding(&p, 1), item::HOOKSHOT.get());
        let Err(off) = shuffle(&checks, 7, &fixed, &game(false, &[])) else {
            panic!("a line's id pinned with progressive items off");
        };
        assert!(
            off.to_string().contains("needs progressive items on"),
            "{off}"
        );
    }

    /// The pool's Longshot is the line's second Hookshot, so both pins
    /// come out of it and nothing else does.
    #[test]
    fn two_levels_of_a_line_pinned_both_leave_the_pool() {
        needs_names!();
        let (hook, long) = (item::HOOKSHOT.get(), item::LONGSHOT.get());
        // A rupee for the Magic Meter progressive items add.
        let held = [hook, long, "Item_A", "Item_B", pool::JUNK[0].get()];
        let checks: Vec<_> = (1..)
            .zip(held)
            .map(|(h, item)| chest(h, &ItemName::of(item)))
            .collect();
        let fixed = Fixed::from([(3, hook.into()), (4, long.into())]);
        let on = NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..game(false, &[])
        };
        let p = shuffle(&checks, 7, &fixed, &on).unwrap();
        let mut rest = [1, 2, 5].map(|h| holding(&p, h));
        rest.sort();
        assert!(
            rest.contains(&"Item_A") && rest.contains(&"Item_B"),
            "{rest:?}"
        );
        assert!(!rest.contains(&hook), "{rest:?}");
    }

    #[test]
    fn plando_still_places_a_starting_item() {
        needs_names!();
        let sword = item::SWORD_KOKIRI;
        let checks = [chest(1, sword), chest(2, &ItemName::of("Item_B"))];
        let fixed = Fixed::from([(2, sword.to_string())]);
        let p = shuffle(&checks, 7, &fixed, &game(false, &[Item::KokiriSword])).unwrap();
        assert_eq!(holding(&p, 2), sword.get());
        assert_eq!(holding(&p, 1), "Item_B");
    }
}
