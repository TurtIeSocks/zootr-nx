//! The two Stalfos that board the Shadow Temple's boat as it sails. The room
//! stops them once Bongo Bongo is beaten: it takes them away, and the two
//! areas that see the boat go by are gone. A marked one still boards until
//! its item is taken, since Link may take the boat again. Its twin stops as
//! the game has it.

use std::collections::HashSet;

use anyhow::{Context, Result};
use oot_api::Check;
use ounce_formats::ainb::{File, Value};
use ounce_romfs::{ModBuilder, Romfs};

use crate::known::field;
use crate::picked::Holder;
use crate::pickups::nodes;

const BOARDING: [Check; 2] = [
    Check::ShadowTempleB4BoatStalfos1,
    Check::ShadowTempleB4BoatStalfos2,
];

/// Has each marked one of `holders` leave with the boat, never with the boss.
/// After the twins took their nodes, which copy the room's own.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder, holders: &[Holder]) -> Result<()> {
    let boards = |h: &&Holder| BOARDING.iter().any(|c| c.hash() == h.hash);
    let marked: HashSet<u64> = holders.iter().filter(boards).map(|h| h.hash).collect();
    if marked.is_empty() {
        return Ok(());
    }
    for (graph, node) in nodes::creators(romfs, &marked)?.into_values().flatten() {
        let rel = crate::gates::path(&graph);
        let mut f = File::parse(&builder.read(&rel)?)?;
        boarding(&mut f, node).with_context(|| format!("{rel} node {node}"))?;
        builder.write(&rel, &f.to_bytes()?)?;
    }
    Ok(())
}

/// Has the Stalfos of `node` leave only once the boat has stopped a while,
/// and the boat seen going by after the boss too.
fn boarding(f: &mut File, node: usize) -> Result<()> {
    let g = f.graph()?;
    let delete = field::LOGIC_DELETE.get();
    let source = |n: usize| g.nodes[n].input(delete).and_then(|i| i.sources.first());
    let leaves = source(node).context("nothing takes it away")?;
    let either = g.nodes[leaves.node].input(field::BOOL_MULTI.get());
    let mut either = either.context("no OR takes it away")?.sources.iter();
    let stopped = either
        .find(|l| l.output == field::FINISH_COUNT.get())
        .context("no timer takes it away")?;
    f.swap_source(
        node,
        delete,
        (leaves.node, &leaves.output),
        (stopped.node, &stopped.output),
    )?;
    let sees = |n: usize| {
        let node = &g.nodes[n];
        node.name == field::ACTOR_LOGIC_AREA_ACTOR
            && node.str(field::ADD_LAYER) == Some("Object")
            && source(n).is_some()
    };
    for area in (0..g.nodes.len()).filter(|&n| sees(n)) {
        f.unlink(area, delete, &Value::Bool(false))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::holders;
    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn a_marked_stalfos_boards_after_the_boss_too() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-boat");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut picked = holders(&romfs);
        picked.retain(|h| BOARDING.iter().any(|c| c.hash() == h.hash));
        assert_eq!(picked.len(), 2);
        let marked = picked.iter().map(|h| h.hash).collect();
        let nodes = nodes::creators(&romfs, &marked).unwrap();
        let nodes: Vec<_> = nodes.into_values().flatten().collect();
        write(&romfs, &mut builder, &picked).unwrap();
        let rel = crate::gates::path(&nodes[0].0);
        let f = File::parse(&builder.read(&rel).unwrap()).unwrap();
        ounce_formats::ainb::check(&f.to_bytes().unwrap()).unwrap();
        let g = f.graph().unwrap();
        let leaves = |n: usize| {
            let input = g.nodes[n].input(field::LOGIC_DELETE.get()).unwrap();
            input.sources.iter().map(|l| &l.output).collect::<Vec<_>>()
        };
        for (_, node) in &nodes {
            assert_eq!(leaves(*node), [field::FINISH_COUNT.get()]);
        }
        let areas = (0..g.nodes.len()).filter(|&n| {
            let node = &g.nodes[n];
            node.name == field::ACTOR_LOGIC_AREA_ACTOR
                && node.str(field::ADD_LAYER) == Some("Object")
        });
        assert!(areas.map(leaves).all(|from| from.is_empty()));
        // The area that has Link join the battle still goes with the boss.
        assert_eq!(leaves(44), ["True"]);
    }
}
