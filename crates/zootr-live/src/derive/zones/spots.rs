//! A leaf's spots: its parts past the main one, its grottos, and the part
//! each exit and arrival stands in.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use ounce_formats::Romfs;

use super::links::{Move, cut_off};
use super::{Files, Lettered};
use crate::derive::rooms::Scope;
use crate::derive::rooms::confirmed::{node, split};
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
    /// The key of the written part face `f` is in.
    fn key_of(&self, f: usize) -> Option<Key> {
        let z = self.parts.floor.zone[f]?;
        self.lettered.key[self.parts.part[z]]
    }

    /// Writes the leaf's spots into `files`, `checks` (each by its part)
    /// in the grottos that hold them, and names in `exitless` each exit no
    /// written part holds.
    pub fn write(
        &self,
        moves: &[Move],
        checks: &[(Key, u64)],
        files: &mut Files,
        exitless: &mut Vec<String>,
    ) -> Result<()> {
        let regions = self.regions();
        for (i, at) in self.lettered.at.iter().enumerate().skip(1) {
            let k = Key(u16::try_from(i)?);
            let mut fields = vec![
                ("key", quote(&k.to_string())),
                ("at", quote(&Point(*at).to_string())),
                ("why", quote(&cut_off(moves, k))),
            ];
            fields.extend(regions.get(&k).map(|r| ("region", quote(r))));
            files.entry("part", &fields, false);
        }
        for fields in self.grottos(moves, checks) {
            files.entry("grotto", &fields, false);
        }
        let level = &self.parts.floor.level;
        let graph = level.graph();
        // An exit's marker off the floor (its trigger box) takes the
        // nearest written floor's part.
        let near = |p: &Placement| {
            let k = (self.lettered.key_at(self.parts, p.pose.at)).or_else(|| {
                let s = graph.nearest_floor(p.pose.at, NEAR, |f| self.key_of(f).is_some())?;
                self.key_of(s.face)
            })?;
            Some(u32::from(k.0))
        };
        let floored = |p: &Placement| !graph.under_floor(p.pose.at);
        let mut spots = Spots::new();
        let (romfs, scope, book, whole) = (self.romfs, self.scope, self.book, self.whole);
        place(
            romfs, scope, book, whole, self.map, level, near, floored, &mut spots, exitless,
        )?;
        for i in 0..self.lettered.at.len() {
            let n = u32::try_from(i)?;
            let k = Key(u16::try_from(i)?);
            for table in ["exit", "arrival"] {
                for (hash, name) in spots.get(&(n, table)).into_iter().flatten() {
                    let mut fields = vec![("hash", format!("0x{hash:08x}")), ("name", quote(name))];
                    fields.extend(part(k));
                    files.entry(table, &fields, false);
                }
            }
        }
        Ok(())
    }

    /// The hand region each part entered through a building's door stands
    /// for ([`crate::door_keys::doors::inside`]), by its key.
    fn regions(&self) -> BTreeMap<Key, String> {
        let parts = self.parts;
        let mut out = BTreeMap::new();
        for l in parts.links.iter().filter(|l| l.via == Via::Door) {
            let (a, b) = (parts.part[l.from], parts.part[l.to]);
            let key = self.lettered.key[b].filter(|&k| k != MAIN && a != b);
            let region = l.by.and_then(crate::door_keys::doors::inside);
            if let (Some(k), Some(region)) = (key, region) {
                out.entry(k).or_insert(region);
            }
        }
        out
    }

    /// The fields of each grotto: its mouth, its parts (the one Link
    /// lands in first) and the checks and named gossip stones in them.
    fn grottos(&self, moves: &[Move], checks: &[(Key, u64)]) -> Vec<Vec<(&'static str, String)>> {
        let (parts, lettered) = (self.parts, self.lettered);
        let placed = &parts.floor.level.placed;
        // Nodes of one room, which a grotto's parts share.
        let at = |k: Key| node(0, k);
        let stones: Vec<(Key, u64)> = (placed.iter())
            .filter(|p| p.name == **actor::OBJ_GOSSIP_STONE_A_01)
            .filter_map(|p| {
                let k = lettered.key_at(parts, p.pose.at)?;
                Some((k, zootr::known::hash(p.label.as_deref()?)))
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
                .find_map(|l| lettered.key[parts.part[l.to]]);
            let Some(land) = into else { continue };
            let found = Found {
                mouth: mouth.pose.at,
                land: at(land),
            };
            let joined = moves.iter().map(|m| (at(m.from), at(m.to)));
            let spot = |n: u32| lettered.at.get(usize::from(split(n).1.0)).copied();
            let held: BTreeSet<Key> = (grotto::parts(&found, joined, spot).into_iter())
                .map(|n| split(n).1)
                .collect();
            let rest = held.iter().filter(|&&k| k != land);
            let keys: Vec<String> = (std::iter::once(&land).chain(rest))
                .map(|k| quote(&k.to_string()))
                .collect();
            let inside = |things: &[(Key, u64)]| {
                (things.iter())
                    .filter(|(k, _)| held.contains(k))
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

/// Where each of your entries at `leaf` that pins a part (a check's
/// `part-at`, a link's `from-at` and `to-at`) lies in `lettered`'s parts:
/// its letter moves there when its place switches to zones.
pub(super) fn pins(book: &Book, leaf: &str, parts: &Parts, lettered: &Lettered) -> Vec<String> {
    let rooms = book.rooms.iter().filter(|r| r.leaf == leaf);
    let mut pinned: Vec<(String, Key, Point)> = vec![];
    for file in rooms.map(|r| &r.file) {
        for c in &file.check {
            if let (Some(k), Some(at)) = (c.part, c.part_at) {
                pinned.push((format!("check {}", c.hash), k, at));
            }
        }
        for l in &file.link {
            let ends = [("from", l.from, l.from_at), ("to", l.to_part, l.to_at)];
            for (end, k, at) in ends {
                if let Some(at) = at.filter(|_| end == "from" || l.to == file.room) {
                    pinned.push((format!("link {end} {k}"), k, at));
                }
            }
        }
    }
    (pinned.into_iter())
        .map(|(what, k, at)| {
            let now = match lettered.key_at(parts, at.0) {
                Some(n) => format!(
                    "part {n} holds it now, at {}",
                    Point(lettered.at[usize::from(n.0)])
                ),
                None => match parts.at(at.0) {
                    Some(p) => format!("the engine's part {p} holds it, which no way in reaches"),
                    None => "no part's floor holds it".to_owned(),
                },
            };
            format!("{leaf}: your {what} pins part {k} at {at}: {now}")
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
