//! A leaf's spots: its parts past the main one, its grottos, and the part
//! each exit and arrival stands in.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use ounce_formats::Romfs;

use super::links::{Move, cut_off};
use super::rooms::Node;
use super::{Files, Lettered};
use crate::derive::rooms::Scope;
use crate::derive::rooms::grotto::{self, Found};
use crate::derive::rooms::inputs::Whole;
use crate::derive::rooms::spots::{Spots, place};
use crate::derive::rooms::tuning::NEAR;
use crate::known::actor;
use crate::map::zone_links::Parts;
use crate::rules::rooms::{Key, MAIN, Point, Via};
use crate::rules::{Book, quote};
use crate::warp::Placement;

/// What a leaf's spots are read from.
pub(super) struct On<'a> {
    pub romfs: &'a Romfs,
    pub scope: &'a Scope,
    pub book: &'a Book,
    pub whole: &'a Whole,
    pub map: &'a str,
    pub parts: &'a Parts,
    pub lettered: &'a Lettered,
}

impl On<'_> {
    /// The written part face `f` is in.
    fn node_of(&self, f: usize) -> Option<Node> {
        let z = self.parts.floor.zone[f]?;
        self.lettered.node[self.parts.part[z]]
    }

    /// The map's exits and arrivals, each by the written part it stands
    /// in ([`Node::number`]), and names in `exitless` each exit no written
    /// part holds.
    pub fn placed(&self, exitless: &mut Vec<String>) -> Result<Spots> {
        let level = &self.parts.floor.level;
        let graph = level.graph();
        // An exit's marker off the floor (its trigger box) takes the
        // nearest written floor's part.
        let near = |p: &Placement| {
            let n = (self.lettered.node_at(self.parts, p.pose.at)).or_else(|| {
                let s = graph.nearest_floor(p.pose.at, NEAR, |f| self.node_of(f).is_some())?;
                self.node_of(s.face)
            })?;
            Some(n.number())
        };
        let floored = |p: &Placement| !graph.under_floor(p.pose.at);
        let mut spots = Spots::new();
        let (romfs, scope, book, whole) = (self.romfs, self.scope, self.book, self.whole);
        place(
            romfs, scope, book, whole, self.map, level, near, floored, &mut spots, exitless,
        )?;
        Ok(spots)
    }

    /// Writes room `room`'s spots into `files`: its parts past the main
    /// one, its grottos with `checks` (each by its part) in them, and its
    /// exits and arrivals from `placed`.
    pub fn write(
        &self,
        room: u32,
        moves: &[Move],
        checks: &[(Node, u64)],
        placed: &Spots,
        files: &mut Files,
    ) {
        let regions = self.regions();
        for (n, at) in self.lettered.of_room(room).skip(1) {
            let mut fields = vec![
                ("key", quote(&n.key.to_string())),
                ("at", quote(&Point(at).to_string())),
                ("why", quote(&cut_off(moves, n, self.lettered.reached(n)))),
            ];
            fields.extend(regions.get(&n).map(|r| ("region", quote(r))));
            files.entry("part", &fields, false);
        }
        for fields in self.grottos(room, moves, checks) {
            files.entry("grotto", &fields, false);
        }
        for (n, _) in self.lettered.of_room(room) {
            for table in ["exit", "arrival"] {
                for (hash, name) in placed.get(&(n.number(), table)).into_iter().flatten() {
                    let mut fields = vec![("hash", format!("0x{hash:08x}")), ("name", quote(name))];
                    fields.extend(part(n.key));
                    files.entry(table, &fields, false);
                }
            }
        }
    }

    /// The hand region each part entered through a building's door stands
    /// for ([`crate::door_keys::doors::inside`]), by its part.
    pub fn regions(&self) -> BTreeMap<Node, String> {
        let parts = self.parts;
        let mut out = BTreeMap::new();
        for l in parts.links.iter().filter(|l| l.via == Via::Door) {
            let (a, b) = (parts.part[l.from], parts.part[l.to]);
            let node = self.lettered.node[b].filter(|n| n.key != MAIN && a != b);
            let region = l.by.and_then(crate::door_keys::doors::inside);
            if let (Some(n), Some(region)) = (node, region) {
                out.entry(n).or_insert(region);
            }
        }
        out
    }

    /// The fields of each grotto whose mouth leads into room `room`: its
    /// mouth, its parts (the one Link lands in first) and the checks and
    /// named gossip stones in them.
    fn grottos(
        &self,
        room: u32,
        moves: &[Move],
        checks: &[(Node, u64)],
    ) -> Vec<Vec<(&'static str, String)>> {
        let (parts, lettered) = (self.parts, self.lettered);
        let placed = &parts.floor.level.placed;
        let stones: Vec<(Node, u64)> = (placed.iter())
            .filter(|p| p.name == **actor::OBJ_GOSSIP_STONE_A_01)
            .filter_map(|p| {
                let n = lettered.node_at(parts, p.pose.at)?;
                Some((n, zootr::known::hash(p.label.as_deref()?)))
            })
            .collect();
        let mouths = (placed.iter())
            .filter(|p| p.name == **actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE);
        let list = |items: BTreeSet<u64>| {
            let items: Vec<String> = items.iter().map(u64::to_string).collect();
            format!("[{}]", items.join(", "))
        };
        let mut out = vec![];
        for mouth in mouths {
            // The engine's drop down it, by the mouth's marker.
            let into = (parts.links.iter())
                .filter(|l| l.via == Via::Drop && l.by.is_some() && l.by == mouth.hash)
                .find_map(|l| lettered.node[parts.part[l.to]]);
            let Some(land) = into.filter(|n| n.room == room) else {
                continue;
            };
            let found = Found {
                mouth: mouth.pose.at,
                land: land.number(),
            };
            let joined = moves.iter().map(|m| (m.from.number(), m.to.number()));
            let spot = |n: u32| lettered.spot(Node::of(n));
            let held: BTreeSet<Node> = (grotto::parts(&found, joined, spot).into_iter())
                .map(Node::of)
                .collect();
            let rest = held.iter().filter(|&&n| n != land);
            let keys: Vec<String> = (std::iter::once(&land).chain(rest))
                .map(|n| quote(&n.key.to_string()))
                .collect();
            let inside = |things: &[(Node, u64)]| {
                (things.iter())
                    .filter(|(n, _)| held.contains(n))
                    .map(|(_, h)| *h)
                    .collect()
            };
            out.push(vec![
                ("mouth", quote(&Point(found.mouth).to_string())),
                ("parts", format!("[{}]", keys.join(", "))),
                ("checks", list(inside(checks))),
                ("stones", list(inside(&stones))),
            ]);
        }
        out
    }
}

/// A table's `part` field for part `k`: none for the main part.
pub(super) fn part(k: Key) -> Option<(&'static str, String)> {
    (k != MAIN).then(|| ("part", quote(&k.to_string())))
}
