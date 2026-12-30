//! The eight Tektites of the drained Lake Hylia. The game swaps them for eight
//! others once Morpha is beaten, before Link could have their items. A marked
//! one stays until its item is taken, on the water of a full lake too.

use anyhow::Result;
use oot_api::Check;
use ounce_formats::ainb::Value;
use ounce_romfs::{ModBuilder, Romfs};

use crate::known::field;
use crate::picked::Holder;

const DRAINED: [Check; 8] = [
    Check::LHAdultBlueTektite2,
    Check::LHAdultBlueTektite4,
    Check::LHAdultBlueTektite5,
    Check::LHAdultBlueTektite6,
    Check::LHAdultBlueTektite8,
    Check::LHAdultBlueTektite10,
    Check::LHAdultBlueTektite11,
    Check::LHAdultBlueTektite12,
];

/// Has the marked ones of `holders` stand whatever became of Morpha.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder, holders: &[Holder]) -> Result<()> {
    super::edit_marked(romfs, builder, holders, &DRAINED, |f, node| {
        f.unlink(node, field::LOGIC_CREATE.get(), &Value::Bool(true))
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
    fn a_full_lake_keeps_the_marked_ones() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-lake");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut picked = holders(&romfs);
        picked.retain(|h| DRAINED.iter().any(|c| c.hash() == h.hash));
        assert_eq!(picked.len(), DRAINED.len());
        let marked = picked.iter().map(|h| h.hash).collect();
        let nodes = nodes::creators(&romfs, &marked).unwrap();
        let nodes: Vec<_> = nodes.into_values().flatten().collect();
        assert_eq!(nodes.len(), DRAINED.len());
        let rel = crate::gates::path(&nodes[0].0);
        // How many the lake makes come or go.
        let ruled = |builder: &ModBuilder, input| {
            let f = File::parse(&builder.read(&rel).unwrap()).unwrap();
            let g = f.graph().unwrap();
            let ruled = |n: usize| {
                let input = g.nodes[n].input(input);
                input.is_some_and(|i| !i.sources.is_empty())
            };
            nodes.iter().filter(|(_, n)| ruled(*n)).count()
        };
        let (comes, goes) = (field::LOGIC_CREATE.get(), field::LOGIC_DELETE.get());
        assert_eq!((ruled(&builder, comes), ruled(&builder, goes)), (8, 0));
        write(&romfs, &mut builder, &picked).unwrap();
        assert_eq!((ruled(&builder, comes), ruled(&builder, goes)), (0, 0));
    }
}
