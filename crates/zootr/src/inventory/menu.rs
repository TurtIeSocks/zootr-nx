//! What the pause menu puts on, by the grid's cells.

use super::Section;
use super::grid::GRID;
use crate::known::{Name, item};

/// Each cell of the item, trade, mask and equipment rows that the menu
/// puts on, its tiers lowest first. A cell that shows its count's icon
/// (the Deku Sticks) puts on that count, not its bags. Bottles are left
/// out: the menu's ring never selects one.
pub fn menu() -> Vec<Vec<&'static Name>> {
    use Section::*;
    (GRID.iter())
        .filter(|s| matches!(s.section, Inventory | Trade | Masks | Equipment))
        .filter(|s| s.icon != Some(item::BOTTLE))
        .map(|s| match (s.icon, s.count) {
            (Some(icon), Some(count)) if icon == count => vec![count],
            _ => s.tiers.to_vec(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{actor, field};

    #[test]
    fn the_menu_puts_on_a_pouchs_count_not_its_bags_and_no_bottle() {
        let menu = menu();
        for cell in [
            &[item::DEKU_STICK][..],
            &[actor::WEAPON_RANGE_BOW],
            &[item::HOOKSHOT, item::LONGSHOT],
            &[item::WEIRD_EGG, item::ALARM_CUCCO],
            &[actor::ARMOR_CHILD_MASK_BUNNY],
            &[actor::ARMOR_ADULT_HEAVY_BOOT],
        ] {
            assert!(menu.iter().any(|c| c == cell), "{cell:?}");
        }
        let all = menu.concat();
        for not in [
            item::STICK_BAG_SMALL,
            field::BOTTLE_A,
            item::SCALE_SILVER,
            item::MELODY_TIME_SONG,
            item::ARROW_NORMAL,
        ] {
            assert!(!all.contains(&not), "{not:?}");
        }
    }
}
