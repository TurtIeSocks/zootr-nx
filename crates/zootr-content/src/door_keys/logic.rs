//! The doors' level logic: each door's graph asks its building's key before
//! it opens from outside, and opens from inside as it did. A plain door's
//! node asks nothing, so a lockable one takes its name and its readers, and
//! the plain one goes unmade.
//!
//! While Link lacks the key, characters can't open the door either: a
//! villager walking home would let him in behind them.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Graph, NodeKind, Patch, Value};
use ounce_romfs::{ModBuilder, Romfs};

use super::locks::{GRAVE, POTION_BACK, alone};
use crate::buildings::{BUILDINGS, Building, building_of};
use crate::gamedata::got_flag;
use crate::gates::{path, wiring};
use crate::graphs::logic;
use crate::known::{ItemName, Name, field};

/// A flag question's output, and an inverter's.
const BOOL: &str = "Bool";
/// What an unmade plain door's node calls its door.
const UNMADE: &str = "ZootrPlainDoor";
/// The graph of the child's door at the back of Kakariko's potion shop.
pub(super) const POTION_BACK_GRAPH: &str = "ZootrDoorPotionBack";

/// The graph of the doors of `building` the game gave none.
pub(super) fn own_graph(building: &Building) -> String {
    let key = building.actor.trim_start_matches("Item_Rando_Key");
    format!("ZootrDoor{key}")
}

/// Writes every door's graph asking its key.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let parts = Parts::load(romfs)?;
    for ((graph, node), building) in wired(romfs)? {
        let rel = path(&graph);
        let locked = (parts.locked(&builder.read(&rel)?, node, building.actor))
            .with_context(|| format!("locking {graph}"))?;
        builder.write(&rel, &locked)?;
    }
    for building in &BUILDINGS {
        if building.opens().any(alone) {
            let name = own_graph(building);
            builder.add(
                &graph_path(&name),
                &parts.own(&name, building)?,
                &parts.like,
            )?;
        }
    }
    let back = building_of(POTION_BACK.hash()).context("the potion shop has no key")?;
    let back = parts.potion_back(romfs, back)?;
    builder.add(&graph_path(POTION_BACK_GRAPH), &back, &parts.like)
}

fn graph_path(name: &str) -> String {
    format!("Logic/{name}.logic.module.ainb")
}

/// Each graph's door node the game wired a building's door to, and the
/// building. Fails where one graph would serve two keys.
fn wired(romfs: &Romfs) -> Result<BTreeMap<(String, usize), &'static Building>> {
    let placed = wiring(romfs)?.placed;
    let doors = || {
        (placed.iter())
            .flat_map(|p| {
                p.actors
                    .iter()
                    .map(move |(n, hash, _)| (&p.graph, *n, *hash))
            })
            .filter(|(.., hash)| *hash != POTION_BACK)
    };
    let mut found = BTreeMap::new();
    for (graph, node, hash) in doors() {
        if let Some(building) = building_of(hash) {
            found.insert((graph.clone(), node), building);
        }
    }
    for (graph, node, hash) in doors() {
        if let Some(building) = found.get(&(graph.clone(), node)) {
            let own = building_of(hash).is_some_and(|b| b.actor == building.actor);
            ensure!(own, "{graph} #{node} also runs {hash}");
        }
    }
    Ok(found)
}

/// The graphs the pieces of a locked door come from.
struct Parts {
    /// A door that asks apart from outside and from inside.
    door: File,
    /// The graveyard's door, which asks one question.
    grave: File,
    /// Holds a flag's question, an AND and an inverter.
    asks: File,
    /// A plain door's whole graph, and its path.
    plain: Vec<u8>,
    like: String,
}

impl Parts {
    fn load(romfs: &Romfs) -> Result<Self> {
        let file = |name: &Name| File::parse(&romfs.read(&logic(name))?);
        let like = logic(field::NORMAL_DOOR_SINGLE_KAKARIKO_ADF3);
        Ok(Self {
            door: file(field::RESTRICTED_DOOR_SINGLE_KAKARIKO_ABSENCE_7DE2)?,
            grave: file(field::RESTRICTED_DOOR_SINGLE_GRAVEYARD_831C)?,
            asks: file(field::OBJ_DOOR_SHOP_HIT_TARGET_F80F)?,
            plain: romfs.read(&like)?,
            like,
        })
    }

    /// `module`'s door node `at`, opening from outside only with the key
    /// `actor`.
    fn locked(&self, module: &[u8], at: usize, actor: &ItemName) -> Result<Vec<u8>> {
        let graph = Graph::parse(module)?;
        let node = graph.nodes.get(at).context("no such door")?;
        if node.name == field::ACTOR_LOGIC_DOOR.get() {
            return self.swapped(module, at, actor, &self.door);
        }
        let mut f = File::parse(module)?;
        let key = self.key(&mut f, actor)?;
        let open: &str = field::ENABLE_OPEN;
        let asked = node.input(open).context("a door that asks nothing")?;
        match &asked.sources[..] {
            [] => f.link(at, open, key, BOOL)?,
            [own] => {
                let both = self.ask(&mut f, field::OPERATE_AND)?;
                let all: &str = field::BOOL_MULTI;
                f.add_source(both, all, own.node, &own.output)?;
                f.add_source(both, all, key, BOOL)?;
                f.swap_source(at, open, (own.node, &own.output), (both, field::TRUE))?;
            }
            many => anyhow::bail!("a door that asks {} questions", many.len()),
        }
        self.bar(&mut f, at, key)?;
        f.to_bytes()
    }

    /// `module` with its plain door node `at` replaced by the one door node
    /// of `lockable`, opening from outside with the key `actor`.
    fn swapped(
        &self,
        module: &[u8],
        at: usize,
        actor: &ItemName,
        lockable: &File,
    ) -> Result<Vec<u8>> {
        let graph = Graph::parse(module)?;
        let mut f = File::parse(module)?;
        let instance: &str = field::INSTANCE_NAME;
        let name = graph.nodes[at].str(instance).context("a nameless door")?;
        let door = f.copy_node(lockable, 0)?;
        f.set_property(door, instance, &Value::String(name.into()))?;
        f.set_property(at, instance, &Value::String(UNMADE.into()))?;
        f.set_input(at, field::LOGIC_CREATE, &Value::Bool(false))?;
        let copied = Graph::parse(&f.to_bytes()?)?;
        for input in [field::ENABLE_OPEN_INDOOR, field::DO_SEND_ATTENTION] {
            // The graveyard's has no question from inside.
            if copied.nodes[door].input(input).is_some() {
                f.set_input(door, input, &Value::Bool(true))?;
            }
        }
        let key = self.key(&mut f, actor)?;
        f.link(door, field::ENABLE_OPEN, key, BOOL)?;
        self.bar(&mut f, door, key)?;
        // What read the plain door reads this one.
        let mut ends = Vec::new();
        for (reader, node) in graph.nodes.iter().enumerate() {
            for input in &node.inputs {
                for (i, s) in input.sources.iter().enumerate() {
                    if s.node != at {
                        continue;
                    }
                    match node.kind {
                        NodeKind::ModuleOutput => ends.push((reader, &input.name, i, &s.output)),
                        _ => {
                            let (from, to) = ((at, &*s.output), (door, &*s.output));
                            f.swap_source(reader, &input.name, from, to)?;
                        }
                    }
                }
            }
        }
        let mut p = Patch::new(f.to_bytes()?)?;
        for (reader, input, i, output) in ends {
            p.relink(reader, input, i, door, output)?;
        }
        Ok(p.into_bytes())
    }

    /// The graph `name`, whose one door bears its name, for the doors of
    /// `building` the game gave none.
    fn own(&self, name: &str, building: &Building) -> Result<Vec<u8>> {
        let grave = building.doors.contains(&GRAVE);
        let lockable = if grave { &self.grave } else { &self.door };
        let mut f = File::parse(&self.plain)?;
        f.rename(name);
        let called = Value::String(name.into());
        f.set_property(0, field::INSTANCE_NAME, &called)?;
        self.swapped(&f.to_bytes()?, 0, building.actor, lockable)
    }

    /// The child's door at the back of the potion shop, whose graph the
    /// game shares with the Boss House: its own, with the area that stands
    /// while the door is open.
    fn potion_back(&self, romfs: &Romfs, building: &Building) -> Result<Vec<u8>> {
        let group = logic(field::KAKARIKO_VILLAGE_CHILD_PREFAB_6885);
        let group = File::parse(&romfs.read(&group)?)?;
        let own = self.own(POTION_BACK_GRAPH, building)?;
        let door = (Graph::parse(&own)?.nodes.iter())
            .position(|n| n.str(field::INSTANCE_NAME) == Some(POTION_BACK_GRAPH))
            .context("no door")?;
        let mut f = File::parse(&own)?;
        let area = (group.find(field::ACTOR_LOGIC_SIMPLE_ACTOR)).context("no area")?;
        let area = f.copy_node(&group, area)?;
        let shut = self.ask(&mut f, field::OPERATE_INVERT_BOOL)?;
        f.link(shut, BOOL, door, field::IS_OPEN_DOOR)?;
        f.link(area, field::LOGIC_DELETE, shut, BOOL)?;
        f.to_bytes()
    }

    /// A copy in `f` of the question `class`.
    fn ask(&self, f: &mut File, class: &Name) -> Result<usize> {
        let at = (self.asks.find(class)).with_context(|| format!("no {class} to copy"))?;
        f.copy_node(&self.asks, at)
    }

    /// The question in `f` whether Link holds the key `actor`.
    fn key(&self, f: &mut File, actor: &ItemName) -> Result<usize> {
        let key = self.ask(f, field::HOLD_GAME_DATA_GET_BOOL_SIMPLE)?;
        let held = Value::String(got_flag(actor));
        f.set_input(key, field::GAME_DATA_NAME_BOOL, &held)?;
        Ok(key)
    }

    /// Keeps characters from opening `door` until `key` says yes.
    fn bar(&self, f: &mut File, door: usize, key: usize) -> Result<()> {
        let lacked = self.ask(f, field::OPERATE_INVERT_BOOL)?;
        f.link(lacked, BOOL, key, BOOL)?;
        f.link(door, field::CAN_NOT_OPEN_NON_PLAYER, lacked, BOOL)
    }
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::Node;

    use super::*;
    use crate::game::dev_dump;

    /// Every question `input` of `graph`'s node `n` ends at, down to the
    /// flags it reads.
    fn flags(graph: &Graph, n: usize, input: &str) -> Vec<String> {
        let Some(input) = graph.nodes[n].input(input) else {
            return Vec::new();
        };
        let named = |s: &Node| s.str(field::GAME_DATA_NAME_BOOL).map(str::to_owned);
        (input.sources.iter())
            .flat_map(|s| match named(&graph.nodes[s.node]) {
                Some(flag) => vec![flag],
                None => (graph.nodes[s.node].inputs.iter())
                    .flat_map(|i| flags(graph, s.node, &i.name))
                    .collect(),
            })
            .collect()
    }

    /// The door `name` in `module` asks `actor`'s key from outside, keeps
    /// characters out without it, and opens from inside as `before` did.
    fn asks_its_key(module: &[u8], name: &str, actor: &ItemName, inside: Option<&Node>) {
        let g = Graph::parse(module).unwrap();
        let at = (g.nodes.iter())
            .position(|n| n.str(field::INSTANCE_NAME) == Some(name))
            .unwrap_or_else(|| panic!("no {name}"));
        let key = vec![got_flag(actor)];
        assert_eq!(flags(&g, at, field::ENABLE_OPEN), key, "{name}");
        assert_eq!(flags(&g, at, field::CAN_NOT_OPEN_NON_PLAYER), key, "{name}");
        let door = &g.nodes[at];
        assert_ne!(door.name, field::ACTOR_LOGIC_DOOR.get());
        let indoor = door.input(field::ENABLE_OPEN_INDOOR);
        let was = inside.and_then(|n| n.input(field::ENABLE_OPEN_INDOOR));
        match (indoor, was) {
            (Some(now), Some(was)) => {
                assert_eq!(now.sources, was.sources, "{name}");
                assert_eq!(now.value, was.value, "{name}");
            }
            (Some(now), None) => assert_eq!(now.value, Value::Bool(true), "{name}"),
            (None, was) => assert!(was.is_none(), "{name}"),
        }
        // Nothing is left reading a plain door that's never made.
        let unmade = (g.nodes.iter()).position(|n| n.str(field::INSTANCE_NAME) == Some(UNMADE));
        if let Some(unmade) = unmade {
            let reads = |n: &Node| {
                n.inputs
                    .iter()
                    .any(|i| i.sources.iter().any(|s| s.node == unmade))
            };
            assert!(!g.nodes.iter().any(reads), "{name}");
        }
    }

    #[test]
    fn every_wired_door_asks_its_own_key() {
        let Some(romfs) = dev_dump() else { return };
        let parts = Parts::load(&romfs).unwrap();
        let wired = wired(&romfs).unwrap();
        for ((graph, node), building) in &wired {
            let module = romfs.read(&path(graph)).unwrap();
            let before = Graph::parse(&module).unwrap();
            let before = &before.nodes[*node];
            let name = before.str(field::INSTANCE_NAME).unwrap();
            let locked = parts.locked(&module, *node, building.actor).unwrap();
            asks_its_key(&locked, name, building.actor, Some(before));
        }
        // Each door is in one of them, has a graph of its own, or is the
        // potion shop's back one.
        let placed = wiring(&romfs).unwrap().placed;
        let found: Vec<u64> = (placed.iter())
            .flat_map(|p| p.actors.iter().map(|(_, hash, _)| *hash))
            .collect();
        for door in BUILDINGS.iter().flat_map(|b| b.opens()) {
            assert!(found.contains(&door) || alone(door), "{door}");
        }
    }

    #[test]
    fn the_graphs_of_their_own_ask_their_keys() {
        let Some(romfs) = dev_dump() else { return };
        let parts = Parts::load(&romfs).unwrap();
        for b in BUILDINGS.iter() {
            let name = own_graph(b);
            asks_its_key(&parts.own(&name, b).unwrap(), &name, b.actor, None);
        }
        let back = building_of(POTION_BACK.hash()).unwrap();
        let own = parts.potion_back(&romfs, back).unwrap();
        asks_its_key(&own, POTION_BACK_GRAPH, back.actor, None);
    }
}
