//! Jabu-Jabu's fountain group: in a randomizer his mouth's door made from
//! the start, and under the Jabu-Jabu open preset his mouth opening as Link
//! swims up.
//!
//! The door is what starts the arrival from his belly: a map change starts
//! its boot event from the actor named after its arrival point, and only
//! the door bears that name (the arrival point alone starts nothing, live
//! 2026-12-01). The group made the door only once his mouth had opened, so
//! any way out of his belly before the fish (a decoupled exit, a teleport)
//! hung on a black screen. Made always, it still takes Link in only once
//! the mouth opens: its area sits behind the air wall that stands while
//! the mouth is shut.
//!
//! The group makes the two areas that open and keep open his mouth only
//! once the Water quest is past `Step08`, which the first arrival in his
//! belly moves it to. So without the fish he stayed shut until Link had
//! been inside once.
//!
//! The adult copy (Adult Jabu-Jabu) runs a group of its own, [`ADULT`],
//! that keeps the door waiting on the mouth. The copies' collision is baked
//! into the child map's physics, so the mouth's air wall stops nothing in
//! the adult map, and a door made always took adult Link through a shut
//! mouth (2026-12-12). Leaving his belly as adult before the mouth opens
//! hangs, as the child's did: logic takes adult in only once it's open.

use anyhow::{Result, ensure};
use ounce_formats::ainb::{File, Graph, Value};
use ounce_formats::{ModBuilder, Romfs};

use crate::graphs::{entrance_sets_made, logic};
use crate::known::{field, map};
use crate::presets;
use crate::settings::{AdultJabu, NewGame};

/// The adult copy's group, named as a module path names it.
pub const ADULT: &str = "ZootrAdultJabuMouth";

/// Writes a randomizer's fountain group with its door made from the start,
/// and with the Jabu-Jabu open preset its mouth areas too. With Adult
/// Jabu-Jabu on, writes [`ADULT`] as well: the vanilla group, its mouth
/// areas made too under the preset.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, new_game: &NewGame) -> Result<()> {
    let open = new_game.on.contains(presets::JABU_OPEN);
    let module = logic(map::ZORA_FOUNTAIN_CHILD_PREFAB_41C4);
    let vanilla = romfs.read(&module)?;
    if new_game.randomized {
        let door = door_made(&vanilla)?;
        builder.write(&module, &if open { opened(&door)? } else { door })?;
    }
    if new_game.adult_jabu == AdultJabu::Off {
        return Ok(());
    }
    let own = if open { opened(&vanilla)? } else { vanilla };
    builder.add(&format!("Logic/{ADULT}.logic.module.ainb"), &own, &module)
}

/// A group's module path `path` pointed at [`ADULT`] when it names the
/// fountain group.
pub fn to_adult(path: &str) -> Option<String> {
    let name = format!("{}.logic.module.ain", map::ZORA_FOUNTAIN_CHILD_PREFAB_41C4);
    let dir = path.strip_suffix(&name)?;
    Some(format!("{dir}{ADULT}.logic.module.ain"))
}

/// `module` with his mouth's dungeon entrance (the door and its area) made
/// always, not only while `JabJabOpenedMouth` is on.
fn door_made(module: &[u8]) -> Result<Vec<u8>> {
    entrance_sets_made(
        module,
        &[(field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_EAE9, true)],
    )
}

/// `module` with every area whose making waits on something made always.
/// The group's third area, the fish's drop, is made always already.
fn opened(module: &[u8]) -> Result<Vec<u8>> {
    let g = Graph::parse(module)?;
    let create = field::LOGIC_CREATE.get();
    let waiting: Vec<usize> = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.name == field::ACTOR_LOGIC_AREA_ACTOR.get())
        .filter(|(_, n)| (n.inputs.iter()).any(|i| i.name == create && !i.sources.is_empty()))
        .map(|(i, _)| i)
        .collect();
    ensure!(
        waiting.len() == 2,
        "Jabu's group has {} waiting areas, not his mouth's two",
        waiting.len()
    );
    let mut f = File::parse(module)?;
    for node in waiting {
        f.unlink(node, create, &Value::Bool(true))?;
    }
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_door_stands_before_the_mouth_opens() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let module = logic(map::ZORA_FOUNTAIN_CHILD_PREFAB_41C4);
        let new = door_made(&romfs.read(&module).unwrap()).unwrap();
        let g = Graph::parse(&new).unwrap();
        let gates = [
            field::PREFAB_ALL_CREATE.get(),
            field::PREFAB_ALL_DELETE.get(),
        ];
        let linked = (g.nodes.iter().flat_map(|n| &n.inputs))
            .filter(|i| gates.contains(&&*i.name) && !i.sources.is_empty())
            .count();
        assert_eq!(linked, 0, "the door's prefab still waits on the mouth");
    }

    #[test]
    fn the_adult_copy_runs_its_own_group() {
        needs_names!();
        let child = format!(
            "Logic/Module/X/{}.logic.module.ain",
            map::ZORA_FOUNTAIN_CHILD_PREFAB_41C4
        );
        let adult = to_adult(&child).unwrap();
        assert_eq!(adult, format!("Logic/Module/X/{ADULT}.logic.module.ain"));
        assert_eq!(
            crate::gates::graph_name(&adult),
            format!("{ADULT}.logic.module")
        );
        assert_eq!(to_adult("Logic/Module/X/Other.logic.module.ain"), None);
    }

    #[test]
    fn both_mouth_areas_stand_from_the_start() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let module = logic(map::ZORA_FOUNTAIN_CHILD_PREFAB_41C4);
        let new = opened(&romfs.read(&module).unwrap()).unwrap();
        let g = Graph::parse(&new).unwrap();
        let create = field::LOGIC_CREATE.get();
        let areas: Vec<_> = (g.nodes.iter())
            .filter(|n| n.name == field::ACTOR_LOGIC_AREA_ACTOR.get())
            .collect();
        assert_eq!(areas.len(), 3);
        for area in areas {
            let input = area.inputs.iter().find(|i| i.name == create).unwrap();
            assert!(input.sources.is_empty(), "an area still waits to be made");
        }
    }
}
