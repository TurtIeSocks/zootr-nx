//! The ways to each boss a dungeon opens as it's played, open from the
//! start (the `dungeon-shortcuts` preset).
//!
//! Most stand on a flag the game reads as the room loads: a pushed block at
//! its answer spot, a lit switch, a blown eye, a lowered platform. Three
//! places keep no flag, so their level graphs change instead: the Deku
//! Tree's webs, the cracked floor over King Dodongo and the Forest Temple's
//! elevator, which waits on the four Poes.

use anyhow::Result;
use ounce_formats::ainb::{File, Graph, Value};
use ounce_romfs::ModBuilder;

use crate::graphs::{logic, node, nodes_made};
use crate::known::{FlagName, MapName, Name, field, flag, map};
use crate::presets::all;

/// What each dungeon keeps once its way is open.
const FLAGS: [&FlagName; 22] = [
    // The basement's block in the water. The lobby counts as solved too, or
    // its missing web plays the jingle.
    flag::INSIDE_THE_DEKU_TREE_ROOM_A_CLEARED,
    flag::INSIDE_THE_DEKU_TREE_ROOM_E_CLEARED,
    // The great skull's eyes, blown, and Navi past her hint at the floor.
    flag::DODONGO_CAVERN_BLASTED_LEFT_EYE,
    flag::DODONGO_CAVERN_BLASTED_RIGHT_EYE,
    flag::DODONGO_CAVERN_NAVI_HELP_21_00,
    // The basement's walls, turned to the boss, and the elevator Meg's scene
    // takes away, gone.
    flag::FOREST_TEMPLE_ROOM17_SWITCH_ON_01,
    flag::FOREST_TEMPLE_ROOM17_SWITCH_ON_02,
    flag::FOREST_TEMPLE_ELEVATOR_BEFORE_DM0010,
    // Set once the pillar before the boss door has fallen, beside
    // [`PILLAR`].
    flag::FIRE_TEMPLE_DROP_PILLAR_03,
    // The truth spinner turned, and the pillar by the boss door, fallen.
    flag::SHADOW_TEMPLE_LEVEL_ROOM_01_CLEAR_A,
    flag::SHADOW_TEMPLE_ROOM_01_GIMMICK_CLEAR,
    flag::SHADOW_TEMPLE_ROOM_B3FB4FJ_TOWER_BREAK_GROUP01,
    flag::SHADOW_TEMPLE_ROOM_B3FB4FJ_TOWER_BREAK_GROUP02,
    flag::SHADOW_TEMPLE_ROOM_B3FB4FJ_IS_TOWER_BREAK,
    flag::SHADOW_TEMPLE_LEVEL_ROOM_17_STATUE_BROKEN,
    // The statue's face broken, the platform before it down, and the way to
    // it from the lobby: its silver blocks pushed and its door unlocked.
    flag::SPIRIT_TEMPLE_ROOM08_UNLOCKED_04,
    flag::SPIRIT_TEMPLE_ROOM08_UNLOCKED_06,
    flag::SPIRIT_TEMPLE_ROOM31_LIFT_ON,
    flag::SPIRIT_TEMPLE_ROOM08_UNLOCKED_01,
    flag::SPIRIT_TEMPLE_ROOM01_MOVABLE_BOX_FIT,
    flag::SPIRIT_TEMPLE_ROOM20_MOVABLE_BOX_FIT_01,
    flag::SPIRIT_TEMPLE_ROOM20_MOVABLE_BOX_FIT_02,
];

/// The Fire Temple's pillar before the boss door, fallen: a flag its graph
/// makes for itself, so it has no name to go by.
const PILLAR: &str = "#a82cc7a2";

/// The new game's flags.
pub fn flags() -> Vec<String> {
    let mut on = all(FLAGS, "true");
    on.push(format!("{PILLAR}=true"));
    // The block at the boat: its first stop clears the lift, its second is
    // the foot of the dock.
    on.push(format!(
        "{}=2",
        flag::SHADOW_TEMPLE_LEVEL_ROOM_17_BROCK_MOVE_SAVE
    ));
    on
}

/// A graph's nodes of one class: each by its instance name, and whether its
/// actor is made.
struct Made {
    graph: &'static MapName,
    class: &'static Name,
    nodes: &'static [(&'static Name, bool)],
}

const MADE: [Made; 6] = [
    Made {
        graph: map::INSIDE_THE_DEKU_TREE_LEVEL_ROOM_A_PREFAB_66A2,
        class: field::ACTOR_LOGIC_SPIDERWEB,
        nodes: &[(field::OBJ_INSIDE_THE_DEKU_TREE_SPIDER_WEB_A_01_EAF1, false)],
    },
    Made {
        graph: map::INSIDE_THE_DEKU_TREE_LEVEL_ROOM_E_PREFAB_E259,
        class: field::ACTOR_LOGIC_SPIDERWEB,
        nodes: &[(field::OBJ_INSIDE_THE_DEKU_TREE_SPIDER_WEB_A_01_6713, false)],
    },
    // The web over the passage to the basement's far side.
    Made {
        graph: map::INSIDE_THE_DEKU_TREE_LEVEL_ROOM_E_PREFAB_E259,
        class: field::GIMMICK_SPIDERWEB_872D_LOGIC_MODULE,
        nodes: &[(field::GIMMICK_SPIDERWEB_872D_3E14, false)],
    },
    Made {
        graph: map::GIMMICK_DODONGO_CAVERN_CRACK_FLOOR_64AB,
        class: field::ACTOR_LOGIC_DEATH_PROC_COMPLETE,
        nodes: &[(field::OBJ_DODONGO_CAVE_CRACK_FLOOR_A_01_400A, false)],
    },
    // The elevator that runs, in place of the one that stands still. Meg
    // keeps her own wait on the other three Poes.
    Made {
        graph: map::FOREST_TEMPLE_LEVEL_ROOM_02_PREFAB_7182,
        class: field::ACTOR_LOGIC_ELEVATOR_LIFT_A_00,
        nodes: &[
            (field::OBJ_FOREST_TEMPLE_ELEVATOR_A_01_D8DB, true),
            (field::OBJ_FOREST_TEMPLE_ELEVATOR_A_01_3EB7, false),
        ],
    },
    Made {
        graph: map::FOREST_TEMPLE_LEVEL_ROOM_02_PREFAB_7182,
        class: field::ACTOR_LOGIC_AREA_ACTOR,
        nodes: &[(field::AREA_837B, true), (field::AREA_BCEE, true)],
    },
];

impl Made {
    /// `module` with these nodes' actors made or left out.
    fn write(&self, module: &[u8]) -> Result<Vec<u8>> {
        let inputs = match self.class == field::GIMMICK_SPIDERWEB_872D_LOGIC_MODULE {
            true => [field::PREFAB_ALL_CREATE, field::PREFAB_ALL_DELETE],
            false => [field::LOGIC_CREATE, field::LOGIC_DELETE],
        };
        nodes_made(module, self.class, inputs, self.nodes)
    }
}

/// The three graphs' dungeons with their ways open.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    for made in &MADE {
        let module = logic(made.graph);
        let open = made.write(&builder.read(&module)?)?;
        builder.write(&module, &open)?;
    }
    let module = logic(map::GIMMICK_DODONGO_CAVERN_CRACK_FLOOR_64AB);
    let smoking = without_rock(&builder.read(&module)?)?;
    builder.write(&module, &smoking)
}

/// The hole's smoke with no rock over it. It asks whether the rock died, and
/// one never made didn't.
fn without_rock(module: &[u8]) -> Result<Vec<u8>> {
    let smoke = (
        field::ACTOR_LOGIC_DODONGO_CAVE_BOSS_HOLE_EFFECT_LOCATOR,
        field::INSTANCE_NAME,
    );
    let g = Graph::parse(module)?;
    let at = node(
        &g,
        smoke,
        field::EFT_LOC_DODONGO_CAVE_21_FLOOR_A_01_SMOKE_00_B6B0,
    )?;
    let mut f = File::parse(module)?;
    f.unlink(at, field::EXIST_ROCK.get(), &Value::Bool(false))?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each node's create input reads a constant after, and every other node
    /// is as the game has it but for the rock's smoke.
    #[test]
    fn only_the_shortcuts_nodes_change_and_each_reads_a_constant() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for made in &MADE {
            let was = romfs.read(&logic(made.graph)).unwrap();
            let is = made.write(&was).unwrap();
            let (was, is) = (Graph::parse(&was).unwrap(), Graph::parse(&is).unwrap());
            let key = (made.class, field::INSTANCE_NAME);
            let ours: Vec<usize> = (made.nodes.iter())
                .map(|(name, _)| node(&is, key, name).unwrap())
                .collect();
            for (&at, (name, on)) in ours.iter().zip(made.nodes) {
                let inputs = &is.nodes[at].inputs;
                let set = |n: &Name| inputs.iter().find(|i| i.name == *n);
                let create = set(field::LOGIC_CREATE).or(set(field::PREFAB_ALL_CREATE));
                let create = create.unwrap();
                assert!(create.sources.is_empty(), "{name} reads a link");
                assert_eq!(create.value, Value::Bool(*on), "{name}");
            }
            for (i, (a, b)) in was.nodes.iter().zip(&is.nodes).enumerate() {
                let same = crate::graphs::node_line(i, a) == crate::graphs::node_line(i, b);
                assert!(same || ours.contains(&i), "node {i} of {}", made.graph);
            }
        }
    }

    #[test]
    fn king_dodongo_s_hole_smokes_with_no_rock_over_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let module = romfs.read(&logic(map::GIMMICK_DODONGO_CAVERN_CRACK_FLOOR_64AB));
        let g = Graph::parse(&without_rock(&module.unwrap()).unwrap()).unwrap();
        let rock = (g.nodes.iter().flat_map(|n| &n.inputs))
            .find(|i| i.name == *field::EXIST_ROCK)
            .unwrap();
        assert!(rock.sources.is_empty());
        assert_eq!(rock.value, Value::Bool(false));
    }
}
