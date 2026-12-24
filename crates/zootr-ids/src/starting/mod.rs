//! Items a new game starts with, swapped out of the shuffle pool. The
//! `opening` grants them.

use crate::known::{ItemName, flag, item};

mod inventory;
pub use inventory::{
    ARSENAL, BARRED, Given, Grant, NONE, NotAnItem, Start, cell_actor, cell_name, chest_item,
    given, granted, grid_actor, parse, seed_gives, startable, ungiven, upgrade, word_list,
};
pub use inventory::{
    BASE_HEARTS, CONTAINERS, HEARTS, LIFE_PER_HEART, MAX_PIECES, MOST_HEARTS, PER_HEART,
    RUPEE_WORD, item_of,
};

/// What a starting item's chest holds instead.
pub const FILLER: &ItemName = item::T_BOX_RUPEE_BLUE;

/// Navi's tutorial on first entering the Deku Tree sets this, and the D-pad
/// HUD and calling Navi stay off until it does.
pub fn navi_guide() -> String {
    format!("{}.Navi=true", flag::ACTION_GUIDE_IS_END)
}

/// `grants`, then each of `give` (by the name [`chest_item`] says) they
/// don't hold already: a second bottle is given beside one, a second bow
/// never.
pub fn with_gives(mut grants: Vec<Grant>, give: &[ItemName]) -> Vec<Grant> {
    for (at, g) in give.iter().enumerate() {
        let held: i32 = grants.iter().filter(|o| o.item == *g).map(|o| o.num).sum();
        let asked = match g == item::BOTTLE {
            true => give[..=at].iter().filter(|o| *o == g).count() as i32,
            false => 1,
        };
        if held < asked {
            grants.push(Grant {
                item: *g,
                num: 1,
                equip: false,
            });
        }
    }
    grants
}

/// Swap one copy of each of `owned` in `pool` for the filler: the item
/// itself, else its line's level the pool holds it as, else the same gear by
/// a shop's name for it ([`cell_actor`]). Returns the slot each of `owned`
/// left, `None` for one the pool doesn't hold.
pub fn swap_out(
    pool: &mut [ItemName],
    owned: &[ItemName],
    level: impl Fn(&ItemName) -> ItemName,
) -> Vec<Option<usize>> {
    let sold = |i: &ItemName, item: &ItemName| cell_actor(i).is_some_and(|a| chest_item(a) == item);
    let swap = |pool: &mut [ItemName], item: &ItemName| {
        let at = (pool.iter().position(|i| i == item))
            .or_else(|| pool.iter().position(|i| *i == level(item)))
            .or_else(|| pool.iter().position(|i| sold(i, item)))?;
        pool[at] = *FILLER;
        Some(at)
    };
    owned.iter().map(|item| swap(pool, item)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::item;
    use crate::vocab::Item;

    /// What a new game starting with `items` is granted.
    fn starting(items: &[Item]) -> Vec<Grant> {
        Start::of(items).grants(&crate::pouch::Pouch::default())
    }

    #[test]
    fn swapping_leaves_a_filler_once_per_item_or_its_level_and_skips_missing_ones() {
        needs_names!();
        let mut pool = [
            *item::SWORD_KOKIRI,
            ItemName::of("Item_A"),
            *item::SWORD_KOKIRI,
            *item::HOOKSHOT,
        ];
        let owned = [item::SWORD_KOKIRI, item::LONGSHOT, item::OCARINA_FAIRY].map(|n| *n);
        let level = |i: &ItemName| match i == item::LONGSHOT {
            true => *item::HOOKSHOT,
            false => ItemName::of(""),
        };
        let slots = swap_out(&mut pool, &owned, level);
        assert_eq!(
            pool.map(|i| i.get()),
            [
                FILLER.get(),
                "Item_A",
                item::SWORD_KOKIRI.get(),
                FILLER.get()
            ]
        );
        assert_eq!(slots, [Some(0), Some(3), None]);
    }

    /// The pool names a tunic and the Deku Shield by what a shop sells. A
    /// chest's copy goes first.
    #[test]
    fn gear_the_pool_names_otherwise_leaves_it_too() {
        needs_names!();
        let owned = Start::of(&[Item::GoronTunic, Item::DekuShield]).owned();
        let (sold, chest) = (*item::OBJ_SHIELD_DEKU, *item::T_BOX_SHIELD_DEKU);
        let mut pool = [*item::OBJ_ARMOR_GORON, *item::OBJ_ARMOR_ZORA, sold];
        assert!(
            swap_out(&mut pool, &owned, |i| *i)
                .iter()
                .all(Option::is_some)
        );
        assert_eq!(pool, [*FILLER, *item::OBJ_ARMOR_ZORA, *FILLER]);
        let mut both = [sold, chest];
        swap_out(&mut both, &[chest], |i| *i);
        assert_eq!(both, [sold, *FILLER]);
    }

    /// Each word by the name a new game grants it as.
    #[test]
    fn a_give_is_granted_under_the_name_a_start_uses() {
        needs_names!();
        let gives = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
            seed_gives(&words).unwrap()
        };
        let names = |start: Vec<Grant>, give: &[&str]| -> Vec<ItemName> {
            let give: Vec<_> = gives(give).iter().map(|g| ItemName::of(g)).collect();
            let all = with_gives(start, &give);
            all.into_iter().map(|g| g.item).collect()
        };
        let bow = starting(&[Item::Bow]);
        let alone: Vec<_> = bow.iter().map(|g| g.item).collect();
        assert_eq!(names(bow, &["bow"]), alone, "once");
        assert_eq!(gives(&["bottle-1"]), [item::BOTTLE.get()]);
        let two = [item::BOTTLE.get(); 2];
        assert_eq!(names(vec![], &["bottle-1", "bottle-2"]), two);
    }

    #[test]
    fn the_slingshot_brings_its_bullet_bag() {
        needs_names!();
        let actors: Vec<_> = starting(&[Item::Slingshot])
            .into_iter()
            .map(|g| g.item)
            .collect();
        assert_eq!(
            actors,
            [item::RANGE_SLING_SHOT.get(), item::BULLET_BAG_SMALL.get()]
        );
    }

    #[test]
    fn given_items_come_after_the_starting_ones_once_and_unequipped() {
        needs_names!();
        let give = [ItemName::of("Item_A"), *item::RANGE_SLING_SHOT];
        let actors: Vec<_> = (with_gives(starting(&[Item::Slingshot]), &give).into_iter())
            .map(|g| (g.item, g.equip))
            .collect();
        let want = [
            (*item::RANGE_SLING_SHOT, false),
            (*item::BULLET_BAG_SMALL, false),
            (ItemName::of("Item_A"), false),
        ];
        assert_eq!(actors, want);
    }
}
