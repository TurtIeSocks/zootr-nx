//! The doors that would keep a Link inside for good. Until King Dodongo is
//! beaten the Bombchu Shop's door answers nobody, from either side, and
//! until Talon is back from the castle nor does his. The game never has Link
//! in there before that, but a shuffled door can. So with the rooms shuffled
//! each answers him from inside, and stays shut from outside until then.

use anyhow::{Context, Result};
use ounce_formats::ModBuilder;
use ounce_formats::ainb::{File, Graph};

use crate::graphs::logic;
use crate::known::{Name, field};

/// Each map's graph that quiets a door, and the door's own graph it runs.
const QUIET: [(&Name, &Name); 2] = [
    (
        field::MARKET_CHILD_PREFAB_0C76,
        field::OBJ_DOOR_SHOP_BOMB_CHU_26FC,
    ),
    (
        field::LON_LON_RANCH_CHILD_NO_TERRAIN_PREFAB_72FC,
        field::RESTRICTED_DOOR_SINGLE_MINIGAME_LON_LON_RANCH_727F,
    ),
];

/// Has each answer Link from inside.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    for (graph, door) in QUIET {
        let rel = logic(graph);
        let let_out = answers(&builder.read(&rel)?, door).with_context(|| rel.clone())?;
        builder.write(&rel, &let_out)?;
    }
    Ok(())
}

/// `graph` with its `door` answering whenever it opens from inside, and
/// asking from outside for what it waited on.
fn answers(graph: &[u8], door: &Name) -> Result<Vec<u8>> {
    let g = Graph::parse(graph)?;
    let class = |name: &str| g.nodes.iter().position(|n| n.name.starts_with(name));
    let at = class(door.get()).context("no such door")?;
    let reads = |input: &str| {
        let input = g.nodes[at].input(input)?;
        input.sources.first().map(|s| (s.node, s.output.as_str()))
    };
    let waits = reads(field::ENABLE_DO.get()).context("a door that always answers")?;
    let mut f = File::parse(graph)?;
    // The shop's asks for it already, and Talon's leaves it to the answer.
    if reads(field::ENABLE_OPEN.get()).is_none() {
        f.link(at, field::ENABLE_OPEN, waits.0, waits.1)?;
    }
    // Talon's opens from inside but for his game. The shop's always does:
    // its day or night is true at every hour.
    let opens = match reads(field::ENABLE_OPEN_INDOOR.get()) {
        Some(asks) => asks,
        None => (
            class(field::OPERATE_OR.get()).context("no day or night")?,
            field::TRUE.get(),
        ),
    };
    f.swap_source(at, field::ENABLE_DO, waits, opens)?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What feeds the `input` of `graph`'s `door`: a class and its output.
    fn feeds(graph: &[u8], door: &Name, input: &Name) -> Vec<(String, String)> {
        let g = Graph::parse(graph).unwrap();
        let door = (g.nodes.iter()).find(|n| n.name.starts_with(door.get()));
        let sources = &door.unwrap().input(input.get()).unwrap().sources;
        (sources.iter())
            .map(|s| (g.nodes[s.node].name.clone(), s.output.clone()))
            .collect()
    }

    #[test]
    fn a_quiet_door_answers_from_inside_and_waits_outside() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (graph, door) in QUIET {
            let was = romfs.read(&logic(graph)).unwrap();
            let now = answers(&was, door).unwrap();
            let [before, after] = [&was, &now].map(|g| |input: &Name| feeds(g, door, input));
            let waited = before(field::ENABLE_DO);
            assert_ne!(after(field::ENABLE_DO), waited, "it still waits");
            assert_eq!(
                after(field::ENABLE_OPEN_INDOOR),
                before(field::ENABLE_OPEN_INDOOR)
            );
            let outside = match before(field::ENABLE_OPEN) {
                own if own.is_empty() => waited,
                own => own,
            };
            assert_eq!(after(field::ENABLE_OPEN), outside, "from outside");
        }
    }
}
