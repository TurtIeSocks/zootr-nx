//! The child's running man, in Hyrule Field from the start in a randomizer.
//!
//! The game brings him out once Link has the three Spiritual Stones, and
//! takes him away again from Zelda's escape until the Door of Time opens.
//! He buys the Bunny Hood, the sale that has the mask shop lend the Mask of
//! Truth. A stone can sit behind that mask in a randomizer, and then neither
//! could be reached.

use anyhow::Result;
use ounce_formats::{ModBuilder, Romfs};

use crate::graphs::{logic, npc_made};
use crate::known::{field, map};

/// Writes the field's group with him standing always.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let module = logic(map::HYRULE_FIELD_CHILD_PREFAB_592D);
    let there = npc_made(
        &romfs.read(&module)?,
        field::NPC_HYLIA_RUNNING_MAN_CHILD_784C,
    )?;
    builder.write(&module, &there)
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, Value};

    use super::*;
    use crate::graphs::node;

    #[test]
    fn he_waits_on_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = romfs
            .read(&logic(map::HYRULE_FIELD_CHILD_PREFAB_592D))
            .unwrap();
        // What he's made and removed on: a link, or the value it reads.
        let gates = |module: &[u8]| {
            let g = Graph::parse(module).unwrap();
            let class = (field::ACTOR_LOGIC_NPC, field::INSTANCE_NAME);
            let him = node(&g, class, field::NPC_HYLIA_RUNNING_MAN_CHILD_784C).unwrap();
            [field::LOGIC_CREATE, field::LOGIC_DELETE].map(|name| {
                let input = g.nodes[him].inputs.iter().find(|i| i.name == name.get());
                let input = input.unwrap();
                (input.sources.len(), input.value == Value::Bool(true))
            })
        };
        assert!(gates(&vanilla).iter().all(|(links, _)| *links == 1));
        let there = npc_made(&vanilla, field::NPC_HYLIA_RUNNING_MAN_CHILD_784C).unwrap();
        assert_eq!(gates(&there), [(0, true), (0, false)]);
    }
}
