//! The logic graphs (`Logic/*.ainb`) the maps place, and the placements
//! each copy's nodes name.
//!
//! An entry of a map's logic groups names a graph and maps the graph's
//! actor nodes to placements: a reference's `Id` is a node's instance name,
//! its `Path` that name under the module instance's prefix, and its
//! `Reference` the placement hash. A nested module instance appears as a
//! reference of its own whose `Path` gives its prefix.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::iter::successors;
use std::sync::Arc;

use anyhow::{Context, Result};
use ounce_formats::ainb::{Graph, Node, Value};
use ounce_formats::{Byml, BymlDoc, paths};
use ounce_romfs::Romfs;

use crate::banc::area_of;
use crate::key::{Field, Key};
use crate::placement::{GYAML, actors, hash_of, reference, references, str_field};

/// The folder the graphs sit in.
const LOGIC: &str = "Logic";
/// A map's logic groups.
const AI_GROUPS: Key = Key(0xb61d_c365_0f4b_20af);
/// What a reference to a nested module calls itself.
const MODULE_GROUP: Key = Key(0x50e0_8c77_1c48_8f66);
/// What a node, or a reference to a nested module, is called.
const INSTANCE_NAME: Key = Key(0x939d_8462_0bcf_e699);

/// A map and the graphs it places.
pub struct Banc {
    /// The folder it sits in.
    pub area: String,
    pub file: String,
    pub groups: Vec<Group>,
}

/// A graph a map places, with what its nodes name.
pub struct Group {
    /// The graph's own path.
    pub logic: String,
    /// Placement hash by path.
    pub refs: HashMap<String, u64>,
    /// Module instance name and path of each nested `AiGroup`.
    pub modules: Vec<(String, String)>,
}

impl Group {
    /// The prefix of the module `instance` placed under `prefix`, if the
    /// group names it.
    fn nested(&self, prefix: &str, instance: &str) -> Option<String> {
        self.modules.iter().find_map(|(name, path)| {
            let (one, last) = path.strip_prefix(prefix)?.split_once('/')?;
            (name == instance && MODULE_GROUP.is(last)).then(|| format!("{prefix}{one}/"))
        })
    }
}

/// A graph placed once: the top of an `AiGroups` entry, or a module inside
/// another instance.
pub struct Instance {
    pub graph: String,
    pub banc: usize,
    pub group: usize,
    /// Prepended to an actor node's `InstanceName` to find its reference.
    /// `None` when no `AiGroup` reference names the module.
    pub prefix: Option<String>,
    /// The instance and module node it was placed by.
    pub parent: Option<(usize, usize)>,
}

/// Every graph the maps place, and every copy of each.
#[derive(Default)]
pub struct World {
    pub bancs: Vec<Banc>,
    /// Shared with [`World::wiring`]'s answer, which is these and little else.
    pub graphs: Arc<HashMap<String, Graph>>,
    pub instances: Vec<Instance>,
    /// Instance of each `(instance, module node)`.
    pub children: HashMap<(usize, usize), usize>,
    /// Each placement's actor.
    pub gyamls: HashMap<u64, String>,
}

impl World {
    /// Every graph `maps` place: each map's path with its doc.
    pub fn read<D: Borrow<BymlDoc>>(
        romfs: &Romfs,
        maps: impl IntoIterator<Item = (String, Result<D>)>,
    ) -> Result<Self> {
        let mut world = World::default();
        for (rel, doc) in maps {
            let doc = doc?;
            let doc = doc.borrow();
            for a in actors(&doc.root)? {
                if let (Some(hash), Some(gyaml)) = (hash_of(a), str_field(a, GYAML)) {
                    world.gyamls.entry(hash).or_insert_with(|| gyaml.to_owned());
                }
            }
            world.bancs.push(Banc {
                area: area_of(&rel).to_owned(),
                groups: groups(&doc.root).with_context(|| format!("the logic groups of {rel}"))?,
                file: rel,
            });
        }
        for b in 0..world.bancs.len() {
            for g in 0..world.bancs[b].groups.len() {
                let graph = graph_name(&world.bancs[b].groups[g].logic);
                world.place(romfs, graph, b, g, Some(String::new()), None)?;
            }
        }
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
            let rel = path(&graph);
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
            .map(|(n, node)| (n, node.name.clone(), instance_name(node).map(str::to_owned)))
            .collect();
        for (n, name, instance_name) in modules {
            let child_prefix = prefix
                .as_ref()
                .zip(instance_name)
                .and_then(|(p, inst)| self.bancs[banc].groups[group].nested(p, &inst));
            self.children.insert((at, n), self.instances.len());
            self.place(romfs, name, banc, group, child_prefix, Some((at, n)))?;
        }
        Ok(())
    }

    /// The graph `inst` is a copy of.
    pub fn graph(&self, inst: usize) -> &Graph {
        &self.graphs[&self.instances[inst].graph]
    }

    /// The placement an actor node in `inst` names.
    pub fn placement(&self, inst: usize, name: Option<&str>) -> Option<u64> {
        let i = &self.instances[inst];
        let path = format!("{}{}", i.prefix.as_ref()?, name?);
        self.bancs[i.banc].groups[i.group].refs.get(&path).copied()
    }

    /// The actor at the placement `hash`, or nothing.
    pub fn gyaml(&self, hash: u64) -> &str {
        self.gyamls.get(&hash).map_or("", String::as_str)
    }

    /// Every graph, and each copy with the placements it names.
    pub fn wiring(&self) -> Wiring {
        let placed = (0..self.instances.len())
            .map(|i| {
                let inst = &self.instances[i];
                let nodes = self.graph(i).nodes.iter().enumerate();
                let actors = nodes
                    .filter_map(|(n, node)| {
                        let hash = self.placement(i, instance_name(node))?;
                        Some((n, hash, self.gyaml(hash).to_owned()))
                    })
                    .collect();
                Placed {
                    graph: inst.graph.clone(),
                    parent: inst.parent.map(|(copy, _)| copy),
                    area: self.bancs[inst.banc].area.clone(),
                    actors,
                }
            })
            .collect();
        Wiring {
            graphs: self.graphs.clone(),
            placed,
        }
    }
}

/// One placed copy of a graph.
pub struct Placed {
    pub graph: String,
    /// The copy that runs this one as a module, in [`Wiring::placed`].
    pub parent: Option<usize>,
    /// The Banc folder it's placed in.
    pub area: String,
    /// `(node, placement hash, actor)` for each actor node that names one.
    pub actors: Vec<(usize, u64, String)>,
}

pub struct Wiring {
    /// Every placed graph, parsed, by name (`X_1234.logic.module`).
    pub graphs: Arc<HashMap<String, Graph>>,
    pub placed: Vec<Placed>,
}

impl Wiring {
    /// Each placed copy of `graph`, and of every graph those run.
    pub fn under<'a>(&'a self, graph: &'a str) -> impl Iterator<Item = &'a Placed> {
        let parent = |p: &&Placed| p.parent.map(|i| &self.placed[i]);
        (self.placed.iter()).filter(move |p| successors(Some(*p), parent).any(|p| p.graph == graph))
    }
}

/// The romfs path of a graph [`Wiring`] names.
pub fn path(graph: &str) -> String {
    format!("{LOGIC}/{graph}.ainb")
}

/// What `node` is called: its own property, or an input nothing feeds.
pub fn instance_name(node: &Node) -> Option<&str> {
    let own = node.properties.iter().map(|(name, value)| (name, value));
    let open = node.inputs.iter().filter(|i| i.sources.is_empty());
    let mut all = own.chain(open.map(|i| (&i.name, &i.value)));
    match all.find(|(name, _)| INSTANCE_NAME.is(name))?.1 {
        Value::String(s) => Some(s),
        _ => None,
    }
}

/// `Logic/Module/X/X_1234.logic.module.ain` names the graph
/// `X_1234.logic.module`, kept flat under `Logic/`.
pub fn graph_name(logic: &str) -> String {
    let file = paths::file_name(logic);
    file.strip_suffix(".ain").unwrap_or(file).to_owned()
}

fn groups(root: &Byml) -> Result<Vec<Group>> {
    let Some(groups) = AI_GROUPS.find(root.as_map()?) else {
        return Ok(Vec::new());
    };
    groups
        .as_array()?
        .iter()
        .map(|g| {
            let mut group = Group {
                logic: str_field(g, "Logic")
                    .context("a logic group without Logic")?
                    .to_owned(),
                refs: HashMap::new(),
                modules: Vec::new(),
            };
            for r in references(g) {
                let path = str_field(r, "Path").context("a reference without Path")?;
                if str_field(r, "Id").is_some_and(|id| MODULE_GROUP.is(id)) {
                    if let Some(inst) = INSTANCE_NAME.of(r).and_then(|v| v.as_string().ok()) {
                        group.modules.push((inst.to_string(), path.to_owned()));
                    }
                } else if let Some(hash) = reference(r) {
                    group.refs.insert(path.to_owned(), hash);
                }
            }
            Ok(group)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_paths_name_graphs_flat() {
        let logic = "Logic/Module/Area_A/FakeHill_7E8D.logic.module.ain";
        assert_eq!(graph_name(logic), "FakeHill_7E8D.logic.module");
    }

    #[test]
    fn a_module_is_found_one_step_under_its_parent() {
        let under = |path: &str, prefix: &str, instance: &str| {
            let group = Group {
                logic: String::new(),
                refs: HashMap::new(),
                modules: vec![("Inner".into(), path.into())],
            };
            group.nested(prefix, instance)
        };
        let path = "Outer/Inner_0/AiGroup";
        assert_eq!(under(path, "Outer/", "Inner").unwrap(), "Outer/Inner_0/");
        assert_eq!(under(path, "Outer/", "Other"), None);
        // Two steps down, under another module, or an actor's own path.
        assert_eq!(under(path, "", "Inner"), None);
        assert_eq!(under(path, "Other/", "Inner"), None);
        assert_eq!(under("Outer/Inner_0/Fake", "Outer/", "Inner"), None);
    }
}
