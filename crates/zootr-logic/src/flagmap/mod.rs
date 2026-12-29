//! The flag map: every GameData entry, what writes it, what reads it, and
//! which event runs which, as one graph built from the dump. `zootr
//! flagmap` asks it questions and the ledger draws it.
//!
//! Edges point the way state flows: an event `writes` a state, a state is
//! `reads` by an event (or by a BoolExp built on it), an event `runs`
//! another. So a node's upstream is what has to happen first and its
//! downstream is what it unlocks.

use std::collections::HashMap;
use std::sync::OnceLock;

use anyhow::{Result, bail};
use ounce_formats::murmur3;
use ounce_romfs::Romfs;
use serde::Serialize;

use crate::events::Flows;
use crate::flags::Survey;
use crate::gamedata::{self, GameData};
use crate::gates;
use crate::known::field;

mod actors;
mod effects;
mod flows;
mod placed;
mod puzzles;
mod query;
mod quest_gates;
mod quests;
mod scene;
mod sides;
mod tables;

pub use scene::reads as graph_reads;

pub use effects::Effects;
pub use puzzles::{Puzzle, puzzles};
pub use query::*;
pub use quest_gates::QuestGate;
pub use sides::Sides;

zootr_game::worded! {
    /// What a node of the flag map stands for.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
    #[serde(rename_all = "lowercase")]
    pub enum Kind {
        /// A GameData entry.
        State = "state";
        /// A flow's entry point.
        Event = "event";
        /// A logic graph a level places.
        Graph = "graph";
        /// A placed actor, by hash.
        Placement = "placement";
        /// An actor, by name.
        Actor = "actor";
        /// An AINB node class: game code a graph runs.
        Class = "class";
    }
}

/// What one node does to the next along an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Link {
    Writes,
    Reads,
    Runs,
    /// A graph wiring a placement's inputs: whether it exists, opens.
    Drives,
    /// A graph placing an actor.
    Places,
    /// An actor's own graph, from its pack.
    Has,
    /// A class's answer going into a graph that runs it.
    Uses,
    /// A placement playing an event its params name, from its own code.
    Plays,
}

#[derive(Clone, Debug, Serialize)]
pub struct Node {
    /// `kind:name`, what every query takes.
    pub id: String,
    pub kind: Kind,
    pub name: String,
    /// A state's table, default and save slot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Edge {
    pub id: usize,
    pub from: usize,
    pub to: usize,
    pub link: Link,
    /// What the edge does: the action, its value, a condition.
    pub label: String,
    /// Where it's written: a flow, the event table, GameData.
    pub file: String,
    /// The flow's event index.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u16>,
    /// The song a write waits on: its event plays the ocarina first and
    /// does it only on the right song, this one's word.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub song: Option<&'static str>,
}

/// A placement node's name: its actor and hash.
fn placement_name(actor: &str, hash: u64) -> String {
    format!("{actor} {hash}")
}

/// The hash in a placement node's name, [`placement_name`] undone.
fn placement_hash(name: &str) -> Option<u64> {
    name.rsplit(' ').next()?.parse().ok()
}

#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    ids: HashMap<String, usize>,
    /// Each placement's first node, by its hash.
    placements: HashMap<u64, usize>,
    outs: Vec<Vec<usize>>,
    ins: Vec<Vec<usize>>,
    /// What builds the graph's sources need: flows to print a cited event.
    flows: Option<Flows>,
    gamedata: Option<GameData>,
    /// Graphs the AINB reader can't parse yet, left out.
    unread: Vec<String>,
    /// The scene graphs, to print a cited node.
    scene: HashMap<String, ounce_formats::ainb::Graph>,
    /// [`Graph::step_reads`], built on first use: the quest gate audit
    /// asks for every check.
    step_reads: OnceLock<HashMap<usize, Vec<quest_gates::Cmp>>>,
}

impl Link {
    /// The word stats count it under.
    fn word(self) -> &'static str {
        match self {
            Link::Writes => "writes",
            Link::Reads => "reads",
            Link::Runs => "runs",
            Link::Drives => "drives",
            Link::Places => "places",
            Link::Has => "has",
            Link::Uses => "uses",
            Link::Plays => "plays",
        }
    }
}

impl Graph {
    /// Every flow the graph was built from.
    pub fn flows(&self) -> Option<&Flows> {
        self.flows.as_ref()
    }

    /// The dev dump's graph, built once for every test: a build holds
    /// close to a gigabyte, so each test building its own ran the test
    /// runner out of memory.
    #[cfg(any(test, feature = "fixture"))]
    pub fn dev() -> Option<&'static Self> {
        static GRAPH: OnceLock<Option<Graph>> = OnceLock::new();
        GRAPH
            .get_or_init(|| crate::game::dev_dump().map(|romfs| Self::build(&romfs).unwrap()))
            .as_ref()
    }

    /// The graph of the dev dump's flows of these names alone, with every
    /// row of its event table: what a test of a flow or two asks.
    #[cfg(any(test, feature = "fixture"))]
    pub fn of_flows(names: &[&str]) -> Option<Self> {
        let romfs = crate::game::dev_dump()?;
        let names = names.iter().map(|&n| n.to_owned()).collect();
        let flows = Flows::of(&romfs, names).unwrap();
        let mut gamedata = GameData::load(&romfs).unwrap();
        crate::flags::learn_flows(&mut gamedata, &flows);
        let mut g = Graph::default();
        g.states(&gamedata);
        flows::add(&mut g, &flows, &gamedata);
        g.flows = Some(flows);
        g.gamedata = Some(gamedata);
        Some(g)
    }

    /// Every GameData entry and every flow, read from the dump.
    pub fn build(romfs: &Romfs) -> Result<Self> {
        let flows = Flows::load(romfs)?;
        let gamedata = Survey::load(romfs, &flows)?.gamedata;
        let mut g = Graph::default();
        g.states(&gamedata);
        flows::add(&mut g, &flows, &gamedata);
        let wiring = gates::wiring(romfs)?;
        scene::add(&mut g, &wiring, &gamedata);
        g.scene = (std::sync::Arc::unwrap_or_clone(wiring.graphs).into_iter())
            .map(|(name, graph)| (gates::path(&name), graph))
            .collect();
        let (packs, events) = actors::add(&mut g, romfs, &gamedata)?;
        g.scene.extend(packs);
        tables::add(&mut g, romfs)?;
        placed::add(&mut g, romfs, &flows, &events)?;
        g.flows = Some(flows);
        g.gamedata = Some(gamedata);
        Ok(g)
    }

    /// Every GameData entry, and what each `BoolExp` reads.
    fn states(&mut self, gd: &GameData) {
        let mut hashes: Vec<u32> = gd.hashes().collect();
        hashes.sort_unstable();
        for &h in &hashes {
            self.state_hash(gd, h);
        }
        for &h in &hashes {
            for input in gd.exp_inputs(h) {
                let (from, to) = (self.state_hash(gd, input), self.state_hash(gd, h));
                let label = field::BOOL_EXP.to_string();
                self.edge(from, to, Link::Reads, label, gamedata::PATH, None);
            }
        }
    }

    fn node(&mut self, kind: Kind, name: &str, detail: impl FnOnce() -> Option<String>) -> usize {
        let id = format!("{}:{name}", kind.word());
        if let Some(&i) = self.ids.get(&id) {
            return i;
        }
        let i = self.nodes.len();
        let detail = detail();
        self.nodes.push(Node {
            id: id.clone(),
            kind,
            name: name.to_owned(),
            detail,
        });
        self.ids.insert(id, i);
        if kind == Kind::Placement
            && let Some(hash) = placement_hash(name)
        {
            self.placements.entry(hash).or_insert(i);
        }
        self.outs.push(Vec::new());
        self.ins.push(Vec::new());
        i
    }

    /// The state GameData keys by `hash`.
    fn state_hash(&mut self, gd: &GameData, hash: u32) -> usize {
        let name = gd.bare(hash);
        self.node(Kind::State, &name, || detail(gd, hash))
    }

    /// The state a flow names, an entry or not.
    fn state(&mut self, gd: &GameData, name: &str) -> usize {
        let hash = murmur3(name);
        match gd.kind(hash) {
            Some(_) => self.state_hash(gd, hash),
            None => self.node(Kind::State, name, || {
                Some(format!("not in {}", field::GAME_DATA))
            }),
        }
    }

    fn event(&mut self, flow: &str, entry: &str) -> usize {
        self.node(Kind::Event, &format!("{flow}/{entry}"), || None)
    }

    fn edge(
        &mut self,
        from: usize,
        to: usize,
        link: Link,
        label: String,
        file: &str,
        at: Option<u16>,
    ) {
        let id = self.edges.len();
        self.edges.push(Edge {
            id,
            from,
            to,
            link,
            label,
            file: file.to_owned(),
            at,
            song: None,
        });
        self.outs[from].push(id);
        self.ins[to].push(id);
    }

    /// The node `text` names: an id, a name, a GameData hash (`#hex` or
    /// `0x`), or the one node whose name holds it.
    pub fn find(&self, text: &str) -> Result<usize> {
        if let Some(&i) = self.ids.get(text) {
            return Ok(i);
        }
        let exact: Vec<_> = (0..self.nodes.len())
            .filter(|&i| self.nodes[i].name == text)
            .collect();
        if let [i] = exact[..] {
            return Ok(i);
        }
        // A state's name hashes to its GameData hash, and one known only
        // by hash is named `#hash`: either way gamedata::hash reads it back.
        if let Some(Ok(h)) = crate::gamedata::written_hash(text)
            && let Some(i) = (0..self.nodes.len()).find(|&i| {
                self.nodes[i].kind == Kind::State
                    && crate::gamedata::hash(&self.nodes[i].name).is_ok_and(|n| n == h)
            })
        {
            return Ok(i);
        }
        let found = self.search(text, None);
        match (exact.len(), &found[..]) {
            (0, [one]) => Ok(*one),
            (0, []) => bail!("no node is named or holds {text:?}"),
            _ => {
                let some: Vec<_> = found
                    .iter()
                    .take(8)
                    .map(|&i| self.nodes[i].id.as_str())
                    .collect();
                bail!(
                    "{text:?} matches {} nodes, like {}",
                    found.len(),
                    some.join(", ")
                )
            }
        }
    }
}

/// One state's value in the running game, or why there's none.
#[derive(Serialize)]
pub struct Live {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Serialize)]
pub struct Values {
    pub values: Vec<Live>,
}

/// Each state's value, read by GameData hash. A state is its id, its
/// name or its `#hash`. Needs no graph, so it answers a poll fast.
pub fn live(nodes: &[String], read: impl Fn(u32) -> Result<String>) -> Values {
    let one = |node: &str| -> Result<String> {
        let name = node.strip_prefix("state:").unwrap_or(node);
        if name.contains(':') {
            bail!("{node} isn't a state");
        }
        read(crate::gamedata::hash(name)?)
    };
    let values = (nodes.iter())
        .map(|n| match one(n) {
            Ok(v) => Live {
                id: n.clone(),
                value: Some(v),
                error: None,
            },
            Err(e) => Live {
                id: n.clone(),
                value: None,
                error: Some(e.to_string()),
            },
        })
        .collect();
    Values { values }
}

impl std::fmt::Display for Values {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for v in &self.values {
            match (&v.value, &v.error) {
                (Some(value), _) => writeln!(f, "{} = {value}", v.id)?,
                (_, error) => writeln!(f, "{}: {}", v.id, error.as_deref().unwrap_or("?"))?,
            }
        }
        Ok(())
    }
}

/// A state's table, default and save slot, as `probe data` reads them.
fn detail(gd: &GameData, hash: u32) -> Option<String> {
    let info = gd.info(&format!("0x{hash:08x}")).ok()?;
    let mut parts = vec![info.kind];
    parts.extend(info.default.map(|d| format!("default {d}")));
    parts.extend(gd.save_slot(hash).map(|s| format!("save {s}")));
    Some(parts.join(", "))
}

#[cfg(test)]
mod tests {
    use ounce_formats::murmur3;

    use super::{Graph, Kind, live};

    #[test]
    fn find_takes_the_hash_of_a_named_state() {
        let mut g = Graph::default();
        let named = g.node(Kind::State, "FakeDoor_Opened", || None);
        let unnamed = g.node(Kind::State, "#0000beef", || None);
        let h = murmur3(b"FakeDoor_Opened");
        assert_eq!(g.find(&format!("#{h:08x}")).unwrap(), named);
        assert_eq!(g.find(&format!("0x{h:08x}")).unwrap(), named);
        assert_eq!(g.find("0xbeef").unwrap(), unnamed);
    }

    #[test]
    fn live_reads_a_state_by_id_name_or_hash_and_refuses_an_event() {
        let want = murmur3(b"FakeDoor_Opened");
        let read = |h: u32| match h == want {
            true => Ok("true".to_string()),
            false => anyhow::bail!("no value"),
        };
        let nodes = [
            "state:FakeDoor_Opened",
            "FakeDoor_Opened",
            &format!("#{want:08x}"),
            "event:FakeFlow/FakeEntry",
        ];
        let got = live(&nodes.map(str::to_owned), read).values;
        assert!(got[..3].iter().all(|v| v.value.as_deref() == Some("true")));
        assert!(
            got[3]
                .error
                .as_deref()
                .is_some_and(|e| e.contains("isn't a state"))
        );
    }

    #[test]
    fn each_kind_is_written_as_its_word() {
        zootr_game::world::written_words::<Kind>();
    }
}
