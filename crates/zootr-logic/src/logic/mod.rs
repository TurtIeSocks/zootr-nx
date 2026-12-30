//! The world graph: places (a Banc node in one era), the exits between
//! them, and what each check and vanilla source needs, resolved for one
//! seed's settings from the rule files, the logic graphs and the obstacles.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use crate::checks::ItemCheck;
use crate::dungeon::Dungeon;
use crate::entrances::Spawns;
use crate::holders::enemies::Defeats;
use crate::holders::{cows, shops};
use crate::known::{Name, field, item};
use crate::rules::{Book, Ctx, Expr, Need};
use crate::world::{self, Era};

pub mod added;
mod carpenters;
mod data;
mod doorways;
mod exits;
pub use data::Data;
pub use exits::{Via, adult_jabu_door};
mod goal;
pub mod held;
pub use crate::engine::{
    Edge, Fewest, Gives, Got, Graph, Location, Place, Play, Source, opened, sets,
};
mod locations;
pub mod regions;
pub mod reviewed;
mod rides;
mod rooms;
pub use doorways::{
    joins as boss_door_joins, past as past_boss_door, rooms as rooms_past_boss_door,
    small_keys as boss_door_keys,
};
pub use rooms::LEVEL;
pub use rooms::RoomPlaces;
pub(crate) use rooms::{Part, insides};
mod scan;
pub mod scope;
mod sources;
pub mod spend;
pub mod worst;
use scan::{Scan, eras_of, places_of};
mod start;
pub use start::{Reach, Returns, Starts, start_of};

/// Whether an exit to a map's spot lands in `book`'s live rooms: not on a
/// live area map without that spot, like the child's Zora's Fountain for
/// the Ice Cavern's way out.
pub(crate) fn landings(
    book: &Book,
    exits: &BTreeSet<world::Exit>,
) -> Result<impl Fn(&str, &str) -> bool> {
    let rooms = rooms::RoomPlaces::new(&book.rooms, &book.places, exits)?;
    Ok(move |map: &str, spot: &str| rooms.lands(map, spot))
}

/// Warp songs land on a start point named after the song, which is also the
/// melody item's suffix.
pub const WARP_SONGS: &[&Name] = &[
    field::FOREST_MINUET,
    field::FIRE_BOLERO,
    field::WATER_SERENADE,
    field::SHADOW_NOCTURNE,
    field::SPIRIT_REQUIEM,
    field::LIGHT_PRELUDE,
];

/// An edge a warp song or an owl makes, by index in
/// [`Graph::edges`](crate::engine::Graph::edges).
#[derive(Clone, Debug, PartialEq)]
pub struct WarpEdge {
    /// The song's pad or the owl's ride, its key in
    /// [`Warps`](crate::entrances::Warps).
    pub warp: String,
    pub edge: usize,
}

impl WarpEdge {
    /// The same edge once its list follows `before` others.
    fn after(self, before: usize) -> Self {
        Self {
            edge: self.edge + before,
            ..self
        }
    }
}

/// One seed's world: its [`Graph`], which it reads as, and what the graph
/// was built from.
pub struct World {
    pub graph: Graph,
    /// Each edge a door of the entrance table makes.
    pub vias: Vec<Via>,
    /// The (from, to) of each edge through a door the seed's roll gave a
    /// target other than its own.
    pub moved: HashSet<(usize, usize)>,
    pub starts: Starts,
    /// Each edge a warp song or an owl makes.
    pub warps: Vec<WarpEdge>,
    /// Each edge a room link makes through a made door no roll moves.
    pub made: Vec<Made>,
    /// What the Banc files hold, which every seed's world shares.
    scan: Arc<Scan>,
    /// The enemies its rules were read with, as `Ctx::defeats` has them.
    defeats: Option<Arc<Defeats>>,
    /// Where each age started as it was read.
    spawns: Spawns,
}

impl Deref for World {
    type Target = Graph;

    fn deref(&self) -> &Graph {
        &self.graph
    }
}

impl DerefMut for World {
    fn deref_mut(&mut self) -> &mut Graph {
        &mut self.graph
    }
}

impl World {
    /// The world of a made-up `graph`, built from no game's files.
    #[cfg(any(test, feature = "fixture"))]
    pub fn of(graph: Graph) -> Self {
        Self {
            graph,
            vias: Vec::new(),
            moved: HashSet::new(),
            starts: Starts::default(),
            warps: Vec::new(),
            made: Vec::new(),
            scan: Arc::default(),
            defeats: None,
            spawns: Spawns::default(),
        }
    }

    pub fn build(romfs: &Romfs, book: &Book, ctx: &Ctx, checks: &[ItemCheck]) -> Result<Self> {
        Self::from_data(&mut Data::read(romfs, checks)?, book, ctx, checks)
    }

    /// The world from game data read once, for `ctx`'s seed.
    pub fn from_data(
        data: &mut Data,
        book: &Book,
        ctx: &Ctx,
        checks: &[ItemCheck],
    ) -> Result<Self> {
        Self::and_undealt(data, book, ctx, checks, &[]).map(|(world, _)| world)
    }

    /// This world with its doors leading where `ctx` says, for a seed that
    /// tries many layouts. `book`, `checks` and all else in `ctx` are what it
    /// was read with. Most of a read goes to where the checks are and what
    /// the sources give, which no door changes: those are kept. A start that
    /// moved takes the checks Link gets there with it, so it reads them again.
    pub fn led(
        self,
        data: &mut Data,
        book: &Book,
        ctx: &Ctx,
        checks: &[ItemCheck],
    ) -> Result<Self> {
        Self::read(data, book, ctx, checks, &[], Some(self)).map(|(world, _)| world)
    }

    /// `ctx` with the enemies this world was read with, so a rule read
    /// beside it asks the same fights.
    fn reads(&self, ctx: &Ctx) -> Ctx {
        Ctx {
            defeats: self.defeats.clone(),
            ..ctx.clone()
        }
    }

    /// [`World::from_data`], and where the `undealt` checks would be in it:
    /// they aren't checks of the world, only placed in it.
    pub fn and_undealt(
        data: &mut Data,
        book: &Book,
        ctx: &Ctx,
        checks: &[ItemCheck],
        undealt: &[ItemCheck],
    ) -> Result<(Self, Vec<Location>)> {
        Self::read(data, book, ctx, checks, undealt, None)
    }

    /// [`World::and_undealt`], or [`World::led`] from the world `was`.
    fn read(
        data: &mut Data,
        book: &Book,
        ctx: &Ctx,
        checks: &[ItemCheck],
        undealt: &[ItemCheck],
        was: Option<Self>,
    ) -> Result<(Self, Vec<Location>)> {
        let read = ctx.with_defeats(data.tools.romfs())?;
        let ctx = &read.as_ref().unwrap_or(ctx).remembering();
        let Data {
            tools,
            scan,
            alternatives,
            exits,
            table,
            gates,
            creation_ages,
            shop_slots,
            cows,
        } = data;
        let shared = Arc::clone(scan);
        let scan: &Scan = scan;
        let rooms = rooms::RoomPlaces::new(&book.rooms, &book.places, exits)?;
        let mut places: Vec<Place> = scan.places.iter().cloned().collect();
        // Each added place's map, for Return to Start.
        let mut maps = HashMap::new();
        for (room, node) in rooms.added() {
            places.extend(places_of(&scan.places, node, &room));
            maps.insert(room, node.to_owned());
        }
        let b = Build {
            book,
            ctx,
            waters: waters(book, ctx),
            scan,
            index: (places.iter().enumerate())
                .map(|(i, p)| (p.clone(), i))
                .collect(),
            boss_rooms: boss_rooms(ctx.entrances.is_some()),
            gates,
            creation_ages,
            shop_slots,
            cows,
            rooms,
            moved_doors: (table.exits().iter().enumerate())
                .filter(|(x, e)| rooms::is_made(e.kind) && exits::moves(ctx, table, *x))
                .map(|(_, e)| e.kind)
                .collect(),
        };
        let at = |node: &str, era: Era| b.at(node, era);
        let (mut edges, mut warps) = b.warp_edges()?;
        let (doors, mut vias) = exits::edges(
            book,
            ctx,
            scan,
            alternatives,
            exits,
            table,
            &b.rooms,
            &b.waters,
            &at,
        )?;
        vias.iter_mut().for_each(|v| v.edge += edges.len());
        edges.extend(doors);
        let (rides, owls) = b.ride_edges()?;
        warps.extend(owls.into_iter().map(|w| w.after(edges.len())));
        edges.extend(rides);
        let (links, mut made) = b.room_edges()?;
        made.iter_mut().for_each(|(e, _)| *e += edges.len());
        edges.extend(links);
        let (starts, mut returns) = b.start_edges(&maps)?;
        returns.iter_mut().for_each(|(_, e)| *e += edges.len());
        edges.extend(starts);
        let (locations, sources) = match was.filter(|w| w.spawns == ctx.spawns) {
            Some(was) => (was.graph.locations, was.graph.sources),
            None => {
                b.rules_have_checks(checks)?;
                let locations = b.locations(checks, tools)?;
                let mut sources = b.sources(checks)?;
                sources.extend(b.room_flags()?);
                sources.extend(b.dogs()?);
                sources.extend(b.tokens(tools)?);
                (locations, sources)
            }
        };
        let undealt = b.locations(undealt, tools)?;
        let moved = (vias.iter())
            .filter(|v| v.target != v.door)
            .filter_map(|v| Some((edges[v.edge].from?, edges[v.edge].to)))
            .collect();
        let start = ctx.spawns.of(ctx.age);
        let start = b.lands_at(&start.map, &start.spot, ctx.age)?;
        let goal = goal::exits(book, ctx, scan, &b.rooms, &at, start)?;
        let starts = b.starts(returns);
        let world = Self {
            graph: Graph {
                places,
                edges,
                locations,
                sources,
                goal,
                start,
            },
            vias,
            moved,
            starts,
            warps,
            made,
            scan: shared,
            defeats: ctx.defeats.clone(),
            spawns: ctx.spawns.clone(),
        };
        Ok((world, undealt))
    }

    /// Obstacle counts by tool, per node.
    pub fn obstacles(&self) -> &BTreeMap<String, BTreeMap<String, usize>> {
        &self.scan.obstacles
    }

    /// The room link behind each boss door's edge through its own doorway,
    /// its keys aside, by the edge's index.
    pub fn boss_links(&self) -> HashMap<usize, &Expr> {
        (self.vias.iter())
            .filter_map(|v| Some((v.edge, v.link.as_ref()?)))
            .collect()
    }
}

/// The dungeons whose boss room counts for either era with no door moved.
/// Gohma's: adult Link reaches her only through a door that asks for the
/// adult Deku Tree, and both eras' rules inside are audited. King
/// Dodongo's: an adult walks into the cavern as the game stands, and beats
/// him as a child does (the maintainer, 2026-12-27).
const EITHER_ERA: [Dungeon; 2] = [Dungeon::DekuTree, Dungeon::DodongosCavern];

/// The boss rooms that count for either era: every one once doors move,
/// since its dungeon may stand behind the other era's door, and
/// [`EITHER_ERA`]'s always. The blue warp keeps Link's age
/// (`entrances.md`, "Blue warps keep Link's age").
fn boss_rooms(doors_move: bool) -> HashSet<&'static str> {
    (Dungeon::ALL.iter())
        .filter(|d| doors_move || EITHER_ERA.contains(d))
        .filter_map(|d| d.boss())
        .map(|b| b.get())
        .collect()
}

/// `ctx` with the water at each level a place's water has, by level.
fn waters(book: &Book, ctx: &Ctx) -> HashMap<String, Ctx> {
    (book.places.iter().filter_map(|p| p.water.as_ref()))
        .flat_map(|w| &w.levels)
        .map(|l| (l.clone(), ctx.at_water(Some(l))))
        .collect()
}

/// An edge by its number, and the made door it goes through.
pub type Made = (usize, crate::entrances::Kind);

/// What the world's parts read as it's built for one seed.
struct Build<'a> {
    book: &'a Book,
    ctx: &'a Ctx,
    /// `ctx` at each water level ([`waters`]).
    waters: HashMap<String, Ctx>,
    scan: &'a Scan,
    rooms: rooms::RoomPlaces,
    /// Each place's index in the world's places.
    index: HashMap<Place, usize>,
    /// The boss rooms that count for either era ([`boss_rooms`]).
    boss_rooms: HashSet<&'static str>,
    gates: &'a BTreeMap<u64, String>,
    creation_ages: &'a HashMap<String, HashMap<u64, Era>>,
    shop_slots: &'a [shops::Slot],
    cows: &'a [cows::Cow],
    /// The made doors the seed's roll moves: their rooms' own links through
    /// them lead nowhere, and the doors where the table says.
    moved_doors: HashSet<crate::entrances::Kind>,
}

impl Build<'_> {
    fn at(&self, node: &str, era: Era) -> Result<usize> {
        (self.index.get(&(node.to_owned(), era)).copied())
            .with_context(|| format!("no place {node} {era}"))
    }

    fn resolve(&self, text: &str) -> Result<Need> {
        self.book.resolve(text, self.ctx)
    }

    /// The ctx with the water at `level`, or the seed's with none.
    fn ctx_at(&self, level: Option<&str>) -> &Ctx {
        level.and_then(|l| self.waters.get(l)).unwrap_or(self.ctx)
    }

    /// The ctx a rule at place node `place` resolves with: the water at
    /// its copy's level, in a dungeon with water levels.
    fn ctx_of(&self, place: &str) -> &Ctx {
        self.ctx_at(self.rooms.level_of(place))
    }

    /// Whether a thing at place node `place` whose need is `need` is left
    /// out at `era`: a copy at a level other than the start's, where it
    /// can never be met. The start's copy stays, as a part with no water
    /// levels does, so each thing keeps a place.
    fn dropped(&self, place: &str, need: &Need, era: Era) -> bool {
        self.rooms.off_start(place) && !need.ever(era)
    }

    /// The eras a thing in `node` at `era` counts for: a boss room's every
    /// era.
    fn pinned(&self, node: &str, era: Era) -> Vec<Era> {
        match self.boss_rooms.contains(node) {
            true => eras_of(&self.scan.places, node),
            false => vec![era],
        }
    }

    /// Each warp song's landing, from anywhere in its era.
    fn warp_edges(&self) -> Result<(Vec<Edge>, Vec<WarpEdge>)> {
        let (mut edges, mut warps) = (Vec::new(), Vec::new());
        for (node, song, era) in &self.scan.warps {
            // Each pad's start position is named after its song, unless the
            // song lands somewhere else.
            let to = match self.ctx.warps.song(song, *era) {
                Some(at) => self.lands_at(&at.map, &at.spot, *era)?,
                None => self.lands_at(node, song, *era)?,
            };
            warps.push(WarpEdge {
                warp: song.clone(),
                edge: edges.len(),
            });
            edges.push(Edge {
                from: None,
                to,
                need: self.resolve(&format!(
                    "ocarina and {}{song}",
                    item::MELODY_SPIRIT_REQUIEM.stem()
                ))?,
                words: None,
            });
        }
        Ok((edges, warps))
    }

    /// A live dungeon's rooms, joined by their links at each water level,
    /// and each level's copies by the markers that set it.
    fn room_edges(&self) -> Result<(Vec<Edge>, Vec<Made>)> {
        let (mut edges, mut made) = (Vec::new(), Vec::new());
        let eras = |room: &crate::rules::rooms::Room| eras_of(&self.scan.places, &room.node);
        for room in self.book.rooms.iter().filter(|r| r.live) {
            let levels = self.rooms.levels(&room.node);
            // A boss doorway's links are doors of the entrance table.
            for link in (room.file.link.iter()).filter(|l| !doorways::crosses(room, l)) {
                let door = (self.rooms).through(
                    &room.node,
                    (room.file.room, link.from),
                    (link.to, link.to_part),
                );
                if door.is_some_and(|kind| self.moved_doors.contains(&kind)) {
                    continue;
                }
                for &level in &levels {
                    let from = (room.file.room, link.from);
                    let from = self.rooms.node_at(&room.node, from, level);
                    let need = self.book.need(&link.expr, self.ctx_at(level))?;
                    let to = (link.to, link.to_part);
                    let to = self.rooms.node_at(&room.node, to, level);
                    for era in eras(room) {
                        if self.dropped(&from, &need, era) || self.dropped(&to, &need, era) {
                            continue;
                        }
                        made.extend(door.map(|kind| (edges.len(), kind)));
                        edges.push(Edge {
                            from: Some(self.at(&from, era)?),
                            to: self.at(&to, era)?,
                            need: need.clone(),
                            words: Some(link.expr.clone()),
                        });
                    }
                }
            }
            // A marker takes Link from its part at any other level to the
            // same part at its own, met at the level he plays it at.
            for marker in &room.file.level {
                let part = (room.file.room, crate::rules::rooms::part_of(marker.part));
                let to = self.rooms.node_at(&room.node, part, Some(&marker.level));
                for level in levels.iter().flatten().filter(|l| **l != marker.level) {
                    let from = self.rooms.node_at(&room.node, part, Some(level));
                    let need = self.book.need(&marker.expr, self.ctx_at(Some(level)))?;
                    for era in eras(room) {
                        if !need.ever(era) {
                            continue;
                        }
                        edges.push(Edge {
                            from: Some(self.at(&from, era)?),
                            to: self.at(&to, era)?,
                            need: need.clone(),
                            words: Some(marker.expr.clone()),
                        });
                    }
                }
            }
        }
        Ok((edges, made))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_boss_rooms_count_for_either_era_with_no_door_moved() {
        let rooms = |of: &[Dungeon]| -> HashSet<&'static str> {
            (of.iter().filter_map(|d| d.boss()).map(|b| b.get())).collect()
        };
        assert_eq!(boss_rooms(false), rooms(&EITHER_ERA));
        assert_eq!(boss_rooms(true), rooms(Dungeon::ALL));
        assert!(boss_rooms(false).len() == 2 && boss_rooms(true).len() > 2);
    }
}
