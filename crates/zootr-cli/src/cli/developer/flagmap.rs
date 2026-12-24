//! `zootr flagmap`: questions for the flag map.

use anyhow::Result;
use clap::Subcommand;
use ounce_romfs::Romfs;

use super::running::said;
use crate::cli::connect::attach;
use zootr_logic::flagmap::{self, Dir, Graph, Kind};
use zootr_services::asked::parsers::worded;

/// Each query takes a node as its id (`state:NAME`, `event:FLOW/ENTRY`),
/// its name, a `#hash`, or text only one node's name holds.
#[derive(Subcommand)]
pub enum FlagmapQuery {
    /// Nodes whose name holds this, ignoring case.
    Search {
        text: String,
        #[arg(long, value_parser = worded::<Kind>())]
        kind: Option<Kind>,
    },
    /// One node and every edge touching it.
    Node {
        node: String,
        /// Only edges to nodes of this kind.
        #[arg(long, value_parser = worded::<Kind>())]
        kind: Option<Kind>,
    },
    /// What sets a state, and the value each sets.
    Writers { node: String },
    /// What asks a state, and how.
    Readers { node: String },
    /// What has to happen first: writers, the events running them, and on.
    Up {
        node: String,
        #[arg(long, default_value_t = 1)]
        depth: usize,
        /// Only edges touching nodes of this kind.
        #[arg(long, value_parser = worded::<Kind>())]
        kind: Option<Kind>,
    },
    /// What this unlocks: readers, what they run and set, and on.
    Down {
        node: String,
        #[arg(long, default_value_t = 1)]
        depth: usize,
        /// Only edges touching nodes of this kind.
        #[arg(long, value_parser = worded::<Kind>())]
        kind: Option<Kind>,
    },
    /// The shortest paths from one node to another, edges followed forward.
    Trace { from: String, to: String },
    /// The lines an edge cites, by its `#id`.
    Source { edge: String },
    /// Node and edge counts, and what the extractors don't cover yet.
    Stats,
    /// Every quest's steps in order: what moves the quest to each, and
    /// what checks it against each. Or one quest, by name.
    Quests { name: Option<String> },
    /// The running game's values of these states. Reads only, on the
    /// session's turn: it never takes or renews one.
    Live { nodes: Vec<String> },
}

pub(super) fn flagmap(romfs: &Romfs, query: FlagmapQuery, json: bool) -> Result<()> {
    if let FlagmapQuery::Live { nodes } = query {
        let gd = zootr_services::config::Config::game_data(romfs)?;
        let game = attach(false)?;
        let values = flagmap::live(&nodes, |hash| game.get(&gd, hash));
        println!("{}", said(&values, json)?.trim_end());
        return Ok(());
    }
    let g = Graph::build(romfs)?;
    let out = match query {
        FlagmapQuery::Search { text, kind } => said(&g.found(&text, kind), json)?,
        FlagmapQuery::Node { node, kind } => said(&g.around(g.find(&node)?, kind), json)?,
        FlagmapQuery::Writers { node } => said(&g.writers(g.find(&node)?), json)?,
        FlagmapQuery::Readers { node } => said(&g.readers(g.find(&node)?), json)?,
        FlagmapQuery::Up { node, depth, kind } => {
            said(&g.walk(g.find(&node)?, Dir::Up, depth, kind), json)?
        }
        FlagmapQuery::Down { node, depth, kind } => {
            said(&g.walk(g.find(&node)?, Dir::Down, depth, kind), json)?
        }
        FlagmapQuery::Trace { from, to } => said(&g.trace(g.find(&from)?, g.find(&to)?), json)?,
        FlagmapQuery::Source { edge } => {
            said(&g.source(edge.trim_start_matches('#').parse()?)?, json)?
        }
        FlagmapQuery::Stats => said(&g.stats(), json)?,
        FlagmapQuery::Quests { name } => said(
            &g.quests(&zootr_ids::steps::starts(romfs)?, name.as_deref()),
            json,
        )?,
        FlagmapQuery::Live { .. } => unreachable!("answered without the graph"),
    };
    println!("{}", out.trim_end());
    Ok(())
}
