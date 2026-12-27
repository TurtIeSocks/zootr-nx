//! A loose Fairy hovers over the ground it finds under it. One a tree let
//! go looks 5 m down from where it came out, and finding none it hovers
//! there instead. A tree lets its drop go 6 m up, so a Fairy from one stayed
//! 7 m up, out of Link's reach, until it went (played 2026-12-27). While a
//! holder that hangs high is dealt, it looks [`DOWN`].
//!
//! ```text
//! ground = what's under the Fairy's home, looking 5 m down   <- now 15 m
//! if there's none: ground = the Fairy's home
//! ```
//!
//! The graph's 7 m look, for what the game calls created by a drop, isn't
//! the one: made longer, it changed nothing (played 2026-12-27).

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Graph, Value};
use roead::sarc::Sarc;

use crate::flows::single;
use crate::known::field;

/// How far down the game has a loose Fairy look, in metres.
const VANILLA: f32 = -5.0;
/// How far it looks here: past the highest tree or hive and its toss.
const DOWN: f32 = -15.0;
/// The input that says how far.
const BY: &str = "InputB";

/// The path in the shared AI pack of the graph a loose Fairy flies by.
pub fn graph() -> String {
    format!(
        "AI/{}.actionseq.root.ainb",
        field::OBJ_FAIRY_ROAM_FREE_MOVE.get()
    )
}

/// The pack's Fairy graph, looking [`DOWN`] for its ground.
pub fn grounded(pack: &Sarc) -> Result<Vec<u8>> {
    let mut f = File::parse(pack.get_data(&graph()).context("no Fairy graph")?)?;
    let look = look(&f.graph()?, VANILLA)?;
    f.set_value(look, BY, Value::Vec3([0.0, DOWN, 0.0]))?;
    f.to_bytes()
}

/// The node that says where a look `down` ends.
fn look(g: &Graph, down: f32) -> Result<usize> {
    let class = field::QUERY_MATH_ADD_VECTOR3F.get();
    let by = Value::Vec3([0.0, down, 0.0]);
    let looks = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.name == class && n.value(BY) == Some(&by))
        .map(|(i, _)| i);
    single(looks, "looks down from a loose Fairy")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::GLOBAL_AI;
    use ounce_formats::ainb::check;

    #[test]
    fn a_loose_fairy_looks_further_down_and_nothing_else_changes() {
        let Some(romfs) = dev_dump() else { return };
        let data = romfs.read(GLOBAL_AI).unwrap();
        let pack = Sarc::new(&data).unwrap();
        let vanilla = Graph::parse(pack.get_data(&graph()).unwrap()).unwrap();
        let bytes = grounded(&pack).unwrap();
        check(&bytes).unwrap();
        let new = Graph::parse(&bytes).unwrap();
        let changed: Vec<usize> = (vanilla.nodes.iter().zip(&new.nodes).enumerate())
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(changed, [look(&vanilla, VANILLA).unwrap()]);
        assert_eq!(changed, [look(&new, DOWN).unwrap()]);
        assert_eq!(vanilla.nodes.len(), new.nodes.len());
    }
}
