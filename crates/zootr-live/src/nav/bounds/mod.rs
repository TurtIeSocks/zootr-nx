//! `zootr dev where`: whether Link stands in bounds (dev where spec). What
//! is under him, the room file part that floor is in, whether logic
//! reaches that part, and whether he's in the abyss, judged into one
//! verdict. Everything but the reads of the running game works offline.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::Level;
use super::floors::Round;
use super::graph::Graph;
use super::shape::{Part as ShapePart, Solid, hull, inside, place, solid, solids_by, tight};
use crate::dev::Dev;
use crate::entrances::DUNGEONS;
use crate::gamedata::GameData;
use crate::known::{Name, actor, flag};
use crate::live::Memory;
use crate::rules::rooms::{Key, MAIN, Room, part_of, room_part, spot};
use crate::rules::{Book, Ctx, Have};
use crate::warp::Placement;
use crate::world::Era;

pub(crate) mod parts;
use parts::{Part, Seed};

/// How far below Link his floor may be, in m: past it he's falling or
/// over nothing.
const BELOW: f32 = 3.0;
/// How far above his feet a floor still counts as his, in m: a read lags
/// a step up, and a warp sinks him a little.
const ABOVE: f32 = 0.5;
/// How far Link moves between two reads [`TICK`] apart once he's still,
/// in m.
const STILL: f32 = 0.05;
const TICK: Duration = Duration::from_millis(100);
/// How long a warp's fall or float may take before he's read anyway.
pub(crate) const SETTLE: Duration = Duration::from_secs(3);
/// How far over his floor Link's feet may read once he's settled, in m:
/// higher, he stands on something the map's floors don't hold (a wall's
/// rim) or is still in the air.
const STAND: f32 = 0.6;
/// How far from the navmesh's edge Link still stands on its floor, in m:
/// a chest's half width and the navmesh's 0.4 m margin round it.
const EDGE: f32 = 1.5;
/// An obstacle thinner than this, in m, is a gate Link passes when it
/// opens (a shutter), not a block he could stand inside.
const GATE: f32 = 1.0;
/// What a cracked wall or floor is named for. Once broken it stays open,
/// so Link inside its footprint stands where it was.
const CRACK: &str = "Crack";

/// An obstacle's part as tight as its shape says ([`shape::tight`]),
/// unless it's a gate or a crack.
fn obstacle(part: &ShapePart, placed: &Placement) -> Option<Obstacle> {
    let wide = |i: usize| (part.max[i] - part.min[i]) * placed.pose.scale[i];
    let stays = !placed.name.contains(CRACK);
    (stays && wide(0).min(wide(2)) >= GATE).then(|| Obstacle {
        solid: tight(part, placed),
        corners: part
            .points
            .iter()
            .map(|&p| place(p, &placed.pose))
            .collect(),
    })
}

/// An obstacle the navmesh runs under: its part's solid, and its
/// polytope's corners in the world, none for a box.
struct Obstacle {
    solid: Solid,
    corners: Vec<[f32; 3]>,
}

impl Obstacle {
    /// Whether Link with his feet at `p` stands inside it: within its
    /// height, and inside its cut at his waist ([`ABOVE`] over his feet).
    /// A rock's base spreads wider than its middle, and Link stopped
    /// against it stands over that base.
    fn holds(&self, p: [f32; 3]) -> bool {
        let s = &self.solid;
        if p[1] < s.low - ABOVE || p[1] >= s.high - ABOVE || !s.holds([p[0], p[2]]) {
            return false;
        }
        if self.corners.is_empty() {
            return true;
        }
        let waist = p[1] + ABOVE;
        let mut cut = vec![];
        for (i, a) in self.corners.iter().enumerate() {
            for b in &self.corners[i..] {
                if (a[1] - waist) * (b[1] - waist) > 0.0 {
                    continue;
                }
                let d = b[1] - a[1];
                let t = if d == 0.0 { 0.0 } else { (waist - a[1]) / d };
                cut.push([a[0] + t * (b[0] - a[0]), a[2] + t * (b[2] - a[2])]);
            }
        }
        cut.len() >= 3 && inside(&hull(cut), [p[0], p[2]])
    }
}

/// The abyss box: a void filler under a pit.
const ABYSS: &Name = actor::OBJ_ABYSS_A_01;
/// An abyss box in its own space: a 100 m square, all of it under its
/// placement. Its physics is a dummy, so no shape says so: its model's
/// bounds do (the atlas's reading of its pack).
const ABYSS_BOX: ShapePart = ShapePart {
    kind: String::new(),
    min: [-50.0, -100.0, -50.0],
    max: [50.0, 0.0, 50.0],
    points: Vec::new(),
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
pub fn rooms_on<'b>(book: &'b Book, map: &str) -> Vec<&'b Room> {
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

/// Each of `graph`'s faces' part of `rooms` (those [`rooms_on`] `level`'s
/// map), as [`parts::label`] spreads them from [`seeds`].
pub fn labels(
    romfs: &Romfs,
    level: &Level,
    graph: &Graph,
    rooms: &[&Room],
) -> Result<Vec<Option<(u32, Key)>>> {
    let area = rooms.iter().find(|r| r.node == level.map);
    let numbered = match area {
        Some(_) => Default::default(),
        None => crate::warp::rooms_in(romfs, &level.map)?,
    };
    let seeds = seeds(graph, level, rooms, &numbered);
    Ok(parts::label(graph, &seeds, area.map(|r| r.file.room)))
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
    /// The obstacles the navmesh runs under, as tight as their shapes go.
    obstacles: Vec<Obstacle>,
}

impl<'l> Sight<'l> {
    /// `level` judged against `book`'s room files with Link holding
    /// `have`.
    pub fn of(romfs: &Romfs, level: &'l Level, book: &Book, have: &Have) -> Result<Self> {
        let mut sight = Self::physical(romfs, level)?;
        let rooms = rooms_on(book, &level.map);
        sight.parts = labels(romfs, level, &sight.graph, &rooms)?;
        let era = if level.child { Era::Child } else { Era::Adult };
        if !rooms.is_empty() {
            let ctxs = Ctx::for_checks().at_levels(&book.places, &level.map);
            let mut every = parts::every_item(book, &ctxs, &rooms)?;
            for (item, n) in &have.items {
                *every.items.entry(item.clone()).or_default() += n;
            }
            sight.logic = Some(Logic {
                held: parts::reached(book, &ctxs, &rooms, have, era)?,
                every: parts::reached(book, &ctxs, &rooms, &every, era)?,
            });
        }
        Ok(sight)
    }

    /// `level` judged by its floors, walls, abysses and obstacles alone,
    /// with no room files: as a warp lands, where logic reaching a spot or
    /// not doesn't keep Link from standing there.
    pub fn physical(romfs: &Romfs, level: &'l Level) -> Result<Self> {
        let abysses = (level.placed.iter())
            .filter(|p| p.name == ABYSS.get())
            .map(|p| solid(&ABYSS_BOX, p))
            .collect();
        Ok(Self {
            level,
            obstacles: solids_by(romfs, &level.placed, obstacle)?,
            round: Round::of(&level.walls),
            graph: level.graph(),
            parts: vec![],
            logic: None,
            abysses,
        })
    }

    /// `level` with no room files, abyss or obstacle, as a test judges a
    /// made-up level.
    #[cfg(test)]
    pub(crate) fn bare(level: &'l Level) -> Self {
        Self {
            level,
            graph: level.graph(),
            round: Round::of(&level.walls),
            parts: vec![],
            logic: None,
            abysses: vec![],
            obstacles: vec![],
        }
    }

    /// The level it judges.
    pub fn level(&self) -> &'l Level {
        self.level
    }

    /// Its level's graph.
    pub fn graph(&self) -> &Graph<'l> {
        &self.graph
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

    /// The face whose edge is nearest `p`, within [`EDGE`] of it and at a
    /// floor's height for him (from [`BELOW`] under his feet to [`ABOVE`]
    /// over them), where a collision floor under him lies at the face's
    /// height: the navmesh keeps off walls and obstacles, and Link stands
    /// in that margin beside a chest, on the floor the navmesh covers.
    fn edge(&self, p: [f32; 3]) -> Option<(usize, f32)> {
        let snap = self.graph.nearest_floor(p, EDGE, |_| true)?;
        let h = snap.at[1];
        let height = h <= p[1] + ABOVE && p[1] - h <= BELOW;
        let floor = (self.level.walls.solid.iter())
            .filter(|w| w.ridable)
            .any(|w| {
                w.floors_at(p[0], p[2])
                    .iter()
                    .any(|f| (f - h).abs() <= ABOVE)
            });
        (height && floor).then_some((snap.face, h))
    }

    /// Where `p` stands: what is under it, its face, and its floor's height.
    fn footing(&self, p: [f32; 3]) -> (Under, Option<usize>, Option<f32>) {
        let [x, y, z] = p;
        let under = |face: usize| match self.level.floors.is_none_or(|first| face < first) {
            true => Under::Navmesh,
            false => Under::Collision,
        };
        // A collision floor over the graph's, which the graph left out, is
        // what he stands on: a wall's top, a prop's.
        let raw = self.collision_under(p);
        let below = |h: f32| raw.is_none_or(|r| r <= h + ABOVE);
        let snap = self
            .graph
            .floor_under([x, y + ABOVE, z], BELOW + ABOVE, |_| true);
        if let Some(snap) = snap.filter(|s| below(s.at[1])) {
            return (under(snap.face), Some(snap.face), Some(snap.at[1]));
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
        let within = self.obstacles.iter().find(|o| o.holds(p)).map(|o| &o.solid);
        // Off the navmesh, a floor most rays round meet a wall's back on.
        let inside = face.is_none() && floor.is_some_and(|h| self.round.inside([p[0], h, p[2]]));
        let named = part.map(|(r, k)| room_part(r, k));
        let out = |why: String| Verdict::OutOfBounds(why);
        let over = floor.map(|h| p[1] - h).filter(|&d| d > STAND);
        let verdict = if abyss.is_some() {
            out("in the abyss".into())
        } else if under == Under::Nothing && self.floor_over(p) {
            out("below the floor".into())
        } else if under == Under::Nothing {
            out("nothing under him".into())
        } else if let Some(d) = over {
            out(format!("{d:.1} m over the floor, on nothing the map holds"))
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
            // The navmesh runs under it, as it can go (lifted, broken),
            // but while it stands he's inside it.
            out(format!("inside {}", crate::derive::words(&s.name)))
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
/// What Link holds, every item read in one request.
fn held<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<Have> {
    let key = crate::inventory::held_key(gd)?;
    let items = crate::inventory::held();
    let keys: Vec<_> = items.iter().map(|h| key(h.actor.get())).collect();
    let held = crate::live::nonzero(dev.game(), dev.global(), &keys)?;
    let mut have = Have::default();
    for (h, on) in items.into_iter().zip(held) {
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
    Reader::new(romfs.clone(), game)?.read(dev)
}

/// The verdict's game files read once, and the level of the map Link
/// was last on, kept while he stays there: reading it is most of a verdict.
/// A level is the one [`super::kept`] keeps for that map and age, so a
/// verdict after a warp judges the level the warp built.
pub struct Reader {
    romfs: Romfs,
    game: PathBuf,
    gd: GameData,
    book: Book,
    level: Mutex<Option<(String, bool, Arc<Level>)>>,
}

impl Reader {
    pub fn new(romfs: Romfs, game: &Path) -> Result<Self> {
        Ok(Self {
            gd: GameData::load(&romfs)?,
            book: Book::load()?,
            romfs,
            game: game.to_owned(),
            level: Mutex::default(),
        })
    }

    /// The game files it reads.
    pub fn romfs(&self) -> &Romfs {
        &self.romfs
    }

    /// The dump's path it was given.
    pub fn game(&self) -> &Path {
        &self.game
    }

    /// The game files and the dump's path, as the library's verbs take
    /// them.
    pub fn files(&self) -> (&Romfs, &Path) {
        (&self.romfs, &self.game)
    }

    /// [`read`], with what it read before.
    pub fn read<M: Memory>(&self, dev: &Dev<M>) -> Result<Where> {
        let at = settled(dev)?;
        let state = dev.state()?;
        let have = self.have(dev)?;
        self.judged(&state.map, state.child, &have, at)
    }

    /// What Link holds.
    pub fn have<M: Memory>(&self, dev: &Dev<M>) -> Result<Have> {
        held(dev, &self.gd)
    }

    /// The verdict on Link at `at`, on `map` as a child or not, holding
    /// `have`.
    pub fn judged(&self, map: &str, child: bool, have: &Have, at: [f32; 3]) -> Result<Where> {
        let mut last = self.level.lock().unwrap_or_else(|e| e.into_inner());
        if !last
            .as_ref()
            .is_some_and(|(m, c, _)| m == map && *c == child)
        {
            let read = super::kept::floored_off(&self.romfs, &self.game, map, child)?;
            *last = Some((map.to_owned(), child, read));
        }
        let (.., level) = last.as_ref().expect("kept above");
        Ok(Sight::of(&self.romfs, level, &self.book, have)?.at(at))
    }
}

/// Where Link stands once he's still: a warp sets him down over the
/// floor or the water and he falls or floats from there, so the spot
/// asked for isn't where he ends. Two reads [`TICK`] apart within
/// [`STILL`] of each other, or the last read after [`SETTLE`].
pub fn settled<M: Memory>(dev: &Dev<M>) -> Result<[f32; 3]> {
    let start = Instant::now();
    let mut at = dev.link()?;
    loop {
        std::thread::sleep(TICK);
        let now = dev.link()?;
        if super::graph::dist(at, now) <= STILL || start.elapsed() >= SETTLE {
            return Ok(now);
        }
        at = now;
    }
}

/// A command's answer, with the verdict on where Link stands after it
/// when that isn't in bounds, or the command asked for it.
#[derive(Serialize)]
pub struct Followed<T> {
    #[serde(flatten)]
    pub report: T,
    #[serde(rename = "where", skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
}

impl<T: fmt::Display> fmt::Display for Followed<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.report)?;
        match &self.verdict {
            Some(verdict) => write!(f, "\n{verdict}"),
            None => Ok(()),
        }
    }
}

/// `report` with the verdict after it when that isn't in bounds, or
/// `always`. A failed read is said, not an error: the command already ran.
pub fn after<M: Memory, T>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    report: T,
    always: bool,
) -> Followed<T> {
    let verdict = crate::dev::timing::timed("where", || match read(dev, romfs, game) {
        Ok(w) if w.verdict.is_in() && !always => None,
        Ok(w) => Some(w.verdict),
        Err(e) => Some(unread(&e)),
    });
    Followed { report, verdict }
}

/// The verdict when where Link stands couldn't be read: said, not an
/// error, after a command that already ran.
pub fn unread(e: &anyhow::Error) -> Verdict {
    Verdict::Unknown(format!("where: {e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_hands_back_the_dump_it_was_given() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let reader = Reader::new(romfs.clone(), game).unwrap();
        assert_eq!(reader.game(), game);
        let path = crate::gamedata::PATH;
        assert_eq!(
            reader.romfs().read(path).unwrap(),
            romfs.read(path).unwrap()
        );
    }

    #[test]
    fn a_verdict_reads_in_words_and_json() {
        let out = Verdict::OutOfBounds("in the abyss".into());
        assert_eq!(out.to_string(), "out of bounds (in the abyss)");
        assert_eq!(Verdict::InBounds.to_string(), "in bounds");
        assert_eq!(
            serde_json::to_string(&out).unwrap(),
            r#"{"verdict":"out_of_bounds","why":"in the abyss"}"#
        );
    }

    fn gone() -> super::super::went::Gone {
        use super::super::went::{Done, Gone, Reason, Went};
        Gone {
            went: Went {
                result: Done::GaveUp,
                reason: Some(Reason::NoRoute),
                secs: 3.1,
                legs: 2,
                left: Some(4.5),
            },
            breach: None,
            used: None,
            climb: false,
        }
    }

    fn moved() -> super::super::shove::Moved {
        use super::super::shove::{Contact, Moved};
        Moved {
            hour: 3,
            secs: 1.5,
            expected: 4.0,
            moved: 0.1,
            contact: Contact::Free,
            link: [1.0, 2.0, 3.0],
            on_mesh: true,
            there: None,
        }
    }

    const GONE_TEXT: &str = "gave up (no route), 3.1 s, 2 legs, 4.5 m left";
    const MOVED_TEXT: &str =
        "3:00 for 1.5 s: free, moved 0.1 of 4.0 m, now at 1.0,2.0,3.0, on the mesh";
    /// Each answer's JSON as the old route printed it with a verdict:
    /// parsed back, so with sorted keys.
    const GONE_OLD: &str =
        r#"{"left":4.5,"legs":2,"reason":"no route","result":"gave up","secs":3.1,"where":WHERE}"#;
    const MOVED_OLD: &str = r#"{"expected":4.0,"hour":3,"link":[1.0,2.0,3.0],"moved":0.1,"on_mesh":true,"secs":1.5,"there":null,"verdict":"free","where":WHERE}"#;

    fn followed<T>(report: T, verdict: Option<Verdict>) -> Followed<T> {
        Followed { report, verdict }
    }

    /// `report` after each verdict, as text and as JSON, and the JSON the
    /// old route printed, with its `WHERE` filled in.
    fn check<T: Serialize + fmt::Display>(
        make: impl Fn() -> T,
        text: &str,
        old: &str,
        json: [&str; 3],
    ) {
        let verdicts = [
            (Verdict::InBounds, "in bounds", r#"{"verdict":"in_bounds"}"#),
            (
                Verdict::OutOfBounds("in the abyss".into()),
                "out of bounds (in the abyss)",
                r#"{"verdict":"out_of_bounds","why":"in the abyss"}"#,
            ),
            (
                Verdict::Unknown("where: no game".into()),
                "unknown (where: no game)",
                r#"{"verdict":"unknown","why":"where: no game"}"#,
            ),
        ];
        for ((verdict, line, tag), json) in verdicts.into_iter().zip(json) {
            let answer = followed(make(), Some(verdict));
            assert_eq!(answer.to_string(), format!("{text}\n{line}"));
            let printed = serde_json::to_string(&answer).unwrap();
            assert_eq!(printed, json);
            let old: serde_json::Value = serde_json::from_str(&old.replace("WHERE", tag)).unwrap();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&printed).unwrap(),
                old
            );
        }
        // With no verdict to show, the answer alone, byte for byte.
        let alone = followed(make(), None);
        assert_eq!(alone.to_string(), text);
        assert_eq!(
            serde_json::to_string(&alone).unwrap(),
            serde_json::to_string(&make()).unwrap()
        );
    }

    #[test]
    fn a_walk_and_a_push_take_the_verdict_after_them_in_text_and_json() {
        check(
            gone,
            GONE_TEXT,
            GONE_OLD,
            [
                r#"{"result":"gave up","reason":"no route","secs":3.1,"legs":2,"left":4.5,"where":{"verdict":"in_bounds"}}"#,
                r#"{"result":"gave up","reason":"no route","secs":3.1,"legs":2,"left":4.5,"where":{"verdict":"out_of_bounds","why":"in the abyss"}}"#,
                r#"{"result":"gave up","reason":"no route","secs":3.1,"legs":2,"left":4.5,"where":{"verdict":"unknown","why":"where: no game"}}"#,
            ],
        );
        check(
            moved,
            MOVED_TEXT,
            MOVED_OLD,
            [
                r#"{"hour":3,"secs":1.5,"expected":4.0,"moved":0.1,"verdict":"free","link":[1.0,2.0,3.0],"on_mesh":true,"there":null,"where":{"verdict":"in_bounds"}}"#,
                r#"{"hour":3,"secs":1.5,"expected":4.0,"moved":0.1,"verdict":"free","link":[1.0,2.0,3.0],"on_mesh":true,"there":null,"where":{"verdict":"out_of_bounds","why":"in the abyss"}}"#,
                r#"{"hour":3,"secs":1.5,"expected":4.0,"moved":0.1,"verdict":"free","link":[1.0,2.0,3.0],"on_mesh":true,"there":null,"where":{"verdict":"unknown","why":"where: no game"}}"#,
            ],
        );
    }

    /// A polytope stands by its cut at Link's waist, not its bounds': a
    /// spot in its bounds' corner is outside it, and so is one over its
    /// wide base. A thin gate is no obstacle.
    #[test]
    fn an_obstacle_stands_by_its_cut_at_his_waist() {
        let placed = |at: [f32; 3]| Placement {
            name: "FakeRock".into(),
            hash: None,
            label: None,
            pose: crate::warp::Pose {
                at,
                rotate: [0.0; 3],
                scale: [1.0; 3],
            },
            presence: None,
        };
        // A pyramid: a 4 m square base at 0, its tip 2 m up.
        let rock = ShapePart {
            kind: "Polytope".into(),
            min: [-2.0, 0.0, -2.0],
            max: [2.0, 2.0, 2.0],
            points: vec![
                [2.0, 0.0, 2.0],
                [2.0, 0.0, -2.0],
                [-2.0, 0.0, 2.0],
                [-2.0, 0.0, -2.0],
                [0.0, 2.0, 0.0],
            ],
        };
        let o = obstacle(&rock, &placed([10.0, 0.0, 0.0])).unwrap();
        assert!(o.holds([10.2, 0.0, 0.2]));
        // Over the base 1.8 m out: its cut at 0.5 m reaches 1.5 m.
        assert!(o.solid.holds([11.8, 0.0]) && !o.holds([11.8, 0.0, 0.0]));
        let gate = ShapePart {
            min: [-1.5, 0.0, -0.25],
            max: [1.5, 4.0, 0.25],
            points: vec![],
            ..rock
        };
        assert!(obstacle(&gate, &placed([0.0; 3])).is_none());
    }
}

#[cfg(test)]
mod harness;
