//! Trees Link bonks with a roll. A bonk shakes a resource out of the
//! tree's pack table, unless its placement names the empty table: those
//! are the Gold Skulltula trees, never touched (maintainer, 2026-12-18), as
//! crates hiding one aren't. A dealt tree drops its item alone, from a
//! table that can't also roll a resource ([`super::seats::no_drop`]), and
//! once it's taken its vanilla twin stands in its place (`picked`).
//!
//! Hyrule Field's Blue Rupee tree is the game's own once-only tree: its
//! module swaps it for a plain tree ([`AFTER`]) from the load after a
//! shake. That plain tree is its twin, so it stays vanilla, and the swap
//! comes at the take instead ([`write`]): a shake with the item left behind
//! would lose the check (maintainer, 2026-12-19), and a swap at the next
//! load leaves the tree gold after its take.
//!
//! Only a tree under its own hash feels a bonk: a copy on its spot never
//! drops, whatever its body (played 2026-12-26). So a tree dealt a line's
//! level or ammo isn't copied for each step. It drops the first step, and
//! each stale one leaves the next ([`super::moved`]). Its twin is a copy
//! too, and drops nothing.

use anyhow::Result;
use ounce_formats::ainb::File;
use ounce_romfs::{ModBuilder, Romfs};

use crate::graphs::{link_from, logic, node};
pub use crate::holders::pickups::trees::*;
use crate::known::{ModuleName, field, flag, module};

/// The module that swaps the Blue Rupee tree for [`AFTER`].
const SWAP: &ModuleName = module::HYRULE_FIELD_CHILD_PREFAB_F06D;

/// The swap module, reading the Blue Rupee tree's picked flag where it read
/// the shake's, all the time and not only at the load.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let path = logic(SWAP);
    builder.write(&path, &swapped(&romfs.read(&path)?)?)
}

/// `module` with its swap following the tree's picked flag.
fn swapped(module: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(module)?;
    let reads = (
        field::HOLD_GAME_DATA_GET_BOOL_SIMPLE,
        field::GAME_DATA_NAME_BOOL,
    );
    let g = f.graph()?;
    let shaken = node(&g, reads, flag::HRL_FIELD_IS_GET_RUPEE_FROM_TREE.get())?;
    let (swap, ..) = link_from(&g, shaken, field::BOOL.get())?;
    let picked = crate::picked::flag(RUPEE_TREE.hash());
    f.set_value(shaken, field::GAME_DATA_NAME_BOOL, &*picked)?;
    f.set_value(swap, field::UPDATE_ONCE.get(), false)?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use oot_api::Check;
    use ounce_formats::ainb::Value;
    use ounce_formats::murmur3;
    use zootr_hook::Spot;

    use super::*;
    use crate::actors::Tables;
    use crate::checks::{self, Dropped, ItemCheck};
    use crate::game::dev_dump;
    use crate::gamedata::{GameData, Op};
    use crate::holders::links::Links;
    use crate::known::{ItemName, MapName, field, item};
    use crate::made::Items;
    use crate::picked;
    use crate::pickups::steps::{self, Steps};
    use crate::pickups::{DROP, stale};
    use crate::progressive::Lines;
    use crate::settings::NewGame;

    const TREE: Check = Check::HFNorthAdultTree1;

    /// Every tree, [`TREE`] dealt `item`.
    fn dealt(romfs: &Romfs, item: &ItemName) -> (Vec<ItemCheck>, HashMap<u64, Dropped>) {
        let drops = HashMap::from([(TREE.hash(), Dropped::from(item))]);
        (TREES.checks(romfs).unwrap(), drops)
    }

    /// The fields the trees are written with, [`TREE`] dealt `item`.
    fn fields(romfs: &Romfs, item: &ItemName, name: &str) -> Vec<String> {
        let (checks, drops) = dealt(romfs, item);
        let dir = scratch::dir(name);
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        let mut tables = Tables::load(romfs).unwrap();
        let new_game = NewGame::rings();
        let items = Items::new(&new_game, &[]);
        let links = Links::apart();
        crate::pickups::write(
            romfs,
            &mut builder,
            &mut tables,
            &checks,
            &drops,
            &items,
            links,
        )
        .unwrap()
    }

    /// Its table goes, so the Green Rupee it brings to the pool has to be a
    /// drop of its own, or it drops nothing.
    #[test]
    fn a_tree_keeping_its_rupee_drops_it() {
        let Some(romfs) = dev_dump() else { return };
        let fields = fields(&romfs, item::OBJ_RUPEE_GREEN, "zootr-tree-own");
        for c in TREES.checks(&romfs).unwrap() {
            assert!(fields.contains(&format!("{}.{DROP}={}", c.hash, c.item)));
        }
    }

    /// A copy of a tree never drops, so the tree is placed once and stands
    /// till its item's taken, whatever the step. It drops the first, alone,
    /// and a take of any step is the tree's.
    #[test]
    fn a_tree_dealt_ammo_stands_once_and_drops_every_step_in_turn() {
        let Some(romfs) = dev_dump() else { return };
        let jar = item::OBJ_MAGIC_JAR_SMALL;
        let hash = TREE.hash();
        let of_tree = format!("{hash}.");
        let fields = fields(&romfs, jar, "zootr-tree-steps");
        let mut own: Vec<_> = fields.iter().filter(|f| f.starts_with(&of_tree)).collect();
        own.sort();
        let (trees, drops) = dealt(&romfs, jar);
        let new_game = NewGame::rings();
        let items = Items::new(&new_game, &[]);
        let lines = Lines::of(&items);
        let moved = crate::pickups::moved(&trees, &drops, lines, Links::apart());
        let actors: Vec<_> = (moved.iter().filter(|m| m.of == hash))
            .map(|m| m.actor.clone())
            .collect();
        assert!(actors.len() > 1 && actors.iter().all(|a| a.starts_with(stale::STEP)));
        let first = format!("{hash}.{DROP}={}", actors[0]);
        let mut expected = [first, crate::pickups::seats::no_drop(hash)];
        expected.sort();
        assert_eq!(own, expected.iter().collect::<Vec<_>>());

        let holders = picked::holders(&trees, &drops, Links::apart());
        let gd = GameData::load(&romfs).unwrap();
        let steps = Steps::new(
            &trees,
            &drops,
            lines,
            &holders,
            &gd,
            &HashMap::new(),
            Links::apart(),
        )
        .unwrap();
        assert!(steps.copies.is_empty());
        let gate = (steps.exps.iter()).find(|(n, _)| *n == steps::gate(hash));
        let unpicked = vec![Op::Exp(murmur3(picked::got(hash))), Op::Not];
        assert_eq!(gate.unwrap().1, unpicked);
        for actor in &actors {
            assert!(steps.exps.iter().any(|(n, _)| *n == stale::exp(actor)));
        }

        let file = &trees.iter().find(|c| c.hash == hash).unwrap().file;
        let mut doc = checks::load_banc(&romfs, file).unwrap();
        picked::place(&mut doc.root, &holders).unwrap();
        steps.place(&mut doc.root).unwrap();
        checks::set_fields(&mut doc.root, &[expected[0].clone(), expected[1].clone()]).unwrap();
        let map = MapName::of("FakeHill_Adult");
        let mut spots = picked::spots(&map, &doc.root, &holders, &[]).unwrap();
        picked::chain(&mut spots, &steps.chained);
        let named = |a: &String| {
            let name = Spot::name_hash(a.as_bytes());
            spots.iter().find(|s| s.placed == hash && s.name == name)
        };
        let flag = murmur3(picked::flag(hash));
        assert!(actors.iter().all(|a| named(a).unwrap().flag == flag));
    }

    /// A bonk leaves the tree up, so its twin stands from the take: held
    /// back to the next load, it left a hole where the tree was.
    #[test]
    fn a_trees_twin_stands_as_soon_as_its_drop_is_picked() {
        let Some(romfs) = dev_dump() else { return };
        let (trees, drops) = dealt(&romfs, item::HOOKSHOT);
        let holders = picked::holders(&trees, &drops, Links::apart());
        assert!(picked::held_flags(&holders).is_empty());
        let hash = TREE.hash();
        let gd = GameData::load(&romfs).unwrap();
        let exps = picked::exps(&holders, &[], &gd).unwrap();
        let grown = exps.iter().find(|(n, _)| *n == picked::grown(hash));
        assert_eq!(grown.unwrap().1, [Op::Exp(murmur3(picked::got(hash)))]);
        let file = &trees.iter().find(|c| c.hash == hash).unwrap().file;
        let mut doc = checks::load_banc(&romfs, file).unwrap();
        picked::place(&mut doc.root, &holders).unwrap();
        let map = MapName::of("FakeHill_Adult");
        let spots = picked::spots(&map, &doc.root, &holders, &[]).unwrap();
        let spot = spots.iter().find(|s| s.placed == hash).unwrap();
        assert_ne!(spot.twin, 0);
        assert_eq!(spot.held, 0);
    }

    #[test]
    fn the_swap_waits_for_the_rupee_tree_s_take() {
        let Some(romfs) = dev_dump() else { return };
        let new = swapped(&romfs.read(&logic(SWAP)).unwrap()).unwrap();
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

    /// The game reads the flag once, at the load: the tree stayed gold after
    /// its take until Link came back.
    #[test]
    fn the_swap_comes_at_the_take() {
        let Some(romfs) = dev_dump() else { return };
        let once = |module: &[u8]| {
            let g = ounce_formats::ainb::Graph::parse(module).unwrap();
            let once = (g.nodes.iter()).filter_map(|n| n.value(field::UPDATE_ONCE).cloned());
            once.collect::<Vec<_>>()
        };
        let game = romfs.read(&logic(SWAP)).unwrap();
        assert_eq!(once(&game), [Value::Bool(true)]);
        assert_eq!(once(&swapped(&game).unwrap()), [Value::Bool(false)]);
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
