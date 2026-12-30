//! Chest gates from the logic graphs: what makes each chest appear or
//! unlock, read from the `Logic/*.ainb` graphs each Banc file's `AiGroups`
//! tie to its placements (`zootr-raw`'s wiring says how).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Deref;
use std::sync::Arc;

use anyhow::Result;
use ounce_formats::ainb::{Input, Node, NodeKind, Value};
use ounce_formats::{murmur3, paths};
use ounce_romfs::Romfs;
pub use zootr_raw::wiring::graph_name;

use crate::checks::bancs;
use crate::flags::played_flag;
use crate::known::{AreaName, ItemName, Name, actor, field, item};
use crate::per_dump::PerDump;

mod age;
mod cleared;
mod expr;
mod rule;
mod wiring;

pub(crate) use age::creation_ages;
pub use cleared::cleared;
pub use expr::{Atom, Expr, Readable};
pub use rule::rule;
use rule::{Rule, atom};
pub use wiring::{Placed, Wiring, path, wiring};

const TREASURE_BOX: &Name = field::ACTOR_LOGIC_TREASURE_BOX;
/// A boss's heart container, and the logic node that makes it appear.
const HEART: &ItemName = item::OBJ_HEART_CONTAINER;
const SIMPLE_ACTOR: &Name = field::ACTOR_LOGIC_SIMPLE_ACTOR;
const CREATE: &Name = field::LOGIC_CREATE;
/// The output that holds while an actor exists.
const ALIVE: &Name = field::LOGIC_ALIVE;
/// The logic node that starts its placement's event, and its input that
/// does.
const REQUEST_NODE: &Name = field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR;
const REQUEST_TRIGGER: &Name = field::EVENT_REQUEST_TRIGGER;
/// A placed area, whose sensor reports what's inside.
const AREA_NODE: &Name = field::ACTOR_LOGIC_AREA_ACTOR;
const SET_FLAG: &Name = field::TRIGGER_GAME_DATA_SET_BOOL_TRUE;
/// What starts an event actor's event, and with it its `Event*` outputs.
const EVENT_TRIGGER: &Name = field::EVENT_REQUEST_TRIGGER;
/// The output that holds once a node's scene has played.
const HAVE_PLAYED: &str = "HavePlayed";

/// Node classes that only read state or ask for actors, so a group running
/// nothing else is quiet: running it twice changes nothing.
const QUIET: [&str; 3] = ["ActorLogic", "Operate", "Hold"];
/// Words in those classes that still mark a writer: an event request, a
/// setter. An autogen GameData allocation is the group's own memory, kept
/// per placed group, so a copy under its own Hash keeps its own (research:
/// Fire Temple crate freeze, the Deku Tree's regrowing grass).
const LOUD: [&str; 2] = ["EventRequest", "Set"];

#[derive(Clone, Debug)]
pub struct Gate {
    pub hash: u64,
    /// The area its graph is placed in.
    pub area: AreaName,
    pub expr: Expr,
}

/// Every chest gated by a logic graph, by placement hash, as a rule.
pub fn gates(romfs: &Romfs) -> Result<BTreeMap<u64, String>> {
    Ok(trace(romfs)?
        .into_iter()
        .filter_map(|g| Some((g.hash, rule(&g.expr)?)))
        .collect())
}

/// Every chest a logic graph drives, with what drives it, whether or not
/// that collapses to a rule.
pub fn trace(romfs: &Romfs) -> Result<Vec<Gate>> {
    static KEPT: PerDump<Vec<Gate>> = PerDump::new();
    KEPT.get(romfs, || {
        drives(
            romfs,
            TREASURE_BOX,
            crate::checks::is_chest,
            // The chest inputs a gate is read from: whether it exists, and
            // whether it opens.
            Some(&[CREATE, "Unlock"]),
        )
    })
}

/// Every enemy placement a chest's gate reads, like the Gibdos whose deaths
/// raise a Shadow Temple chest. Boss heart containers' bosses aren't here.
pub fn enemies(romfs: &Romfs) -> Result<HashSet<u64>> {
    let traced = trace(romfs)?;
    Ok((traced.iter())
        .flat_map(|g| g.expr.atoms())
        .filter_map(Atom::foe)
        .collect())
}

/// Every boss heart container a logic graph makes appear, with what does.
pub fn hearts(romfs: &Romfs) -> Result<Vec<Gate>> {
    drives(romfs, SIMPLE_ACTOR, |gyaml| gyaml == HEART, Some(&[CREATE]))
}

/// Every placement of an actor `keep` takes that a logic node makes appear,
/// with what calls it out: a mini-boss's entrance, say.
pub fn called(romfs: &Romfs, keep: impl Fn(&str) -> bool) -> Result<Vec<Gate>> {
    let creators = creators(romfs)?.into_iter().filter(|c| keep(&c.gyaml));
    Ok(creators
        .map(|c| Gate {
            hash: c.hash,
            area: c.area,
            expr: c.gate,
        })
        .collect())
}

/// Every placement a logic node named `node` drives, with all its inputs:
/// what starts an `ActorLogicEventRequestActor`'s event, say.
pub fn trace_node(romfs: &Romfs, node: &str) -> Result<Vec<Gate>> {
    drives(romfs, node, |_| true, None)
}

/// Every placement a logic node named `node` drives, read from only the
/// inputs named: a shutter's `Open`, not its blend or slider.
pub fn trace_inputs(romfs: &Romfs, node: &str, inputs: &[&str]) -> Result<Vec<Gate>> {
    drives(romfs, node, |_| true, Some(inputs))
}

/// A placement a logic node makes appear, through its create input.
#[derive(Clone)]
pub struct Creator {
    pub hash: u64,
    pub gyaml: String,
    pub area: AreaName,
    file: String,
    /// The graph, as `Logic/` keeps it, and the node's index in it.
    pub graph: String,
    pub node: usize,
    /// What the node's create input waits on: the gate that lets the actor
    /// appear at all (`Expr::needs` says how much of it a program can read).
    pub gate: Expr,
    /// How many times the graph is placed, in any map.
    pub placed: usize,
    /// Whether every node its `AiGroup` runs, nested modules included, only
    /// reads state or asks for actors, and nothing it makes waits on another
    /// placement of the group, so a copy's duplicate of the group is safe
    /// (`pickups::groups`). A duplicate binds that placement a second time,
    /// and only the last group sees it: a Gold Skulltula hidden in a crate
    /// stayed in it once a step copy's group duplicated the crate's.
    ///
    /// A group making a Gold Skulltula is never quiet. Its web waits on the
    /// Skulltula, and the Skulltula on a tree's bonk or, a module up, a
    /// boulder, none of which its own gate always shows.
    pub quiet: bool,
}

/// Every placement a logic node makes appear, once per graph copy.
pub fn creators(romfs: &Romfs) -> Result<Vec<Creator>> {
    static KEPT: PerDump<Vec<Creator>> = PerDump::new();
    KEPT.get(romfs, || find_creators(romfs))
}

fn find_creators(romfs: &Romfs) -> Result<Vec<Creator>> {
    let world = World::load(romfs)?;
    let mut placed: HashMap<&str, usize> = HashMap::new();
    for inst in &world.instances {
        *placed.entry(&inst.graph).or_default() += 1;
    }
    let mut out = Vec::new();
    let mut quiet: HashMap<(usize, usize), bool> = HashMap::new();
    for (i, inst) in world.instances.iter().enumerate() {
        let group = quiet.entry((inst.banc, inst.group)).or_insert(true);
        *group &= world.graph(i).nodes.iter().all(reads_only);
    }
    let mut made = Vec::new();
    for (i, inst) in world.instances.iter().enumerate() {
        let nodes = world.graph(i).nodes.iter().enumerate();
        for (n, node) in nodes.filter(|(_, n)| n.input(CREATE).is_some()) {
            let Some(hash) = world.placement(i, node.str(field::INSTANCE_NAME)) else {
                continue;
            };
            let gate = world.named_input(i, n, CREATE, &mut Seen::default());
            let skulltula = world.gyaml(hash) == actor::ENEMY_SKULLTULA_GOLD.get();
            if skulltula || gate.atoms().iter().any(|a| lives_of_another(a, hash)) {
                quiet.insert((inst.banc, inst.group), false);
            }
            made.push((i, n, hash, gate));
        }
    }
    for (i, n, hash, gate) in made {
        let inst = &world.instances[i];
        let banc = &world.bancs[inst.banc];
        out.push(Creator {
            hash,
            gyaml: world.gyaml(hash).to_owned(),
            area: AreaName::of(&banc.area),
            file: banc.file.clone(),
            graph: inst.graph.clone(),
            node: n,
            gate,
            placed: placed[inst.graph.as_str()],
            quiet: quiet[&(inst.banc, inst.group)],
        });
    }
    Ok(out)
}

/// Whether `atom` is whether a placement other than `hash` lives, as a
/// hiding crate's `Dead` makes its Gold Skulltula. A sensor's reading
/// isn't: a copy's group names a clone of each `Area` (`pickups::groups`).
fn lives_of_another(atom: &Atom, hash: u64) -> bool {
    let life = |output: &str| output == field::DEAD.get() || output == ALIVE.get();
    matches!(atom, Atom::Actor { hash: Some(h), output, .. } if *h != hash && life(output))
}

/// Whether `node` only reads state or asks for actors: a module, its input
/// or output, or a quiet class.
fn reads_only(node: &Node) -> bool {
    let class = node.name.as_str();
    node.module
        || matches!(node.kind, NodeKind::ModuleInput | NodeKind::ModuleOutput)
        || (QUIET.iter().any(|q| class.starts_with(q)) && !LOUD.iter().any(|l| class.contains(l)))
}

/// The areas whose sensors start each event request actor's event as Link
/// steps in, by the request actor's placement hash.
pub fn sensors(romfs: &Romfs) -> Result<HashMap<u64, Vec<u64>>> {
    let world = World::load(romfs)?;
    let mut found: HashMap<u64, Vec<u64>> = HashMap::new();
    for i in 0..world.instances.len() {
        let graph = world.graph(i);
        let feeders = |n: &Node, input: Option<&str>| {
            let inputs = n
                .inputs
                .iter()
                .filter(|i| input.is_none_or(|name| i.name == name));
            inputs
                .flat_map(|i| &i.sources)
                .map(|l| l.node)
                .collect::<Vec<_>>()
        };
        for node in graph.nodes.iter().filter(|n| n.name == REQUEST_NODE) {
            let Some(hash) = world.placement(i, node.str(field::INSTANCE_NAME)) else {
                continue;
            };
            let (mut seen, mut todo) = (HashSet::new(), feeders(node, Some(REQUEST_TRIGGER)));
            while let Some(n) = todo.pop() {
                let feeder = &graph.nodes[n];
                if !seen.insert(n) {
                    continue;
                }
                if feeder.name == AREA_NODE {
                    let area = world.placement(i, feeder.str(field::INSTANCE_NAME));
                    found.entry(hash).or_default().extend(area);
                } else {
                    todo.extend(feeders(feeder, None));
                }
            }
        }
    }
    Ok(found)
}

/// Each flag a logic graph sets, by its GameData hash, with the placements
/// whose outputs set it: a floor switch, the enemies to beat.
pub fn setters(romfs: &Romfs) -> Result<HashMap<u32, BTreeSet<u64>>> {
    let world = World::load(romfs)?;
    let by = |flag: &String| {
        let mut out = BTreeSet::new();
        if let Expr::SetFlag(_, drives) = world.flag(flag, &mut Seen::default()) {
            drives.iter().for_each(|e| hands(e, &mut out));
        }
        out
    };
    Ok((world.setters.keys())
        .map(|flag| (murmur3(flag), by(flag)))
        .collect())
}

/// The placements whose outputs make `expr` hold. One a flag it reads waits
/// on is that flag's, and one read only negated makes nothing hold.
fn hands(expr: &Expr, out: &mut BTreeSet<u64>) {
    match expr {
        Expr::Atom(Atom::Actor { hash, .. }) => out.extend(hash),
        Expr::And(v) | Expr::Or(v) => v.iter().for_each(|e| hands(e, out)),
        Expr::Const(_) | Expr::Atom(_) | Expr::SetFlag(..) | Expr::Not(_) => {}
    }
}

/// Each placement whose actor `keep` takes that a node named `node`
/// drives, with what drives the `inputs` it reads (all when `None`), one
/// copy of the graph or another.
fn drives(
    romfs: &Romfs,
    node: &str,
    keep: impl Fn(&str) -> bool,
    inputs: Option<&[&str]>,
) -> Result<Vec<Gate>> {
    let world = World::load(romfs)?;
    let mut by_hash: BTreeMap<u64, (AreaName, Vec<Expr>)> = BTreeMap::new();
    for (i, inst) in world.instances.iter().enumerate() {
        for n in world.graph(i).nodes.iter().filter(|n| n.name == node) {
            let Some(hash) = world.placement(i, n.str(field::INSTANCE_NAME)) else {
                continue;
            };
            if !keep(world.gyaml(hash)) {
                continue;
            }
            let read: Vec<&Input> = match inputs {
                Some(names) => names.iter().filter_map(|name| n.input(name)).collect(),
                None => n.inputs.iter().collect(),
            };
            let reads = (read.into_iter())
                .map(|input| world.input(i, input, &mut Seen::default()))
                .collect();
            let banc = &world.bancs[inst.banc];
            let copies = by_hash
                .entry(hash)
                .or_insert_with(|| (AreaName::of(&banc.area), vec![]));
            let copies = &mut copies.1;
            copies.push(Expr::And(reads));
        }
    }
    Ok(by_hash
        .into_iter()
        .map(|(hash, (area, copies))| Gate {
            hash,
            area,
            expr: one_or(copies, Expr::Or),
        })
        .collect())
}

fn one_or(mut v: Vec<Expr>, many: fn(Vec<Expr>) -> Expr) -> Expr {
    match v.len() {
        1 => v.remove(0),
        _ => many(v),
    }
}

/// Every placed graph, with what sets each flag.
struct World {
    placed: zootr_raw::wiring::World,
    /// Each flag's setters: instance and node.
    setters: HashMap<String, Vec<(usize, usize)>>,
}

impl Deref for World {
    type Target = zootr_raw::wiring::World;

    fn deref(&self) -> &Self::Target {
        &self.placed
    }
}

impl World {
    /// Every graph the maps place. A seed's steps ask three times over
    /// (the gates, the creators, the cutscenes), each a walk over every map
    /// and a read of every graph, so a held seed loads it once
    /// ([`crate::per_seed`]).
    fn load(romfs: &Romfs) -> Result<Arc<Self>> {
        crate::per_seed::shared(romfs, || Self::read(romfs))
    }

    fn read(romfs: &Romfs) -> Result<Self> {
        let world = zootr_raw::wiring::World::read(romfs, bancs(romfs)?)?;
        let mut setters: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        for i in 0..world.instances.len() {
            for (n, node) in world.graph(i).nodes.iter().enumerate() {
                if let Some(flag) = node
                    .str(field::GAME_DATA_NAME_BOOL)
                    .filter(|_| node.name == SET_FLAG)
                {
                    setters.entry(flag.to_owned()).or_default().push((i, n));
                }
            }
        }
        Ok(World {
            placed: world,
            setters,
        })
    }
}

/// Nodes and flags already on the path being walked, which a loop reads as
/// false: a latch only holds once something else sets it.
#[derive(Default)]
struct Seen {
    outputs: HashSet<(usize, usize, String)>,
    flags: HashSet<String>,
}

/// The walk back from an input to what drives it.
impl World {
    /// What drives an input: its sources, or its constant.
    fn input(&self, inst: usize, input: &Input, seen: &mut Seen) -> Expr {
        if input.sources.is_empty() {
            return match input.value {
                Value::Bool(b) => Expr::Const(b),
                _ => Expr::Atom(Atom::Todo(format!("input:{}", input.name))),
            };
        }
        let exprs = input
            .sources
            .iter()
            .map(|l| self.output(inst, l.node, &l.output, seen))
            .collect();
        one_or(exprs, Expr::Or)
    }

    fn named_input(&self, inst: usize, node: usize, name: &str, seen: &mut Seen) -> Expr {
        match self.graph(inst).nodes[node].input(name) {
            Some(input) => self.input(inst, input, seen),
            None => Expr::Atom(Atom::Todo(format!("no-input:{name}"))),
        }
    }

    /// Every linked bool input's sources, for the boolean nodes.
    fn operands(&self, inst: usize, node: usize, seen: &mut Seen) -> Vec<Expr> {
        self.graph(inst).nodes[node]
            .inputs
            .iter()
            .flat_map(|i| &i.sources)
            .map(|l| self.output(inst, l.node, &l.output, seen))
            .collect()
    }

    /// What drives a node's output, false where the path already holds it.
    fn output(&self, inst: usize, n: usize, out: &str, seen: &mut Seen) -> Expr {
        let step = (inst, n, out.to_owned());
        if !seen.outputs.insert(step.clone()) {
            return Expr::Const(false);
        }
        let found = self.output_of(inst, n, out, seen);
        seen.outputs.remove(&step);
        found
    }

    /// What the node's class makes of its output.
    fn output_of(&self, inst: usize, n: usize, out: &str, seen: &mut Seen) -> Expr {
        let node = &self.graph(inst).nodes[n];
        let truth = |e: Expr| match out {
            "False" => Expr::Not(Box::new(e)),
            _ => e,
        };
        if node.kind == NodeKind::ModuleInput {
            let name = node.str("Name").unwrap_or_default();
            return match self.instances[inst].parent {
                Some((p, m)) => self.named_input(p, m, name, seen),
                None => Expr::Atom(Atom::Todo(format!("root-input:{name}"))),
            };
        }
        if node.module {
            let child = self.children[&(inst, n)];
            let found: Vec<_> = self
                .graph(child)
                .nodes
                .iter()
                .filter(|m| m.kind == NodeKind::ModuleOutput && m.str("Name") == Some(out))
                .flat_map(|m| &m.inputs)
                .map(|i| self.input(child, i, seen))
                .collect();
            return match found.is_empty() {
                true => Expr::Atom(Atom::Todo(format!("{}.{out}", node.name))),
                false => one_or(found, Expr::Or),
            };
        }
        let name = node.name.as_str();
        match name {
            _ if name.starts_with(&**field::OPERATE_AND) => {
                truth(Expr::And(self.operands(inst, n, seen)))
            }
            _ if name.starts_with(&**field::OPERATE_OR) => {
                truth(Expr::Or(self.operands(inst, n, seen)))
            }
            _ if name == field::OPERATE_INVERT_BOOL => {
                Expr::Not(Box::new(one_or(self.operands(inst, n, seen), Expr::And)))
            }
            _ if name == field::HOLD_IS_CHILDHOOD_OR_ADULTHOOD => match out {
                "Adulthood" => Expr::Atom(Atom::Adult),
                "Childhood" => Expr::Atom(Atom::Child),
                _ => Expr::Atom(Atom::Todo(format!("{name}.{out}"))),
            },
            _ if name == field::HOLD_GAME_DATA_GET_BOOL_SIMPLE => {
                let flag = node.str(field::GAME_DATA_NAME_BOOL).unwrap_or_default();
                truth(self.flag(flag, seen))
            }
            _ if name == field::HOLD_GAME_DATA_HAVE_PLAYED_EVENT && out == HAVE_PLAYED => {
                let scene = node.str(field::EVENT_NAME).unwrap_or_default();
                self.flag(&played_flag(scene), seen)
            }
            _ if name == field::HOLD_GAME_DATA_ENUM_CHECK_ORDER => {
                let held = Expr::Atom(Atom::Enum {
                    name: node
                        .str(field::GAME_DATA_NAME_ENUM)
                        .unwrap_or_default()
                        .to_owned(),
                    value: node.str(field::ENUM_NAME).unwrap_or_default().to_owned(),
                });
                match out {
                    _ if out == field::IS_EQUAL => held,
                    _ if out == field::IS_NOT_EQUAL => Expr::Not(Box::new(held)),
                    _ => Expr::Atom(Atom::Todo(format!("{name}.{out}"))),
                }
            }
            _ if name == field::HOLD_CHALLENGE_CURRENT_STEP_CHECK_ORDER
                && out == field::IS_AFTER =>
            {
                let quest = node.str(field::CHALLENGE_NAME).map(paths::stem);
                Expr::Atom(Atom::After {
                    name: format!("{}{}", crate::steps::SAVED, quest.unwrap_or_default()),
                    value: node
                        .str(field::CHALLENGE_STEP_NAME)
                        .unwrap_or_default()
                        .to_owned(),
                })
            }
            _ if name == field::HOLD_GAME_DATA_GET_BOOL_EXP_SIMPLE => {
                let exp = node.str(field::GAME_DATA_NAME_BOOL_EXP).unwrap_or_default();
                truth(Expr::Atom(Atom::Exp(exp.to_owned())))
            }
            _ if name == field::HOLD_GENERAL_DELAY_BOOL => {
                truth(one_or(self.operands(inst, n, seen), Expr::Or))
            }
            _ if out.starts_with("Event") && node.input(EVENT_TRIGGER).is_some() => {
                self.named_input(inst, n, EVENT_TRIGGER, seen)
            }
            _ if name.starts_with(&**field::ACTOR_LOGIC) => self.actor(inst, n, out, seen),
            _ => Expr::Atom(Atom::Todo(format!("{name}.{out}"))),
        }
    }

    /// An actor's output, which only fires while the actor exists. Where
    /// the output needs nothing, like an enemy's death, so does meeting it.
    fn actor(&self, inst: usize, n: usize, out: &str, seen: &mut Seen) -> Expr {
        let node = &self.graph(inst).nodes[n];
        let exists = match node.input(CREATE) {
            Some(i) if !i.sources.is_empty() => Some(self.input(inst, i, seen)),
            _ => None,
        };
        if out == ALIVE {
            return exists.unwrap_or(Expr::Const(true));
        }
        let instance_name = node.str(field::INSTANCE_NAME);
        let hash = self.placement(inst, instance_name);
        let name = match hash {
            Some(hash) => self.gyaml(hash).to_owned(),
            None => format!("unplaced:{}", instance_name.unwrap_or(&node.name)),
        };
        let fired = Atom::Actor {
            name,
            output: out.to_owned(),
            hash,
        };
        match exists.filter(|_| atom(&fired) != Rule::Const(true)) {
            Some(e) => Expr::And(vec![Expr::Atom(fired), e]),
            None => Expr::Atom(fired),
        }
    }

    /// A flag, through whatever graphs set it.
    fn flag(&self, flag: &str, seen: &mut Seen) -> Expr {
        let Some(setters) = self.setters.get(flag) else {
            return Expr::Atom(Atom::Flag(flag.to_owned()));
        };
        if !seen.flags.insert(flag.to_owned()) {
            return Expr::Const(false);
        }
        let drives = setters
            .iter()
            .map(|&(i, n)| self.named_input(i, n, field::IS_DRIVE, seen))
            .collect();
        seen.flags.remove(flag);
        Expr::SetFlag(flag.to_owned(), drives)
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::known::{actor, flag};

    /// A world of one placed copy of a graph of `nodes`, nothing setting a
    /// flag.
    fn wired(nodes: Vec<Node>) -> World {
        let graph = ounce_formats::ainb::Graph { nodes };
        let placed = zootr_raw::wiring::World {
            graphs: Arc::new(HashMap::from([("fake".into(), graph)])),
            instances: vec![zootr_raw::wiring::Instance {
                graph: "fake".into(),
                banc: 0,
                group: 0,
                prefix: None,
                parent: None,
            }],
            ..Default::default()
        };
        World {
            placed,
            setters: HashMap::new(),
        }
    }

    /// A node of class `name` with the property `key` set to `value`, fed
    /// by the nodes `from`.
    fn node(name: &str, (key, value): (&str, &str), from: &[usize]) -> Node {
        let input = Input {
            name: "Fake".into(),
            ty: ounce_formats::ainb::ParamType::Bool,
            value: Value::Bool(false),
            sources: (from.iter())
                .map(|&node| ounce_formats::ainb::Link {
                    node,
                    output: "True".into(),
                })
                .collect(),
        };
        Node {
            kind: NodeKind::UserDefined,
            name: name.into(),
            module: false,
            properties: vec![(key.into(), Value::String(value.into()))],
            inputs: vec![input],
            outputs: Vec::new(),
        }
    }

    #[test]
    fn a_false_output_reads_as_not_on_every_bool_node() {
        needs_names!();
        let exp = (field::GAME_DATA_NAME_BOOL_EXP.get(), "FakeExp");
        let flag = (field::GAME_DATA_NAME_BOOL.get(), "FakeFlag");
        let world = wired(vec![
            node(field::HOLD_GAME_DATA_GET_BOOL_EXP_SIMPLE, exp, &[]),
            node(field::HOLD_GAME_DATA_GET_BOOL_SIMPLE, flag, &[]),
            node(field::HOLD_GENERAL_DELAY_BOOL, ("Fake", ""), &[0]),
        ]);
        let not = |a| Expr::Not(Box::new(Expr::Atom(a)));
        let read = |n| world.output(0, n, "False", &mut Seen::default());
        assert_eq!(read(0), not(Atom::Exp("FakeExp".into())));
        assert_eq!(read(1), not(Atom::Flag("FakeFlag".into())));
        assert_eq!(
            read(2),
            Expr::Not(Box::new(Expr::Atom(Atom::Exp("FakeExp".into()))))
        );
    }

    #[test]
    fn chest_gates_from_the_dev_dump() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        const JABU_BOOMERANG: u64 = Check::Jabu1FBoomerangChest.hash();
        const MIRROR_SHIELD: u64 = Check::SpiritTempleMirrorShieldChest.hash();
        const FIRE_KEY: u64 = Check::FireTemple3FBoulderMazeSideRoomChest.hash();
        const SPIRIT_BOMBCHUS: u64 = Check::SpiritTemple2FChildClimbNorthChest.hash();
        let traced = trace(&romfs).unwrap();
        let jabu = traced.iter().find(|g| g.hash == JABU_BOOMERANG).unwrap();
        let stinger = |a: &&Atom| {
            matches!(a, Atom::Actor { name, output, hash: Some(_) }
                if **name == **actor::ENEMY_STINGER && output == "Dead")
        };
        assert!(jabu.expr.atoms().iter().any(stinger));
        let wired = traced.iter().filter(|g| !g.expr.atoms().is_empty());
        assert_eq!(wired.count(), 79);

        let gates = gates(&romfs).unwrap();
        assert_eq!(gates.len(), 54);
        assert!(!gates.contains_key(&JABU_BOOMERANG));
        assert_eq!(
            gates[&MIRROR_SHIELD],
            format!("adult and switch:{}", actor::OBJ_STEP_SWITCH_A_01)
        );
        assert_eq!(
            gates[&FIRE_KEY],
            format!("flag:{}", flag::NPC_GORON_004_DELETE)
        );
        assert_eq!(
            gates[&SPIRIT_BOMBCHUS],
            format!("switch:{}", actor::OBJ_SWITCH_HIT_A_05)
        );
    }

    #[test]
    fn a_chest_that_rises_opens_with_the_flag_its_graph_sets() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Dodongo's Cavern's Red Rupee chest, risen once the Lizalfos fall.
        const DODONGO_RED_RUPEE: u64 = Check::DodongosCavern1FLowerLizalfosChest.hash();
        const FIRE_KEY: u64 = Check::FireTemple3FBoulderMazeSideRoomChest.hash();
        let traced = trace(&romfs).unwrap();
        let flags = |hash| {
            let gate = traced.iter().find(|g| g.hash == hash).unwrap();
            gate.expr.opening().join(" ")
        };
        assert_eq!(
            flags(DODONGO_RED_RUPEE),
            flag::GIMMICK_DEFEAT_ENEMY_OPEN_DODONGO_CAVE_01
        );
        assert_eq!(flags(FIRE_KEY), flag::NPC_GORON_004_DELETE);
    }
}
