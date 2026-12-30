//! The Skullwalltula of Hyrule Field's marsh grotto, as an adult. Beating the
//! one a child meets there takes it away for good, before Link could have its
//! item. A marked one stays until its item is taken. Its twin goes as the
//! game has it.

use anyhow::Result;
use oot_api::Check;
use ounce_formats::ainb::Value;
use ounce_romfs::{ModBuilder, Romfs};

use crate::known::field;
use crate::picked::Holder;

const GROWN: Check = Check::HFMarshGrottoAdultSkullwalltula;

/// Has the marked one of `holders` stay, if it's there.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder, holders: &[Holder]) -> Result<()> {
    super::edit_marked(romfs, builder, holders, &[GROWN], |f, node| {
        f.unlink(node, field::LOGIC_DELETE.get(), &Value::Bool(false))
    })
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::File;

    use super::super::tests::holders;
    use super::*;
    use crate::game::dev_dump;
    use crate::pickups::nodes;

    #[test]
    fn the_childs_kill_leaves_the_marked_one() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-marsh-grotto");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let node = nodes::creators(&romfs, &[GROWN.hash()].into()).unwrap();
        let (graph, node) = node.into_values().flatten().next().unwrap();
        let rel = crate::gates::path(&graph);
        let gone = |builder: &ModBuilder| {
            let f = File::parse(&builder.read(&rel).unwrap()).unwrap();
            let g = f.graph().unwrap();
            let delete = g.nodes[node].input(field::LOGIC_DELETE.get()).unwrap();
            !delete.sources.is_empty()
        };
        assert!(gone(&builder));
        write(&romfs, &mut builder, &holders(&romfs)).unwrap();
        assert!(!gone(&builder));
    }
}
