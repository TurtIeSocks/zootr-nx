//! `zootr dev where`: whether Link stands in bounds (dev where spec). What
//! is under him, the room file part that floor is in, whether logic
//! reaches that part, and whether he's in the abyss, judged into one
//! verdict. Everything but the reads of the running game works offline.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::Level;
use super::floors::Round;
use super::graph::Graph;
use super::shape::{Part as ShapePart, Solid, hull, inside, place, solid, solids_by, tight};
use zootr_game::gamedata::GameData;
use zootr_game::known::{ActorName, MapName, actor};
use zootr_game::placed::Placement;
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_logic::rules::rooms::{Key, MAIN, Room, part_of, room_part, spot};
use zootr_logic::rules::{Book, Ctx, Have};

pub(crate) mod parts;
use parts::{Part, Seed};

/// How far below Link his floor may be, in m: past it he's falling or
/// over nothing.
const BELOW: f32 = 3.0;
/// How far above his feet a floor still counts as his, in m: a read lags
/// a step up, and a warp sinks him a little.
const ABOVE: f32 = 0.5;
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

/// An obstacle's part as tight as its shape says ([`super::shape::tight`]),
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
const ABYSS: &ActorName = actor::OBJ_ABYSS_A_01;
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

/// Why a spot on a floor or a water is [`Verdict::Unknown`] when no part of
/// the logic holds it, or it's in one logic never reaches: a gap in the
/// room files and a walled pocket look the same.
const UNLISTED: &str = "logic doesn't list this spot";

impl Verdict {
    pub fn is_in(&self) -> bool {
        *self == Verdict::InBounds
    }

    /// Whether it's unknown because logic doesn't list the spot.
    pub fn is_unlisted(&self) -> bool {
        matches!(self, Verdict::Unknown(why) if why == UNLISTED)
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
pub fn rooms_on<'b>(book: &'b Book, map: &MapName) -> Vec<&'b Room> {
    let dungeon = |node: &str| {
        Dungeon::from_name(node).is_some()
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
                .filter(|_| p.name == actor::START_POS.get());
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
        None => zootr_game::placed::rooms_in(romfs, &level.map)?,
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
    #[cfg(any(test, feature = "fixture"))]
    pub fn bare(level: &'l Level) -> Self {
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

    /// Whether any floor, navmesh or collision, lies over `p`, up to `top`.
    fn floor_over(&self, [x, y, z]: [f32; 3], top: f32) -> bool {
        let over = y + ABOVE;
        let mesh = (self.graph.floor_under([x, top, z], top - over, |_| true)).is_some();
        let walls = (self.level.walls.solid.iter())
            .filter(|w| w.ridable)
            .any(|w| w.floors_at(x, z).iter().any(|&h| h > over && h <= top));
        mesh || walls
    }

    /// Where Link at `p` swims from, when a water holds him: its surface,
    /// as he floats up to it, or `p` with a floor in the way (the ice on
    /// Zora's Domain). Open water holds him at any depth: one with no volume
    /// of its own is only given one, and Lake Hylia's bed lies under it.
    fn afloat(&self, p: [f32; 3]) -> Option<[f32; 3]> {
        (self.level.waters.iter()).find_map(|w| match w.over(p) && !self.floor_over(p, w.surface) {
            true => Some([p[0], w.surface, p[2]]),
            false => w.holds(p).then_some(p),
        })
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
    /// In water off the bottom he swims, and his face is the shore's he can
    /// swim to.
    fn footing(&self, p: [f32; 3]) -> (Under, Option<usize>, Option<f32>) {
        let stood = self.stood(p);
        let near = |&(.., h): &(_, _, f32)| p[1] - h <= STAND;
        let afloat = || self.afloat(p);
        if let Some(from) = (!stood.as_ref().is_some_and(near)).then(afloat).flatten() {
            let shore = self.graph.ashore(from).map(|(snap, _)| snap.face);
            let face = shore.or_else(|| self.graph.locate(p).map(|s| s.face));
            return (Under::Water, face, None);
        }
        stood.map_or((Under::Nothing, None, None), |(under, face, h)| {
            (under, face, Some(h))
        })
    }

    /// The floor under `p`, near enough to hold him: what it is, its face
    /// and its height.
    fn stood(&self, p: [f32; 3]) -> Option<(Under, Option<usize>, f32)> {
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
            return Some((under(snap.face), Some(snap.face), snap.at[1]));
        }
        if let Some((face, h)) = self.edge(p) {
            return Some((under(face), Some(face), h));
        }
        raw.map(|h| (Under::Collision, None, h))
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
        } else if under == Under::Nothing && self.floor_over(p, p[1] + 1000.0) {
            out("below the floor".into())
        } else if under == Under::Nothing {
            out("nothing under him".into())
        } else if let Some(d) = over {
            out(format!("{d:.1} m over the floor, on nothing the map holds"))
        } else if inside {
            out("inside a wall".into())
        } else if let Some(s) = within {
            // The navmesh runs under it, as it can go (lifted, broken),
            // but while it stands he's inside it.
            out(format!("inside {}", zootr_logic::tools::words(&s.name)))
        } else if self.logic.is_none() {
            Verdict::Unknown(format!("no room files for {}", self.level.map))
        } else if part.is_none() || reach == Some(Reach::Never) {
            Verdict::Unknown(UNLISTED.into())
        } else if reach == Some(Reach::More) {
            Verdict::Unknown(format!(
                "part {} needs more items",
                named.as_deref().unwrap_or_default()
            ))
        } else {
            Verdict::InBounds
        };
        Where {
            map: self.level.map.to_string(),
            at: zootr_game::checks::xyz(p),
            child: self.level.child,
            under,
            part: named,
            reach,
            abyss,
            verdict,
        }
    }
}

/// The verdict's game files, read once.
pub struct Reader {
    romfs: Romfs,
    game: PathBuf,
    gd: GameData,
    book: Book,
}

impl Reader {
    pub fn new(romfs: Romfs, game: &Path) -> Result<Self> {
        Ok(Self {
            gd: GameData::load(&romfs)?,
            book: Book::load()?,
            romfs,
            game: game.to_owned(),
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

    /// The game files and the dump's path, as
    /// `zootr-live`'s verbs take them.
    pub fn files(&self) -> (&Romfs, &Path) {
        (&self.romfs, &self.game)
    }

    /// The seed data its items are named by.
    pub fn gamedata(&self) -> &GameData {
        &self.gd
    }

    /// The verdict on Link at `at` in `level`, holding `have`.
    pub fn judged(&self, level: &Level, have: &Have, at: [f32; 3]) -> Result<Where> {
        Ok(Sight::of(&self.romfs, level, &self.book, have)?.at(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::water::Water;

    #[test]
    fn a_reader_hands_back_the_dump_it_was_given() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
        let reader = Reader::new(romfs.clone(), game).unwrap();
        assert_eq!(reader.game(), game);
        let path = zootr_game::gamedata::PATH;
        assert_eq!(
            reader.romfs().read(path).unwrap(),
            romfs.read(path).unwrap()
        );
    }

    /// A lake deeper than the box its water is given, with a slab of ice
    /// over half of it: he swims at any depth, stands on the bed, and under
    /// the ice is in water only as deep as the box.
    #[test]
    fn link_off_the_bottom_of_a_water_swims() {
        use crate::nav::fixture::{mesh, quad};
        let floors = [
            quad(0.0, 0.0, 20.0, 10.0, -30.0),
            quad(0.0, 0.0, 10.0, 10.0, 0.0),
        ];
        let mut level = Level::new(&MapName::of("FakeLake"), mesh(&floors), vec![]);
        level.waters = vec![Water {
            name: "FakeWater".into(),
            hash: None,
            corners: [[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]],
            cover: vec![],
            surface: 0.0,
            depth: 10.0,
            presence: None,
        }];
        let sight = Sight::bare(&level);
        let under = |x: f32, y: f32| sight.at([x, y, 5.0]).under;
        assert_eq!(under(15.0, -5.0), Under::Water);
        assert_eq!(under(15.0, -25.0), Under::Water);
        assert_eq!(under(15.0, -30.0), Under::Navmesh);
        assert_eq!(under(5.0, -5.0), Under::Water);
        assert_eq!(under(5.0, -20.0), Under::Nothing);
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

    /// A polytope stands by its cut at Link's waist, not its bounds': a
    /// spot in its bounds' corner is outside it, and so is one over its
    /// wide base. A thin gate is no obstacle.
    #[test]
    fn an_obstacle_stands_by_its_cut_at_his_waist() {
        let placed = |at: [f32; 3]| Placement {
            name: "FakeRock".into(),
            hash: None,
            label: None,
            pose: zootr_game::placed::Pose {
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
