//! Chest gates from the logic graphs: what makes each chest appear or
//! unlock, read from the `Logic/*.ainb` graphs each Banc file's `AiGroups`
//! tie to its placements.
//!
//! An `AiGroups` entry names a graph and maps the graph's actor nodes to
//! placements: a reference's `Id` is a node's `InstanceName`, its `Path`
//! that name under the module instance's prefix, and its `Reference` the
//! placement hash. A nested module instance appears as an `AiGroup`
//! reference whose `Path` gives its prefix.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result};
use ounce_formats::Byml;
use ounce_formats::ainb::{Graph, Input, Node, NodeKind, Value};
use ounce_romfs::Romfs;

use crate::checks::{GYAML, actors, bancs, hash_of, str_field};
use crate::known::{Name, actor, field, flag};
use crate::per_dump::PerDump;

mod age;
mod expr;
mod rule;
mod wiring;

pub(crate) use age::creation_ages;
pub use expr::{Atom, Expr, Readable};
pub use rule::rule;
use rule::{Rule, atom};
pub use wiring::{Placed, Wiring, path, wiring};

const LOGIC: &str = "Logic";
const TREASURE_BOX: &Name = field::ACTOR_LOGIC_TREASURE_BOX;
/// A boss's heart container, and the logic node that makes it appear.
const HEART: &Name = actor::OBJ_HEART_CONTAINER;
const SIMPLE_ACTOR: &Name = field::ACTOR_LOGIC_SIMPLE_ACTOR;
const CREATE: &Name = field::LOGIC_CREATE;
/// The output that holds while an actor exists.
const ALIVE: &Name = field::LOGIC_ALIVE;
const MODULE_GROUP: &Name = field::AI_GROUP;
/// The logic node that starts its placement's event, and its input that
/// does.
const REQUEST_NODE: &Name = field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR;
const REQUEST_TRIGGER: &Name = field::EVENT_REQUEST_TRIGGER;
/// A placed area, whose sensor reports what's inside.
const AREA_NODE: &Name = field::ACTOR_LOGIC_AREA_ACTOR;
const SET_FLAG: &Name = field::TRIGGER_GAME_DATA_SET_BOOL_TRUE;
/// What starts an event actor's event, and with it its `Event*` outputs.
const EVENT_TRIGGER: &Name = field::EVENT_REQUEST_TRIGGER;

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
    /// The Banc folder its graph is placed in, e.g. `SpiritTemple`.
    pub area: String,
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
    pub area: String,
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
            let gate = world.named_input(i, n, CREATE, &Seen::default());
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
            area: banc.area.clone(),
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
    let mut by_hash: BTreeMap<u64, (String, Vec<Expr>)> = BTreeMap::new();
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
                .map(|input| world.input(i, input, &Seen::default()))
                .collect();
            let area = world.bancs[inst.banc].area.clone();
            let copies = &mut by_hash.entry(hash).or_insert((area, Vec::new())).1;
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

struct Banc {
    area: String,
    file: String,
    groups: Vec<Group>,
}

struct Group {
    logic: String,
    /// Placement hash by path.
    refs: HashMap<String, u64>,
    /// Module instance name and path of each nested `AiGroup`.
    modules: Vec<(String, String)>,
}

/// A graph placed once: the top of an `AiGroups` entry, or a module inside
/// another instance.
struct Instance {
    graph: String,
    banc: usize,
    group: usize,
    /// Prepended to an actor node's `InstanceName` to find its reference.
    /// `None` when no `AiGroup` reference names the module.
    prefix: Option<String>,
    /// The instance and module node it was placed by.
    parent: Option<(usize, usize)>,
}

struct World {
    bancs: Vec<Banc>,
    /// Shared with [`wiring`]'s answer, which is these and little else.
    graphs: Arc<HashMap<String, Graph>>,
    instances: Vec<Instance>,
    /// Instance of each `(instance, module node)`.
    children: HashMap<(usize, usize), usize>,
    gyamls: HashMap<u64, String>,
    /// Each flag's setters: instance and node.
    setters: HashMap<String, Vec<(usize, usize)>>,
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
        let mut world = World {
            bancs: Vec::new(),
            graphs: Arc::default(),
            instances: Vec::new(),
            children: HashMap::new(),
            gyamls: HashMap::new(),
            setters: HashMap::new(),
        };
        for (rel, doc) in bancs(romfs)? {
            let doc = doc?;
            for a in actors(&doc.root)? {
                if let (Some(hash), Some(gyaml)) = (hash_of(a), str_field(a, GYAML)) {
                    world.gyamls.entry(hash).or_insert_with(|| gyaml.to_owned());
                }
            }
            world.bancs.push(Banc {
                area: crate::checks::area_of(&rel).to_owned(),
                groups: groups(&doc.root)
                    .with_context(|| format!("{} in {rel}", field::AI_GROUPS))?,
                file: rel,
            });
        }
        for b in 0..world.bancs.len() {
            for g in 0..world.bancs[b].groups.len() {
                let graph = graph_name(&world.bancs[b].groups[g].logic);
                world.place(romfs, graph, b, g, Some(String::new()), None)?;
            }
        }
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
        world.setters = setters;
        Ok(world)
    }

    /// Adds an instance of `graph` and, depth first, its modules'.
    fn place(
        &mut self,
        romfs: &Romfs,
        graph: String,
        banc: usize,
        group: usize,
        prefix: Option<String>,
        parent: Option<(usize, usize)>,
    ) -> Result<()> {
        if !self.graphs.contains_key(&graph) {
            let rel = format!("{LOGIC}/{graph}.ainb");
            let parsed = Graph::parse(&romfs.read(&rel)?).with_context(|| rel.clone())?;
            Arc::make_mut(&mut self.graphs).insert(graph.clone(), parsed);
        }
        let at = self.instances.len();
        self.instances.push(Instance {
            graph: graph.clone(),
            banc,
            group,
            prefix: prefix.clone(),
            parent,
        });
        let modules: Vec<_> = self.graphs[&graph]
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.module)
            .map(|(n, node)| {
                (
                    n,
                    node.name.clone(),
                    node.str(field::INSTANCE_NAME).map(str::to_owned),
                )
            })
            .collect();
        for (n, name, instance_name) in modules {
            let group_data = &self.bancs[banc].groups[group];
            let child_prefix = prefix.as_ref().zip(instance_name).and_then(|(p, inst)| {
                group_data.modules.iter().find_map(|(name, path)| {
                    let at = path
                        .strip_prefix(p.as_str())?
                        .strip_suffix(&**MODULE_GROUP)?;
                    let one_deeper = at.ends_with('/') && at.matches('/').count() == 1;
                    (*name == inst && one_deeper).then(|| format!("{p}{at}"))
                })
            });
            self.children.insert((at, n), self.instances.len());
            self.place(romfs, name, banc, group, child_prefix, Some((at, n)))?;
        }
        Ok(())
    }

    fn graph(&self, inst: usize) -> &Graph {
        &self.graphs[&self.instances[inst].graph]
    }

    /// The placement an actor node in `inst` names.
    fn placement(&self, inst: usize, name: Option<&str>) -> Option<u64> {
        let i = &self.instances[inst];
        let path = format!("{}{}", i.prefix.as_ref()?, name?);
        self.bancs[i.banc].groups[i.group].refs.get(&path).copied()
    }

    fn gyaml(&self, hash: u64) -> &str {
        self.gyamls.get(&hash).map_or("", String::as_str)
    }
}

/// `Logic/Module/X/X_1234.logic.module.ain` names the graph
/// `X_1234.logic.module`, kept flat under `Logic/`.
pub(crate) fn graph_name(logic: &str) -> String {
    let file = logic.rsplit('/').next().unwrap_or(logic);
    file.strip_suffix(".ain").unwrap_or(file).to_owned()
}

fn groups(root: &Byml) -> Result<Vec<Group>> {
    let Some(groups) = root.as_map()?.get(field::AI_GROUPS.get()) else {
        return Ok(Vec::new());
    };
    groups
        .as_array()?
        .iter()
        .map(|g| {
            let mut group = Group {
                logic: str_field(g, "Logic")
                    .with_context(|| format!("an {} without Logic", field::AI_GROUP))?
                    .to_owned(),
                refs: HashMap::new(),
                modules: Vec::new(),
            };
            let refs = g.as_map()?.get("References").map(Byml::as_array);
            for r in refs.transpose()?.unwrap_or_default() {
                let path = str_field(r, "Path").context("a reference without Path")?;
                if str_field(r, "Id") == Some(MODULE_GROUP) {
                    if let Some(inst) = str_field(r, field::INSTANCE_NAME) {
                        group.modules.push((inst.to_owned(), path.to_owned()));
                    }
                } else if let Some(hash) = r.as_map()?.get("Reference") {
                    group.refs.insert(path.to_owned(), hash.as_int::<u64>()?);
                }
            }
            Ok(group)
        })
        .collect()
}

/// Nodes and flags already on the path being walked, which a loop reads as
/// false: a latch only holds once something else sets it.
#[derive(Clone, Default)]
struct Seen {
    outputs: HashSet<(usize, usize, String)>,
    flags: HashSet<String>,
}

/// The walk back from an input to what drives it.
impl World {
    /// What drives an input: its sources, or its constant.
    fn input(&self, inst: usize, input: &Input, seen: &Seen) -> Expr {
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

    fn named_input(&self, inst: usize, node: usize, name: &str, seen: &Seen) -> Expr {
        match self.graph(inst).nodes[node].input(name) {
            Some(input) => self.input(inst, input, seen),
            None => Expr::Atom(Atom::Todo(format!("no-input:{name}"))),
        }
    }

    /// Every linked bool input's sources, for the boolean nodes.
    fn operands(&self, inst: usize, node: usize, seen: &Seen) -> Vec<Expr> {
        self.graph(inst).nodes[node]
            .inputs
            .iter()
            .flat_map(|i| &i.sources)
            .map(|l| self.output(inst, l.node, &l.output, seen))
            .collect()
    }

    fn output(&self, inst: usize, n: usize, out: &str, seen: &Seen) -> Expr {
        let mut seen = seen.clone();
        if !seen.outputs.insert((inst, n, out.to_owned())) {
            return Expr::Const(false);
        }
        let seen = &seen;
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
                self.flag(flag, seen)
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
                && out == flag::IS_AFTER =>
            {
                let quest = node.str(field::CHALLENGE_NAME).map(crate::rsdb::flow_name);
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
                Expr::Atom(Atom::Exp(exp.to_owned()))
            }
            _ if name == field::HOLD_GENERAL_DELAY_BOOL => {
                one_or(self.operands(inst, n, seen), Expr::Or)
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
    fn actor(&self, inst: usize, n: usize, out: &str, seen: &Seen) -> Expr {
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
    fn flag(&self, flag: &str, seen: &Seen) -> Expr {
        let Some(setters) = self.setters.get(flag) else {
            return Expr::Atom(Atom::Flag(flag.to_owned()));
        };
        if seen.flags.contains(flag) {
            return Expr::Const(false);
        }
        let mut seen = seen.clone();
        seen.flags.insert(flag.to_owned());
        let drives = setters
            .iter()
            .map(|&(i, n)| self.named_input(i, n, field::IS_DRIVE, &seen))
            .collect();
        Expr::SetFlag(flag.to_owned(), drives)
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::known::{actor, field, flag};

    #[test]
    fn module_paths_name_graphs_flat() {
        needs_names!();
        let logic = format!(
            "Logic/Module/Area_A/{}.ain",
            field::DESERT_COLOSSUS_COMMON_7E8D_LOGIC_MODULE
        );
        assert_eq!(
            graph_name(&logic),
            field::DESERT_COLOSSUS_COMMON_7E8D_LOGIC_MODULE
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
