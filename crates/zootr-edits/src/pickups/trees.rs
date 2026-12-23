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
use ounce_formats::ainb::Patch;
use ounce_romfs::{ModBuilder, Romfs};

use crate::graphs::{logic, node};
pub use crate::holders::pickups::trees::*;
use crate::known::{MapName, field, flag, map};

/// The module that swaps the Blue Rupee tree for [`AFTER`].
const SWAP: &MapName = map::HYRULE_FIELD_CHILD_PREFAB_F06D;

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
    use super::*;
    use crate::game::dev_dump;
    use crate::known::field;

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
}
