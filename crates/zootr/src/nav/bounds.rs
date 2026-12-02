//! `zootr dev where`: whether Link stands in bounds (dev where spec). What
//! is under him, the room file part that floor is in, whether logic
//! reaches that part, and whether he's in the abyss, judged into one
//! verdict. Everything but the reads of the running game works offline.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::Level;
use super::floors::Round;
use super::graph::Graph;
use super::shape::{Part as ShapePart, Solid, solid};
use crate::dev::Dev;
use crate::entrances::DUNGEONS;
use crate::known::{Name, actor, flag};
use crate::live::Memory;
use crate::rules::rooms::{MAIN, Room, part_of, room_part, spot};
use crate::rules::{Book, Ctx, Have};
use crate::world::Era;

pub(crate) mod parts;
use parts::{Part, Seed};

/// How far below Link his floor may be, in m: past it he's falling or
/// over nothing.
const BELOW: f32 = 3.0;
/// How far above his feet a floor still counts as his, in m: a read lags
/// a step up, and a warp sinks him a little.
const ABOVE: f32 = 0.5;
/// How far flat from the navmesh's edge Link still stands on its floor,
/// in m.
const EDGE: f32 = 1.0;
/// The abyss box: a void filler under a pit.
const ABYSS: &Name = actor::OBJ_ABYSS_A_01;
/// An abyss box in its own space: a 100 m square, all of it under its
/// placement. Its physics is a dummy, so no shape says so: its model's
/// bounds do (the atlas's reading of its pack).
const ABYSS_BOX: ShapePart = ShapePart {
    kind: String::new(),
    min: [-50.0, -100.0, -50.0],
    max: [50.0, 0.0, 50.0],
};

/// What is under Link.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under {
    Navmesh,
    /// A collision mesh's floor the navmesh leaves out.
    Collision,
    /// Water he swims in.
    Water,
    Nothing,
}

said!(Under {
    Navmesh => "navmesh",
    Collision => "collision floor",
    Water => "water",
    Nothing => "nothing",
});

/// Whether logic reaches the part under Link.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    /// With the items he holds now.
    Held,
    /// Only with more items.
    More,
    Never,
}

said!(Reach {
    Held => "with what he holds",
    More => "with more items",
    Never => "never",
});

/// The verdict on where Link stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "verdict", content = "why", rename_all = "snake_case")]
pub enum Verdict {
    InBounds,
    OutOfBounds(String),
    Unknown(String),
}

impl Verdict {
    pub fn is_in(&self) -> bool {
        *self == Verdict::InBounds
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Verdict::InBounds => write!(f, "in bounds"),
            Verdict::OutOfBounds(why) => write!(f, "out of bounds ({why})"),
            Verdict::Unknown(why) => write!(f, "unknown ({why})"),
        }
    }
}

/// `dev where`'s answer.
#[derive(Clone, Debug, Serialize)]
pub struct Where {
    pub map: String,
    /// `x,y,z`, to 0.1 m.
    pub at: String,
    pub child: bool,
    pub under: Under,
    /// The part, as a room file writes it (`12`, `12b`).
    pub part: Option<String>,
    pub reach: Option<Reach>,
    /// The abyss box he's in, by its placement hash.
    pub abyss: Option<u64>,
    #[serde(flatten)]
    pub verdict: Verdict,
}

impl fmt::Display for Where {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let age = if self.child { "child" } else { "adult" };
        write!(f, "{} in {} as {age}, on {}", self.at, self.map, self.under)?;
        if let Some(part) = &self.part {
            write!(f, ", part {part}")?;
        }
        if let Some(reach) = self.reach {
            write!(f, ", logic reaches it {reach}")?;
        }
        write!(f, "\n{}", self.verdict)
    }
}

/// The room files on `map`: an area map's own, or its dungeon's.
pub(crate) fn rooms_on<'b>(book: &'b Book, map: &str) -> Vec<&'b Room> {
    let dungeon = |node: &str| {
        DUNGEONS.iter().any(|d| d.node.get() == node)
            && map
                .strip_prefix(node)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    };
    (book.rooms.iter())
        .filter(|r| r.node == map || dungeon(&r.node))
        .collect()
}

/// Where each part of `rooms` stands on `level`'s floor: each `[[part]]`'s
/// spot, each arrival's start, each check's placement, and, as a guess,
/// each placement the game numbers a room for (`numbered`).
fn seeds(
    graph: &Graph,
    level: &Level,
    rooms: &[&Room],
    numbered: &std::collections::HashMap<u64, u32>,
) -> Vec<Seed> {
    let mut out = vec![];
    let mut seed = |at: [f32; 3], part: Part, head: f32| {
        if let Some(snap) = graph.locate(at) {
            out.push(Seed {
                face: snap.face,
                part,
                head,
            });
        }
    };
    for r in rooms {
        let room = r.file.room;
        for p in &r.file.part {
            seed(p.at.0, (room, p.key), 0.0);
        }
        for p in &level.placed {
            let label = p
                .label
                .as_deref()
                .filter(|_| p.name == flag::START_POS.get());
            let arrival = label.map(|l| spot(&level.map, l));
            for a in r.file.arrival.iter().filter(|a| Some(a.hash) == arrival) {
                seed(p.pose.at, (room, part_of(a.part)), 0.0);
            }
            for c in r.file.check.iter().filter(|c| Some(c.hash) == p.hash) {
                seed(p.pose.at, (room, part_of(c.part)), 0.0);
            }
            if p.hash.and_then(|h| numbered.get(&h)) == Some(&room) {
                seed(p.pose.at, (room, MAIN), parts::NUMBERED);
            }
        }
    }
    out
}

/// What logic reaches on a map: with what Link holds, and with every item.
struct Logic {
    held: BTreeSet<Part>,
    every: BTreeSet<Part>,
}

/// A map read for judging spots on it at one age.
pub struct Sight<'l> {
    level: &'l Level,
    graph: Graph<'l>,
    round: Round<'l>,
    parts: Vec<Option<Part>>,
    logic: Option<Logic>,
    abysses: Vec<Solid>,
}

/// `map`'s level as derive reads it, its collision floors added, for
/// Link a child or not.
pub fn level(romfs: &Romfs, game: &Path, map: &str, child: bool) -> Result<Level> {
    let mut level = Level::of(romfs, game, map)?;
    level.child = child;
    level.with_floors(romfs, &[])
}

impl<'l> Sight<'l> {
    /// `level` judged against `book`'s room files with Link holding
    /// `have`.
    pub(crate) fn of(romfs: &Romfs, level: &'l Level, book: &Book, have: &Have) -> Result<Self> {
        let graph = level.graph();
        let rooms = rooms_on(book, &level.map);
        let area = rooms.iter().find(|r| r.node == level.map);
        let numbered = match area {
            Some(_) => Default::default(),
            None => crate::warp::rooms_in(romfs, &level.map)?,
        };
        let seeds = seeds(&graph, level, &rooms, &numbered);
        let parts = parts::label(&graph, &seeds, area.map(|r| r.file.room));
        let era = if level.child { Era::Child } else { Era::Adult };
        let logic = match rooms.is_empty() {
            true => None,
            false => {
                let ctx = Ctx::for_checks();
                let mut every = parts::every_item(book, &ctx, &rooms)?;
                for (item, n) in &have.items {
                    *every.items.entry(item.clone()).or_default() += n;
                }
                Some(Logic {
                    held: parts::reached(book, &ctx, &rooms, have, era)?,
                    every: parts::reached(book, &ctx, &rooms, &every, era)?,
                })
            }
        };
        let abysses = (level.placed.iter())
            .filter(|p| p.name == ABYSS.get())
            .map(|p| solid(&ABYSS_BOX, p))
            .collect();
        Ok(Self {
            level,
            round: Round::of(&level.walls),
            graph,
            parts,
            logic,
            abysses,
        })
    }

    /// The highest collision floor under `p`, within reach of his feet.
    fn collision_under(&self, [x, y, z]: [f32; 3]) -> Option<f32> {
        (self.level.walls.solid.iter())
            .filter(|w| w.ridable)
            .flat_map(|w| w.floors_at(x, z))
            .filter(|&h| h <= y + ABOVE && y - h <= BELOW)
            .max_by(f32::total_cmp)
    }

    /// Whether any floor, navmesh or collision, lies over `p`.
    fn floor_over(&self, [x, y, z]: [f32; 3]) -> bool {
        let high = [x, y + 1000.0, z];
        let mesh = (self.graph.floor_under(high, 1000.0 - ABOVE, |_| true)).is_some();
        let walls = (self.level.walls.solid.iter())
            .filter(|w| w.ridable)
            .any(|w| w.floors_at(x, z).iter().any(|&h| h > y + ABOVE));
        mesh || walls
    }

    /// The face whose edge is nearest `p`, within [`EDGE`] flat of it and
    /// [`ABOVE`] of its height: the navmesh keeps 0.4 m off a wall or an
    /// obstacle, and Link stands in that margin beside a chest.
    fn edge(&self, p: [f32; 3]) -> Option<(usize, f32)> {
        let snap = self.graph.nearest_floor(p, EDGE, |_| true)?;
        ((snap.at[1] - p[1]).abs() <= ABOVE).then_some((snap.face, snap.at[1]))
    }

    /// Where `p` stands: what is under it, its face, and its floor's height.
    fn footing(&self, p: [f32; 3]) -> (Under, Option<usize>, Option<f32>) {
        let [x, y, z] = p;
        let under = |face: usize| match self.level.floors.is_none_or(|first| face < first) {
            true => Under::Navmesh,
            false => Under::Collision,
        };
        let raw = self.collision_under(p);
        if let Some(snap) = self
            .graph
            .floor_under([x, y + ABOVE, z], BELOW + ABOVE, |_| true)
        {
            // A collision floor over the graph's, which the graph left
            // out, is what he stands on: a wall's top, a prop's.
            return match raw.filter(|&h| h > snap.at[1] + ABOVE) {
                Some(h) => (Under::Collision, None, Some(h)),
                None => (under(snap.face), Some(snap.face), Some(snap.at[1])),
            };
        }
        if let Some((face, h)) = self.edge(p) {
            return (under(face), Some(face), Some(h));
        }
        if let Some(h) = raw {
            return (Under::Collision, None, Some(h));
        }
        if self.graph.in_water(p) {
            let face = self.graph.locate(p).map(|s| s.face);
            return (Under::Water, face, None);
        }
        (Under::Nothing, None, None)
    }

    /// The verdict on Link standing at `p`.
    pub fn at(&self, p: [f32; 3]) -> Where {
        let (under, face, floor) = self.footing(p);
        let part = face.and_then(|f| self.parts.get(f).copied().flatten());
        let reach = self.logic.as_ref().zip(part).map(|(l, part)| {
            match (l.held.contains(&part), l.every.contains(&part)) {
                (true, _) => Reach::Held,
                (false, true) => Reach::More,
                _ => Reach::Never,
            }
        });
        let flat = [p[0], p[2]];
        // A floor the navmesh holds is no abyss, though a box runs over it.
        let abyss = (self.abysses.iter())
            .filter(|_| under != Under::Navmesh)
            .find(|a| a.holds(flat) && p[1] < a.high - ABOVE && p[1] >= a.low)
            .and_then(|a| a.hash);
        // The obstacles the navmesh runs under: a rock Link stands in.
        let within = (self.level.solids.iter())
            .find(|s| s.holds(flat) && p[1] >= s.low - ABOVE && p[1] < s.high - ABOVE);
        // Off the navmesh, a floor most rays round meet a wall's back on.
        let inside = face.is_none() && floor.is_some_and(|h| self.round.inside([p[0], h, p[2]]));
        let named = part.map(|(r, k)| room_part(r, k));
        let out = |why: String| Verdict::OutOfBounds(why);
        let verdict = if abyss.is_some() {
            out("in the abyss".into())
        } else if under == Under::Nothing && self.floor_over(p) {
            out("below the floor".into())
        } else if under == Under::Nothing {
            out("nothing under him".into())
        } else if inside {
            out("inside a wall".into())
        } else if part.is_none() && self.logic.is_some() {
            out(format!("on {under} no part holds"))
        } else if reach == Some(Reach::Never) {
            out(format!(
                "logic never reaches part {}",
                named.as_deref().unwrap_or_default()
            ))
        } else if let Some(s) = within {
            // The navmesh runs under it, as it can go: lifted, broken, open.
            let name = crate::derive::words(&s.name);
            Verdict::Unknown(format!("inside {name}, in bounds once it's gone"))
        } else if self.logic.is_none() {
            Verdict::Unknown(format!("no room files for {}", self.level.map))
        } else if reach == Some(Reach::More) {
            Verdict::Unknown(format!(
                "part {} needs more items",
                named.as_deref().unwrap_or_default()
            ))
        } else {
            Verdict::InBounds
        };
        Where {
            map: self.level.map.clone(),
            at: crate::checks::xyz(p),
            child: self.level.child,
            under,
            part: named,
            reach,
            abyss,
            verdict,
        }
    }
}

/// What Link holds in the running game, as logic counts items: each actor
/// of the inventory grid whose held value is set, and the tiers below it.
fn held<M: Memory>(dev: &Dev<M>, gd: &crate::gamedata::GameData) -> Result<Have> {
    let key = crate::inventory::held_key(gd)?;
    let mut have = Have::default();
    for h in crate::inventory::held() {
        let value = crate::live::read(dev.game(), gd, dev.global(), key(h.actor.get()));
        let on = value.is_ok_and(|v| !matches!(v.as_str(), "false" | "0" | ""));
        if on && !h.ammo {
            have.add(h.actor.get());
            crate::inventory::below(h.actor)
                .iter()
                .for_each(|a| have.add(a.get()));
        }
    }
    Ok(have)
}

/// `dev where`: the verdict on where Link stands in the running game.
pub fn read<M: Memory>(dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Where> {
    let state = dev.state()?;
    let at = dev.link()?;
    let gd = crate::gamedata::GameData::load(romfs)?;
    let have = held(dev, &gd)?;
    let level = level(romfs, game, &state.map, state.child)?;
    let book = Book::load()?;
    Ok(Sight::of(romfs, &level, &book, &have)?.at(at))
}

/// `said`, a command's answer, with the verdict on where Link stands
/// after it when that isn't in bounds: a line, or `where` in its JSON
/// object. A failed read is said, not an error: the command already ran.
pub fn after<M: Memory>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    said: String,
    json: bool,
) -> String {
    let verdict = match read(dev, romfs, game) {
        Ok(w) if w.verdict.is_in() => return said,
        Ok(w) => w.verdict,
        Err(e) => Verdict::Unknown(format!("where: {e:#}")),
    };
    appended(said, &verdict, json)
}

/// `verdict` appended to `said`, as [`after`] says it.
fn appended(said: String, verdict: &Verdict, json: bool) -> String {
    let object = (json.then(|| serde_json::from_str::<serde_json::Value>(&said).ok()))
        .flatten()
        .filter(serde_json::Value::is_object);
    match (object, serde_json::to_value(verdict)) {
        (Some(mut o), Ok(v)) => {
            o["where"] = v;
            o.to_string()
        }
        _ => format!("{said}\n{verdict}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verdict_reads_in_words_and_json() {
        let out = Verdict::OutOfBounds("in the abyss".into());
        assert_eq!(out.to_string(), "out of bounds (in the abyss)");
        assert_eq!(Verdict::InBounds.to_string(), "in bounds");
        assert_eq!(
            serde_json::to_string(&out).unwrap(),
            r#"{"verdict":"out_of_bounds","why":"in the abyss"}"#
        );
        assert_eq!(
            appended("moved".into(), &out, false),
            "moved\nout of bounds (in the abyss)"
        );
        assert_eq!(
            appended(r#"{"legs":2}"#.into(), &out, true),
            r#"{"legs":2,"where":{"verdict":"out_of_bounds","why":"in the abyss"}}"#
        );
    }
}

#[cfg(test)]
mod harness;
