//! Where a marked enemy's item lands. The game drops an enemy's at its body,
//! wherever that was: over a pit, or up on a ledge. A marked one's goes to
//! the nearest floor Link walks, in the graphs that say where a drop falls.
//! Every other enemy's stays as the game has it.
//!
//! ```text
//! floor = the nav mesh nearest the body
//! place = the body
//! if there is one, place = floor
//! if the enemy's name starts with PREFIX, drop at place, else at the body
//! ```
//!
//! An enemy with no such graph drops where it stood.

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Value};
use roead::sarc::Sarc;

use super::shared;
use crate::known::field;
use crate::marks::foes::PREFIX;

/// Too short for a name of the dump's.
const POS: &str = "Pos";
/// How far under the body a floor is looked for, in metres: past the tallest
/// room.
const DOWN: f32 = 100.0;
/// How far to the side, in metres: past the widest pit.
const AROUND: f32 = 30.0;

/// The graphs of the shared pack a marked enemy's death runs: nearly every
/// enemy's, and the Beamos's, the Keese's and the Guay's own.
pub fn graphs() -> [String; 4] {
    [
        field::ENEMY_COMMON_COMMON_RAGDOLLDIE_MODULE,
        field::ENEMY_BEAMOS_ROOT,
        field::KEESE_ACTION_INTERRUPTDIE_MODULE,
        field::GUAY_ACTION_INTERRUPTDIE_MODULE,
    ]
    .map(|graph| format!("AI/{graph}.ainb"))
}

/// The pack's `graph` with a marked enemy's item landing on the floor.
pub fn landed(pack: &Sarc, graph: &str) -> Result<Vec<u8>> {
    let data = pack
        .get_data(graph)
        .with_context(|| format!("no {graph}"))?;
    let mut f = File::parse(data)?;
    let (pos, vector, yes) = (POS, field::VECTOR.get(), field::BOOL.get());
    let drop = (f.find(field::ONE_SHOT_DROP_SET_FORCE_DROP_POS.get()))
        .with_context(|| format!("{graph} drops nothing"))?;
    let body = {
        let graph = f.graph()?;
        let from = &graph.nodes[drop].input(pos).context("a drop nowhere")?;
        ensure!(from.sources.len() == 1, "a drop with no one place");
        (from.sources[0].node, from.sources[0].output.clone())
    };
    f.unlink(drop, pos, &Value::Vec3([0.0; 3]))?;
    let class = field::QUERY_GET_NAV_MESH_POS_BY_TARGET_POS;
    let floor = shared::copy(pack, &mut f, class.get())?;
    f.link(floor, field::TARGET_POS.get(), body.0, &body.1)?;
    f.set_input(floor, field::RAY_DISTANCE.get(), &Value::Float(DOWN))?;
    f.set_input(floor, field::SEARCH_RADIUS.get(), &Value::Float(AROUND))?;
    let (marked, _) = shared::starts_with(pack, &mut f, PREFIX)?;

    let mut pick = |by: (usize, &str), on: (usize, &str)| -> Result<usize> {
        let class = field::QUERY_SELECT_VECTOR3F_BY_BOOL;
        let pick = shared::copy(pack, &mut f, class.get())?;
        f.link(pick, yes, by.0, by.1)?;
        f.link(pick, "A", on.0, on.1)?;
        f.link(pick, "B", body.0, &body.1)?;
        Ok(pick)
    };
    let place = pick((floor, field::IS_FOUND.get()), (floor, pos))?;
    let place = pick((marked, "Result"), (place, vector))?;
    f.link(drop, pos, place, vector)?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, check};

    use super::*;
    use crate::game::dev_dump;
    use crate::known::GLOBAL_AI;

    #[test]
    fn only_a_marked_enemys_item_lands_on_the_floor() {
        let Some(romfs) = dev_dump() else { return };
        let data = romfs.read(GLOBAL_AI).unwrap();
        let pack = Sarc::new(&data).unwrap();
        for graph in graphs() {
            let vanilla = Graph::parse(pack.get_data(&graph).unwrap()).unwrap();
            let bytes = landed(&pack, &graph).unwrap();
            check(&bytes).unwrap();
            let g = Graph::parse(&bytes).unwrap();
            let from = |n: usize, input: &str| {
                let s = &g.nodes[n].input(input).unwrap().sources;
                assert_eq!(s.len(), 1, "{graph}: {input}");
                (s[0].node, s[0].output.clone())
            };
            let class = |n: usize| g.nodes[n].name.as_str();
            let is_drop = |n: &ounce_formats::ainb::Node| {
                n.name == field::ONE_SHOT_DROP_SET_FORCE_DROP_POS.get()
            };
            let drops = vanilla.nodes.iter().filter(|n| is_drop(n)).count();
            assert_eq!(drops, 1, "{graph}");
            let drop = vanilla.nodes.iter().position(is_drop).unwrap();
            let was = &vanilla.nodes[drop].input(POS).unwrap().sources[0];
            let body = (was.node, was.output.clone());

            let (by_name, _) = from(drop, POS);
            assert_eq!(from(by_name, "B"), body);
            let (starts, _) = from(by_name, field::BOOL.get());
            assert_eq!(class(starts), field::QUERY_GENERIC_STRING_STARTS_WITH.get());
            assert_eq!(g.nodes[starts].str("Token"), Some(PREFIX));
            let (by_floor, _) = from(by_name, "A");
            assert_eq!(from(by_floor, "B"), body);
            let floor = from(by_floor, "A").0;
            assert_eq!(from(by_floor, field::BOOL.get()).0, floor);
            assert_eq!(
                class(floor),
                field::QUERY_GET_NAV_MESH_POS_BY_TARGET_POS.get()
            );
            assert_eq!(from(floor, field::TARGET_POS.get()), body);
        }
    }
}
