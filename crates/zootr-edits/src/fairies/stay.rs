//! Fairies stay until Link takes them. Every loose fairy runs one brain, in
//! the shared AI pack, and it has two reasons to fly off for good: another
//! fairy was caught, or 30 seconds went by since it first saw Link. A
//! fountain emptied on the first take, and on its own soon after, so Link
//! had to leave and come back for each of its eight. With fairies checks,
//! neither happens. A taken fairy still goes, by its own graph.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};

use crate::known::{field, item};

/// What a selector chooses by.
const INPUT: &str = "Input";

/// The brain's path in the shared AI pack.
pub(crate) fn graph() -> String {
    format!("AI/{}.brain.root.ainb", item::OBJ_FAIRY.get())
}

/// The brain `vanilla`, never told another fairy was caught, nor to start
/// its clock on seeing Link.
pub(crate) fn calm(vanilla: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(vanilla)?;
    let caught = f
        .find(field::QUERY_IS_OTHER_FAIRY_CAPTURED.get())
        .context("the fairy's brain asks after no other")?;
    let flees = (0..f.node_count())
        .find(|&n| f.queries(n).is_ok_and(|asked| asked.contains(&caught)))
        .context("nothing reads whether another fairy was caught")?;
    f.unlink(flees, INPUT, &Value::Bool(false))?;
    let clock = f
        .find(field::EXECUTE_BLACKBOARD_SET_BOOL.get())
        .context("the fairy's brain starts no clock")?;
    f.set_input(clock, field::BOOL.get(), &Value::Bool(false))?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, check};
    use roead::sarc::Sarc;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::GLOBAL_AI;

    #[test]
    fn no_fairy_flees_from_a_catch_or_the_clock() {
        let Some(romfs) = dev_dump() else { return };
        let data = romfs.read(GLOBAL_AI).unwrap();
        let pack = Sarc::new(&data).unwrap();
        let old = pack.get_data(&graph()).unwrap();
        let new = calm(old).unwrap();
        check(&new).unwrap();
        let asks = |data: &[u8]| {
            let g = Graph::parse(data).unwrap();
            let caught = (g.nodes.iter())
                .position(|n| n.name == field::QUERY_IS_OTHER_FAIRY_CAPTURED.get())
                .unwrap();
            let asks = |n: &ounce_formats::ainb::Node| {
                (n.inputs.iter()).any(|i| i.sources.iter().any(|l| l.node == caught))
            };
            let clock = field::EXECUTE_BLACKBOARD_SET_BOOL.get();
            let clocks: Vec<Value> = (g.nodes.iter())
                .filter(|n| n.name == clock)
                .map(|n| n.input(field::BOOL.get()).unwrap().value.clone())
                .collect();
            let readers = g.nodes.iter().filter(|n| asks(n)).count();
            (g.nodes.len(), readers, clocks)
        };
        let (nodes, readers, clocks) = asks(old);
        assert_eq!((readers, clocks), (1, vec![Value::Bool(true)]));
        assert_eq!(asks(&new), (nodes, 0, vec![Value::Bool(false)]));
    }
}
