//! The bridge to Volvagia's platform (boss entrances spec). His room takes
//! it away for good once his intro has played, until he's beaten: 11 m of
//! lava, past any jump (live, 2026-12-17). In the vanilla game nobody sees
//! that from the door. Behind a shuffled door a Link who warped out
//! mid-fight comes back to it, with no way over. So it goes once he has
//! stood on the platform since the room loaded, which his intro waits for
//! the first time too.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Graph, Node};
use ounce_formats::{ModBuilder, Romfs};

use crate::graphs::logic;
use crate::known::{field, map};

pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let fight = logic(map::ENEMY_DUNGEON_BOSS_VOLVAGIA_MAIN_E0CF);
    let parts = romfs.read(&logic(map::BIG_POE_SET))?;
    builder.write(&fight, &crossed_first(&romfs.read(&fight)?, &parts)?)
}

/// `fight` with the bridge's going held until its platform areas have had
/// Link. `parts` holds the nodes it asks with.
fn crossed_first(fight: &[u8], parts: &[u8]) -> Result<Vec<u8>> {
    let g = Graph::parse(fight)?;
    let order = (g.nodes.iter())
        .position(|n| n.str("Name") == Some(field::DELETE_PLATFORM.get()))
        .context("nothing takes Volvagia's bridge away")?;
    let reads = |n: &Node| {
        n.inputs
            .iter()
            .any(|i| i.sources.iter().any(|s| s.node == order))
    };
    let bridge = (g.nodes.iter().position(reads)).context("Volvagia's bridge never goes")?;
    let (mut f, parts) = (File::parse(fight)?, File::parse(parts)?);
    let find = |f: &File, name| f.find(name).with_context(|| format!("no {name}"));
    let stands = find(&f, field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO)?;
    let latch = field::OPERATE_OR_FIX_INPUT_TRUE_WITH_RESET_MODULE;

    let crossed = f.copy_node(&parts, find(&parts, latch)?)?;
    f.add_module(&format!("{latch}.ainb"), "Logic")?;
    f.link(crossed, "Bool", stands, field::IS_HIT)?;
    let goes = f.copy_node(&parts, find(&parts, field::OPERATE_AND)?)?;
    let delete = field::LOGIC_DELETE;
    f.link(goes, field::BOOL_MULTI, order, delete)?;
    f.add_source(goes, field::BOOL_MULTI, crossed, "True")?;
    f.swap_source(bridge, delete, (order, delete), (goes, "True"))?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bridge_waits_for_link_to_cross_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let read = |name| romfs.read(&logic(name)).unwrap();
        let fight = read(map::ENEMY_DUNGEON_BOSS_VOLVAGIA_MAIN_E0CF);
        let was = Graph::parse(&fight).unwrap();
        let now = Graph::parse(&crossed_first(&fight, &read(map::BIG_POE_SET)).unwrap()).unwrap();

        let delete = field::LOGIC_DELETE.get();
        let links = |g: &Graph, n: usize| -> Vec<String> {
            let inputs = g.nodes[n].inputs.iter();
            inputs.map(|i| format!("{:?}", i.sources)).collect()
        };
        let changed: Vec<usize> = (0..was.nodes.len())
            .filter(|&n| links(&was, n) != links(&now, n))
            .collect();
        let [bridge] = changed[..] else {
            panic!("{changed:?} changed, not the bridge alone")
        };
        let from = |n: usize, input: &str| -> Vec<(usize, &str)> {
            let input = now.nodes[n].input(input).unwrap();
            (input.sources.iter())
                .map(|s| (s.node, &*s.output))
                .collect()
        };
        let [(goes, "True")] = from(bridge, delete)[..] else {
            panic!("the bridge goes by {:?}", from(bridge, delete))
        };
        let order = was.nodes[bridge].input(delete).unwrap().sources[0].node;
        let (crossed, stands) = (was.nodes.len(), from(was.nodes.len(), "Bool"));
        let multi = field::BOOL_MULTI;
        assert_eq!(from(goes, multi), [(order, delete), (crossed, "True")]);
        let platform = field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO.get();
        assert_eq!(now.nodes[stands[0].0].name, platform);
        assert_eq!(stands[0].1, field::IS_HIT.get());
    }
}
