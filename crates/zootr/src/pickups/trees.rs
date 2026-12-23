//! Trees Link bonks with a roll. A bonk shakes a resource out of the
//! tree's pack table, unless its placement names the empty table: those
//! are the Gold Skulltula trees, never touched (maintainer, 2026-12-18), as
//! crates hiding one aren't. A dealt tree drops its item alone, from a
//! table that can't also roll a resource ([`super::seats::no_drop`]), and
//! once it's taken its vanilla twin rolls again from the next load
//! (`picked`).
//!
//! Hyrule Field's Blue Rupee tree is the game's own once-only tree: its
//! module swaps it for a plain tree ([`AFTER`]) from the load after a
//! shake. That plain tree is its twin, so it stays vanilla, and the swap
//! waits for the take instead ([`write`]), or a shake with the item left
//! behind would lose the check (maintainer, 2026-12-19).

use anyhow::Result;
use oot_api::{Ability, Check, Placement};
use ounce_formats::ainb::Patch;
use ounce_romfs::{ModBuilder, Romfs};

use super::{DROP, Kind};
use crate::checks::Filler;
use crate::graphs::{logic, node};
use crate::known::{actor, field, flag, map};

/// The trees that drop when bonked. Each brings a Green Rupee to the pool,
/// as a bush does, or the drop its placement already names (the Blue
/// Rupee tree's).
pub const TREES: Kind = Kind {
    actors: &[
        actor::OBJ_TREE_A_01,
        actor::OBJ_TREE_A_02,
        actor::OBJ_TREE_TUTORIAL_A_01,
    ],
    item: Some(actor::OBJ_RUPEE_GREEN),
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
const AFTER: Placement = Placement::HFStoneBridgeChildPlainTree;

/// The module that swaps the Blue Rupee tree for [`AFTER`].
const SWAP: &crate::known::Name = map::HYRULE_FIELD_CHILD_PREFAB_F06D;

/// Whether tree `hash`, whose placement names drop table `table`, is a
/// check.
pub(super) fn dealt(hash: u64, table: Option<&str>) -> bool {
    table != Some(EMPTY) && hash != AFTER
}

/// The swap module, reading the Blue Rupee tree's picked flag where it read
/// the shake's.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let path = logic(SWAP);
    builder.write(&path, &swapped(romfs.read(&path)?)?)
}

/// `module` with its swap reading the tree's picked flag.
fn swapped(module: Vec<u8>) -> Result<Vec<u8>> {
    let mut patch = Patch::new(module)?;
    let reads = (
        field::HOLD_GAME_DATA_GET_BOOL_SIMPLE,
        field::GAME_DATA_NAME_BOOL,
    );
    let shaken = node(
        patch.graph(),
        reads,
        flag::HRL_FIELD_IS_GET_RUPEE_FROM_TREE.get(),
    )?;
    let picked = crate::picked::flag(RUPEE_TREE.hash());
    patch.set_str(shaken, field::GAME_DATA_NAME_BOOL.get(), &picked)?;
    Ok(patch.into_bytes())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::checks::{banc_files, load_banc, str_field};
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
                let refs = g.as_map().unwrap()[super::super::groups::REFERENCES]
                    .as_array()
                    .unwrap();
                named.extend(refs.iter().filter_map(super::super::groups::reference));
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
    fn the_swap_waits_for_the_rupee_tree_s_take() {
        let Some(romfs) = dev_dump() else { return };
        let new = swapped(romfs.read(&logic(SWAP)).unwrap()).unwrap();
        let g = ounce_formats::ainb::Graph::parse(&new).unwrap();
        let reads = |name: &str| {
            let read =
                |n: &&ounce_formats::ainb::Node| n.str(field::GAME_DATA_NAME_BOOL) == Some(name);
            g.nodes.iter().filter(read).count()
        };
        assert_eq!(reads(&crate::picked::flag(RUPEE_TREE.hash())), 1);
        // The shake still sets its own flag: only the swap stopped reading it.
        assert_eq!(reads(flag::HRL_FIELD_IS_GET_RUPEE_FROM_TREE.get()), 1);
    }

    #[test]
    fn the_swap_module_makes_the_after_tree() {
        let Some(romfs) = dev_dump() else { return };
        let g = ounce_formats::ainb::Graph::parse(&romfs.read(&logic(SWAP)).unwrap()).unwrap();
        let trees = (g.nodes.iter()).filter(|n| n.name == field::ACTOR_LOGIC_TREE);
        assert_eq!(trees.count(), 2, "the Blue Rupee tree and the one after it");
        let checks = TREES.checks(&romfs).unwrap();
        assert!(checks.iter().any(|c| c.hash == RUPEE_TREE));
        assert!(!checks.iter().any(|c| c.hash == AFTER));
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
            .filter(|c| c.item == actor::OBJ_RUPEE_BLUE.get());
        assert_eq!(
            blue.count(),
            1,
            "the Hyrule Field tree keeps its Blue Rupee"
        );
    }
}
