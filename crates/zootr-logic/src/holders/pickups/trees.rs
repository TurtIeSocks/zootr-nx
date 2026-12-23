//! The trees Link bonks with a roll. A bonk shakes a resource out of the
//! tree's pack table, unless its placement names the empty table: those
//! are the Gold Skulltula trees, never touched (maintainer, 2026-12-18), as
//! crates hiding one aren't.

use oot_api::{Ability, Check, Placement};

use super::{DROP, Kind};
use crate::checks::Filler;
use crate::known::{actor, item};

/// The trees that drop when bonked. Each brings a Green Rupee to the pool,
/// as a bush does, or the drop its placement already names (the Blue
/// Rupee tree's).
pub const TREES: Kind = Kind {
    actors: &[
        actor::OBJ_TREE_A_01,
        actor::OBJ_TREE_A_02,
        actor::OBJ_TREE_TUTORIAL_A_01,
    ],
    item: Some(item::OBJ_RUPEE_GREEN),
    filler: Some(Filler::Plants),
    field: DROP,
    needs: Some(Ability::Roll.word()),
    named: None,
};

/// The drop table a Gold Skulltula tree's placement names.
const EMPTY: &str = "None";

/// Hyrule Field's Blue Rupee tree (child).
pub const RUPEE_TREE: Check = Check::HFStoneBridgeChildTree;

/// The plain tree the Blue Rupee tree's module makes in its place.
pub const AFTER: Placement = Placement::HFStoneBridgeChildPlainTree;

/// Whether tree `hash`, whose placement names drop table `table`, is a
/// check.
pub(super) fn dealt(hash: u64, table: Option<&str>) -> bool {
    table != Some(EMPTY) && hash != AFTER
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::checks::{self, banc_files, load_banc, str_field};
    use crate::game::dev_dump;
    use crate::known::{field, map};

    /// Every placement a swaying tree module names: the logic module that
    /// makes a Gold Skulltula fall from its tree.
    fn swaying(romfs: &ounce_romfs::Romfs) -> BTreeSet<u64> {
        let mut named = BTreeSet::new();
        for rel in banc_files(romfs).unwrap() {
            let doc = load_banc(romfs, &rel).unwrap();
            let Some(groups) = doc.root.as_map().unwrap().get(&**field::AI_GROUPS) else {
                continue;
            };
            for g in groups.as_array().unwrap() {
                if !str_field(g, "Logic")
                    .is_some_and(|l| l.contains(map::GIMMICK_SWAYING_TREE_SKULLTULA_GOLD_00.get()))
                {
                    continue;
                }
                named.extend(checks::references(g).iter().filter_map(checks::reference));
            }
        }
        named
    }

    #[test]
    fn no_gold_skulltula_tree_is_a_check() {
        let Some(romfs) = dev_dump() else { return };
        let named = swaying(&romfs);
        // Hyrule Field's two Skulltulas are in both ages' maps under one hash.
        assert_eq!(named.len(), 12, "7 trees and the 5 Skulltulas in them");
        let trees = TREES.checks(&romfs).unwrap();
        let held: Vec<u64> = (trees.iter().map(|c| c.hash))
            .filter(|h| named.contains(h))
            .collect();
        assert!(held.is_empty(), "Gold Skulltula trees dealt: {held:?}");
    }

    #[test]
    fn every_tree_but_the_empty_tabled_drops() {
        let Some(romfs) = dev_dump() else { return };
        let trees = TREES.checks(&romfs).unwrap();
        assert_eq!(
            trees.len(),
            51,
            "52 that drop, less the Blue Rupee tree's after"
        );
        let blue = trees
            .iter()
            .filter(|c| c.item == item::OBJ_RUPEE_BLUE.get());
        assert_eq!(
            blue.count(),
            1,
            "the Hyrule Field tree keeps its Blue Rupee"
        );
    }
}
