//! Pushing and pulling blocks waits for the Power Bracelet too, as Ship
//! has it. Link's push graph asks his lift grade only of a heavy block
//! (Middle or High pushes it) and lets every other block move. The seed
//! has the others ask too, through a copy of the heavy block's switch:
//!
//! ```text
//! heavy block
//!   grade Middle or High: push    (vanilla)
//!   otherwise: no push
//! any other block
//!   grade -1: no push             (the copy)
//!   otherwise: push
//! ```
//!
//! Only the hook answers -1 (lifting shuffled, no Power Bracelet), so
//! with lifting unshuffled every block moves as before.

use anyhow::{Context, Result};
use ounce_formats::ModBuilder;
use ounce_formats::ainb::File;

use crate::known::{actor, field};

/// The grade the hook answers while Link can't lift.
const NO_GRADE: i32 = -1;

/// Every pack holding the push graph. Whichever loads first serves it.
const PACKS: [&crate::known::Name; 3] =
    [actor::PLAYER_BASE, actor::PLAYER_CHILD, actor::PLAYER_ADULT];

/// Writes each pack's push graph with the other blocks asking too.
pub(super) fn write(builder: &mut ModBuilder) -> Result<()> {
    builder.edit_param(&PACKS.map(|p| &**p), &graph(), gated)
}

/// The push graph's path in each pack.
fn graph() -> String {
    format!("AI/{}.ainb", field::PLAYER_ACTION_GRAB_PUSH_PULL_MODULE)
}

/// The push graph with a grade switch in front of every block but a
/// heavy one.
fn gated(graph: &[u8]) -> Result<Vec<u8>> {
    let vanilla = File::parse(graph)?;
    let lifter = field::QUERY_LIFTER_GET_LIFT_GRADE.get();
    let lifter = vanilla.find(lifter).context("no lift grade query")?;
    let heavy = (0..vanilla.node_count())
        .find(|&n| vanilla.queries(n).is_ok_and(|q| q.contains(&lifter)))
        .context("no switch on the lift grade")?;
    let kinds = (0..vanilla.node_count())
        .find(|&n| child_nodes(&vanilla, n).contains(&heavy))
        .context("no switch on the block's kind")?;
    let open = *child_nodes(&vanilla, kinds)
        .last()
        .context("no other kind")?;
    let shut = *child_nodes(&vanilla, heavy)
        .last()
        .context("no default grade")?;

    let mut f = vanilla.clone();
    let ours = f.copy_node(&vanilla, heavy)?;
    f.link(ours, "Input", lifter, field::LIFT_GRADE.get())?;
    let cases = child_nodes(&vanilla, heavy).len();
    for case in 0..cases - 1 {
        f.point_case(ours, case, shut, Some(NO_GRADE))?;
    }
    f.point_case(ours, cases - 1, open, None)?;
    f.repoint_child(kinds, open, ours)?;
    f.to_bytes()
}

/// The nodes `node`'s child plugs point at, in plug order.
fn child_nodes(f: &File, node: usize) -> Vec<usize> {
    (f.children(node).unwrap_or_default().into_iter())
        .map(|(_, to)| to as usize)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use ounce_formats::ainb::Graph;
    use ounce_formats::pack_file;
    use roead::sarc::Sarc;

    fn vanilla() -> Option<Vec<u8>> {
        let romfs = dev_dump()?;
        let data = romfs.read(&pack_file(actor::PLAYER_BASE.get())).unwrap();
        let sarc = Sarc::new(&data).unwrap();
        Some(sarc.get_data(&graph()).unwrap().to_vec())
    }

    /// The copy sits where the other blocks' push was, asks the grade, and
    /// sends -1 to the heavy block's refusal and the rest to the push.
    #[test]
    fn other_blocks_ask_the_grade() {
        let Some(graph) = vanilla() else {
            return;
        };
        let before = File::parse(&graph).unwrap();
        let after = File::parse(&gated(&graph).unwrap()).unwrap();
        let ours = before.node_count();
        assert_eq!(after.node_count(), ours + 1);

        let lifter = before
            .find(field::QUERY_LIFTER_GET_LIFT_GRADE.get())
            .unwrap();
        assert_eq!(after.queries(ours).unwrap(), [lifter]);
        let heavy = (0..ours)
            .find(|&n| before.queries(n).unwrap().contains(&lifter))
            .unwrap();
        let kinds = (0..ours)
            .find(|&n| child_nodes(&before, n).contains(&heavy))
            .unwrap();
        let (open, shut) = (
            *child_nodes(&before, kinds).last().unwrap(),
            *child_nodes(&before, heavy).last().unwrap(),
        );
        let heavy_links = (
            before.links(heavy).unwrap(),
            before.link_extras(heavy).unwrap(),
        );
        let our_links = (after.links(ours).unwrap(), after.link_extras(ours).unwrap());
        assert_eq!(our_links, heavy_links);
        let reads = |bytes: &[u8], n: usize| {
            let input = Graph::parse(bytes).unwrap().nodes[n].inputs.remove(0);
            (input.name, input.ty, input.sources)
        };
        assert_eq!(reads(&gated(&graph).unwrap(), ours), reads(&graph, heavy));
        assert_eq!(child_nodes(&after, kinds), [heavy, ours]);
        assert_eq!(child_nodes(&after, heavy), child_nodes(&before, heavy));

        let plugs = child_nodes(&after, ours);
        let extras = after.child_extras(ours).unwrap();
        let (default, cases) = plugs.split_last().unwrap();
        assert_eq!(*default, open);
        for (to, extra) in cases.iter().zip(&extras) {
            assert_eq!((*to, extra[1] as i32), (shut, NO_GRADE));
        }
    }
}
