//! `zootr probe gaps`: what the engine can't reach in a dungeon, in a
//! player's words. The writer's parts at a reach, those the engine's own
//! links reach from the way in, and each island of the rest: what it
//! holds and the nearest floor it would be reached from. Read only.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use crate::derive::rooms::Scope;
use crate::map::landmarks::{Landmark, Sort, landmarks};
use crate::map::zone_links::Parts;
use crate::rules::Book;
use crate::rules::rooms::Via;
use crate::tools::words;

/// How near a connector stands to an approach to be named, in m.
const NEAR: f32 = 2.0;

/// A dungeon's parts at a reach, and which the engine reaches.
struct Gaps {
    parts: Parts,
    /// Each part's room.
    room: Vec<Option<u32>>,
    reached: Vec<bool>,
    /// The unreached parts, grouped by the engine's links among them.
    islands: Vec<Vec<usize>>,
    /// Each room's name, from its folder.
    names: BTreeMap<u32, String>,
    /// Each placed check: its name and where it stands.
    checks: Vec<(String, [f32; 3])>,
    marks: Vec<Landmark>,
}

impl Gaps {
    fn of(romfs: &Romfs, game: &Path, place: &str, child: bool) -> Result<Self> {
        let book = Book::load()?;
        let scope = Scope::of(romfs, place)?;
        let map = scope.maps.first().context("no map")?.0.clone();
        let (parts, room) = crate::derive::zones::read(romfs, game, &map, child)?;
        let n = parts.count;
        let mut next: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
        for l in &parts.links {
            next[parts.part[l.from]].insert(parts.part[l.to]);
        }
        let mut reached = vec![false; n];
        let mut todo: Vec<usize> = parts.starts.iter().map(|&z| parts.part[z]).collect();
        todo.iter().for_each(|&p| reached[p] = true);
        while let Some(p) = todo.pop() {
            for &q in &next[p] {
                if !reached[q] {
                    reached[q] = true;
                    todo.push(q);
                }
            }
        }
        // Islands: unreached parts joined either way.
        let mut island = vec![usize::MAX; n];
        let mut islands = vec![];
        for start in (0..n).filter(|&p| !reached[p]) {
            if island[start] != usize::MAX {
                continue;
            }
            let id = islands.len();
            let mut group = vec![start];
            island[start] = id;
            let mut i = 0;
            while i < group.len() {
                let p = group[i];
                let joined = (parts.links.iter())
                    .map(|l| (parts.part[l.from], parts.part[l.to]))
                    .filter_map(|(a, b)| match (a == p, b == p) {
                        (true, _) => Some(b),
                        (_, true) => Some(a),
                        _ => None,
                    });
                for q in joined.collect::<Vec<_>>() {
                    if !reached[q] && island[q] == usize::MAX {
                        island[q] = id;
                        group.push(q);
                    }
                }
                i += 1;
            }
            islands.push(group);
        }
        let rooms: Vec<_> = (book.rooms.iter())
            .filter(|r| r.node == scope.node)
            .collect();
        let names = (rooms.iter())
            .map(|r| {
                let slug = r.leaf.rsplit('/').next().unwrap_or_default();
                let name = slug.splitn(3, '-').nth(2).unwrap_or(slug);
                (r.file.room, name.replace('-', " "))
            })
            .collect();
        let level = &parts.floor.level;
        let checks = (rooms.iter())
            .flat_map(|r| &r.file.check)
            .filter_map(|c| Some((c.name.clone(), level.placement(c.hash).ok()?.pose.at)))
            .collect();
        let mut marks = landmarks(romfs, game, &map, &book)?;
        // A shutter or a door between rooms, which the landmarks leave out
        // where it asks nothing of Link.
        let doors = (level.placed.iter())
            .filter(|p| p.name.contains("Shutter_") || p.name.contains("Door"))
            .filter(|p| !marks.iter().any(|m| m.at == p.pose.at))
            .map(|p| Landmark {
                id: p.hash.map(|h| h.to_string()).unwrap_or_default(),
                sort: Sort::Door,
                name: p.name.clone(),
                needs: String::new(),
                at: p.pose.at,
                floor: None,
                links: vec![],
            });
        marks.extend(doors.collect::<Vec<_>>());
        Ok(Self {
            parts,
            room,
            reached,
            islands,
            names,
            checks,
            marks,
        })
    }

    /// Part `p`'s room in words: `room 4 (basement)`.
    fn room_of(&self, p: usize) -> String {
        match self.room[p] {
            Some(r) => match self.names.get(&r) {
                Some(name) => format!("room {r} ({name})"),
                None => format!("room {r}"),
            },
            None => "no room".to_owned(),
        }
    }

    /// Part `p`'s spot: the middle of its largest zone.
    fn spot(&self, p: usize) -> [f32; 3] {
        let zones = &self.parts.floor.zones;
        (0..zones.len())
            .filter(|&z| self.parts.part[z] == p)
            .max_by(|&a, &b| zones[a].area.total_cmp(&zones[b].area))
            .map_or([0.0; 3], |z| zones[z].label)
    }

    /// What stands in part `p`: its checks by name, then its landmarks.
    fn holds(&self, p: usize) -> Vec<String> {
        let at = |x: [f32; 3]| self.parts.at(x) == Some(p);
        let checks = (self.checks.iter())
            .filter(|(_, x)| at(*x))
            .map(|(n, _)| format!("\"{n}\""));
        let marks = (self.marks.iter())
            .filter(|m| at(m.at))
            .map(|m| format!("{} {}", sort(m.sort), words(&m.name)));
        checks.chain(marks).collect()
    }

    /// Part `p` in a player's words: its room, its floor's height, and
    /// the check or landmark nearest its middle.
    fn say(&self, p: usize) -> String {
        let at = self.spot(p);
        let named = (self.checks.iter().map(|(n, x)| (format!("\"{n}\""), *x))).chain(
            (self.marks.iter()).map(|m| (format!("{} {}", sort(m.sort), words(&m.name)), m.at)),
        );
        let near = named
            .map(|(n, x)| (dist(x, at), n))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(String::new(), |(_, n)| format!(", near {n}"));
        format!("{}, floor at y {:.1}{near}", self.room_of(p), at[1])
    }

    /// Each face's middle with its part.
    fn faces(&self) -> Vec<(usize, [f32; 3])> {
        let graph = self.parts.floor.level.graph();
        (self.parts.floor.zone.iter().enumerate())
            .filter_map(|(f, z)| Some((self.parts.part[(*z)?], graph.centers[f])))
            .collect()
    }
}

fn sort(s: Sort) -> &'static str {
    match s {
        Sort::Door => "door",
        Sort::Hookshot => "hook target",
        Sort::Climb => "climb spot",
        Sort::Crawl => "crawl hole",
        Sort::Water => "water",
        Sort::Hidden => "hidden skulltula",
        Sort::Obstacle => "obstacle",
        Sort::Switch => "switch",
    }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Prints `place`'s gap list at the child's reach or the adult's.
pub(super) fn gaps(romfs: &Romfs, game: &Path, place: &str, child: bool) -> Result<()> {
    let g = Gaps::of(romfs, game, place, child)?;
    let held: Vec<&Vec<usize>> = (g.islands.iter())
        .filter(|i| i.iter().any(|&p| !g.holds(p).is_empty()))
        .collect();
    let unreached = g.reached.iter().filter(|r| !**r).count();
    println!(
        "{place} at the {} reach: {} parts, {} reached, {unreached} unreached, {} islands, {} hold something",
        if child { "child's" } else { "adult's" },
        g.parts.count,
        g.parts.count - unreached,
        g.islands.len(),
        held.len()
    );
    println!(
        "(exits are left out; {} islands hold nothing and are not listed)",
        g.islands.len() - held.len()
    );
    let faces = g.faces();
    let island_of: BTreeMap<usize, usize> = (g.islands.iter().enumerate())
        .flat_map(|(i, ps)| ps.iter().map(move |&p| (p, i)))
        .collect();
    let joined: BTreeSet<(usize, usize)> = (g.parts.links.iter())
        .map(|l| (g.parts.part[l.from], g.parts.part[l.to]))
        .collect();
    let mut blocks: Vec<((u32, i32), String)> = vec![];
    for ps in held {
        let me = island_of[&ps[0]];
        let low = ps.iter().map(|&p| g.spot(p)[1]).fold(f32::MAX, f32::min);
        let first = ps
            .iter()
            .filter_map(|&p| g.room[p])
            .min()
            .unwrap_or(u32::MAX);
        let mut out = format!("island in {}, {} parts\n", g.room_of(ps[0]), ps.len());
        let mut rooms: Vec<usize> = ps.clone();
        rooms.sort_by(|&a, &b| g.spot(a)[1].total_cmp(&g.spot(b)[1]));
        for &p in &rooms {
            out += &format!("  part: {}\n", g.say(p));
            for h in g.holds(p) {
                out += &format!("    holds {h}\n");
            }
        }
        // Its nearest approaches: the closest face of each other part.
        let mine: Vec<[f32; 3]> = (faces.iter())
            .filter(|(p, _)| ps.contains(p))
            .map(|(_, x)| *x)
            .collect();
        let mut best: BTreeMap<usize, (f32, [f32; 3], [f32; 3])> = BTreeMap::new();
        for (q, x) in faces.iter().filter(|(q, _)| island_of.get(q) != Some(&me)) {
            for m in &mine {
                let d = dist(*m, *x);
                if best.get(q).is_none_or(|b| d < b.0) {
                    best.insert(*q, (d, *m, *x));
                }
            }
        }
        // The nearest reached part, then the nearest of another island.
        let nearest = |reached: bool| {
            (best.iter())
                .filter(|(q, _)| g.reached[**q] == reached)
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
                .map(|(q, b)| (*q, *b))
        };
        for (q, (_, m, x)) in [nearest(true), nearest(false)].into_iter().flatten() {
            let rise = m[1] - x[1];
            let side = match rise {
                r if r > 0.3 => "the island is higher",
                r if r < -0.3 => "the approach is higher",
                _ => "level",
            };
            let whose = match (g.reached[q], g.holds(q).is_empty()) {
                (true, _) => "reached",
                (false, false) => "another island",
                (false, true) => "another island, holding nothing",
            };
            out += &format!(
                "  approach from {} [{whose}]: {:.1} m across, {rise:+.1} m, {side}\n",
                g.say(q),
                flat(m, x)
            );
            let used = ps.iter().any(|&p| joined.contains(&(q, p)));
            let mut by: Vec<&Landmark> = (g.marks.iter())
                .filter(|k| !matches!(k.sort, Sort::Hidden | Sort::Switch))
                .filter(|k| flat(k.at, m).min(flat(k.at, x)) <= NEAR)
                .collect();
            by.dedup_by(|a, b| a.sort == b.sort && a.name == b.name);
            for k in by {
                let how = if used { "used" } else { "unused" };
                let needs = match k.needs.is_empty() {
                    true => String::new(),
                    false => format!(" ({})", k.needs),
                };
                out += &format!(
                    "    {how} {} {}{needs}, {:.1} m from it\n",
                    sort(k.sort),
                    words(&k.name),
                    flat(k.at, m).min(flat(k.at, x))
                );
            }
        }
        blocks.push(((first, (low * 10.0) as i32), out));
    }
    blocks.sort_by_key(|(k, _)| *k);
    for (_, b) in blocks {
        println!("\n{b}");
    }
    println!("\nreached:");
    let mut reached: Vec<usize> = (0..g.parts.count).filter(|&p| g.reached[p]).collect();
    reached
        .sort_by(|&a, &b| (g.room[a].cmp(&g.room[b])).then(g.spot(a)[1].total_cmp(&g.spot(b)[1])));
    for p in reached {
        let holds = g.holds(p);
        let holds = match holds.is_empty() {
            true => String::new(),
            false => format!(": {}", holds.join("; ")),
        };
        println!("  {}{holds}", g.say(p));
    }
    let crawls = (g.parts.links.iter())
        .filter(|l| l.via == Via::Crawl)
        .count();
    println!("\n(the engine's crawl links: {crawls})");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Deku Tree's tally adds up: reached and unreached make every
    /// part, and the islands hold every unreached part once.
    #[test]
    fn the_deku_trees_tally_adds_up() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let g = Gaps::of(&romfs, game, "deku-tree", true).unwrap();
        let reached = g.reached.iter().filter(|r| **r).count();
        assert!(reached > 0);
        let unreached: BTreeSet<usize> = (0..g.parts.count).filter(|&p| !g.reached[p]).collect();
        assert_eq!(reached + unreached.len(), g.parts.count);
        let mut islanded: Vec<usize> = g.islands.iter().flatten().copied().collect();
        islanded.sort_unstable();
        assert_eq!(islanded, unreached.into_iter().collect::<Vec<_>>());
    }
}
