//! What the world reads from the game's maps once: their places, the
//! obstacles and warp pads in them, and the nodes each placement sits in.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use ounce_romfs::Romfs;

use super::{Place, WARP_SONGS};
use crate::checks::{self, actors, bancs, hash_of, str_field};
use crate::known::actor;
use crate::tools::Tools;
use crate::world::{Era, node_of};

/// Reads the Banc files once: places, obstacles, warp pads, and which nodes
/// each placement hash sits in.
#[derive(Clone)]
pub(super) struct Scan {
    pub(super) places: BTreeSet<Place>,
    pub(super) obstacles: BTreeMap<String, BTreeMap<String, usize>>,
    /// Each warp pad: its node, its song and its era.
    pub(super) warps: BTreeSet<(String, String, Era)>,
    /// Each start position: its node and its name.
    pub(super) starts: BTreeSet<(String, String)>,
    pub(super) nodes_of: HashMap<u64, BTreeSet<String>>,
}

impl Scan {
    pub(super) fn read(romfs: &Romfs, tools: &mut Tools) -> Result<Self> {
        let mut s = Self {
            places: BTreeSet::new(),
            obstacles: BTreeMap::new(),
            warps: BTreeSet::new(),
            starts: BTreeSet::new(),
            nodes_of: HashMap::new(),
        };
        for (file, doc) in bancs(romfs)? {
            let doc = doc?;
            let (map, eras) = node_of(&file);
            let node = map.to_string();
            s.places.extend(eras.iter().map(|&e| (node.clone(), e)));
            for actor in actors(&doc.root)? {
                if let Some(hash) = hash_of(actor) {
                    s.nodes_of.entry(hash).or_default().insert(node.clone());
                }
                if let Some(tool) = tools.of(actor)? {
                    *s.obstacles
                        .entry(node.clone())
                        .or_default()
                        .entry(tool)
                        .or_default() += 1;
                }
                let gyaml = str_field(actor, checks::GYAML).unwrap_or_default();
                let name = str_field(actor, "Name").unwrap_or_default();
                if gyaml == actor::START_POS {
                    s.starts.insert((node.clone(), name.to_owned()));
                }
                if gyaml == actor::START_POS && WARP_SONGS.iter().any(|s| *s == name) {
                    // Each pad is placed twice in some maps; one edge is enough.
                    s.warps
                        .extend(eras.iter().map(|&e| (node.clone(), name.to_owned(), e)));
                }
            }
        }
        Ok(s)
    }
}

/// The eras a node's places come in, each looked up: a world asks often.
pub(super) fn eras_of(places: &BTreeSet<Place>, node: &str) -> Vec<Era> {
    let has = |era: &Era| places.contains(&(node.to_owned(), *era));
    Era::BOTH.into_iter().filter(has).collect()
}

/// Every era of `node`'s places, under `name`.
pub(super) fn places_of(places: &BTreeSet<Place>, node: &str, name: &str) -> Vec<Place> {
    (eras_of(places, node).into_iter())
        .map(|e| (name.to_owned(), e))
        .collect()
}
