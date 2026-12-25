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
pub use doorways::joins as boss_door_joins;
pub(crate) use doorways::rooms as rooms_past_boss_door;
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
    /// What the Banc files hold, which every seed's world shares.
    scan: Arc<Scan>,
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
            scan: Arc::default(),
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

    /// [`World::from_data`], and where the `undealt` checks would be in it:
    /// they aren't checks of the world, only placed in it.
    pub fn and_undealt(
        data: &mut Data,
        book: &Book,
        ctx: &Ctx,
        checks: &[ItemCheck],
        undealt: &[ItemCheck],
    ) -> Result<(Self, Vec<Location>)> {
        let read = ctx.with_defeats(data.tools.romfs())?;
        let ctx = read.as_ref().unwrap_or(ctx);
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
            boss_rooms: boss_rooms(ctx),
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
        let mut edges = b.warp_edges()?;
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
        edges.extend(b.ride_edges()?);
        edges.extend(b.room_edges()?);
        let (warps, mut returns) = b.start_edges(&maps)?;
        returns.iter_mut().for_each(|(_, e)| *e += edges.len());
        edges.extend(warps);
        b.rules_have_checks(checks)?;
        let locations = b.locations(checks, tools)?;
        let undealt = b.locations(undealt, tools)?;
        let mut sources = b.sources(checks)?;
        sources.extend(b.room_flags()?);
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
            scan: shared,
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

/// A boss room counts for either era once doors move, since its
/// dungeon may stand behind the other era's door. Gohma's always does:
/// adult Link reaches her only through a door that asks for the adult
/// Deku Tree, and both eras' rules inside are audited. The blue warp
/// keeps Link's age (`entrances.md`, "Blue warps keep Link's age").
fn boss_rooms(ctx: &Ctx) -> HashSet<&'static str> {
    (Dungeon::ALL.iter())
        .filter(|d| ctx.entrances.is_some() || **d == Dungeon::DekuTree)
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
    fn warp_edges(&self) -> Result<Vec<Edge>> {
        let mut edges = Vec::new();
        for (node, song, era) in &self.scan.warps {
            // Each pad's start position is named after its song, unless the
            // song lands somewhere else.
            let to = match self.ctx.warps.song(song, *era) {
                Some(at) => self.lands_at(&at.map, &at.spot, *era)?,
                None => self.lands_at(node, song, *era)?,
            };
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
        Ok(edges)
    }

    /// A live dungeon's rooms, joined by their links at each water level,
    /// and each level's copies by the markers that set it.
    fn room_edges(&self) -> Result<Vec<Edge>> {
        let mut edges = Vec::new();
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
        Ok(edges)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use oot_api::Check;

    use super::exits::tests::shuffled;
    use super::*;

    use crate::entrances::{Entrances, Spawns};
    use crate::holders::gifts;
    use crate::holders::scrubs;
    use crate::known::{ItemName, map};
    use crate::rules::{Have, holding};
    use crate::settings::{At, GerudoFortress, OpenForest, Setting, StartingAge, Words};
    use crate::vocab::{Beat, Item};

    mod played;

    #[test]
    fn scrubs_sell_only_once_stunned() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::built_in().unwrap();
        let new_game = crate::settings::NewGame {
            scrubs: crate::settings::Scrubs::All,
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let need = |hash| {
            let at = world.locations.iter().filter(|l| l.hash == hash);
            at.map(|l| l.need.to_string()).collect::<Vec<_>>()
        };
        let scrubs = scrubs::SCRUBS.map(|s| s.hash());
        for (hash, needs) in scrubs.iter().map(|&h| (h, need(h))) {
            assert!(!needs.is_empty(), "scrub {hash} has no location");
            assert!(
                needs.iter().all(|n| n.contains(item::SWORD_KOKIRI.get())),
                "{hash}: {needs:?}"
            );
        }
        // The Lost Woods rocks seal one grotto, not the scrubs in the open.
        let at = |hash| {
            let at = world.locations.iter().filter(|l| l.hash == hash);
            at.map(|l| &world.places[l.place]).collect::<Vec<_>>()
        };
        let reached = |items: &[&ItemName]| {
            let mut have = crate::logic::held::start(&new_game);
            items.iter().for_each(|i| have.add(i.get()));
            world
                .reach(&have)
                .into_iter()
                .cloned()
                .collect::<BTreeSet<_>>()
        };
        let (bridge, grotto) = (
            at(Check::LWDekuScrubNearBridge.hash()),
            at(Check::LWDekuScrubGrottoRear.hash()),
        );
        let (bare, bombs) = (reached(&[]), reached(&[item::BOMB_BAG_SMALL]));
        assert!(bridge.iter().any(|p| bare.contains(*p)), "{bridge:?}");
        assert!(!grotto.iter().any(|p| bare.contains(*p)), "{grotto:?}");
        assert!(grotto.iter().any(|p| bombs.contains(*p)), "{grotto:?}");
    }

    #[test]
    fn a_boss_counts_for_either_era_while_doors_shuffle() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let off = world(&romfs, &[]);
        assert_eq!(beaten_in(&off, Beat::Barinade), [Era::Child]);
        let on = shuffled(&romfs, Entrances::default(), &[]);
        assert_eq!(beaten_in(&on, Beat::Barinade), [Era::Child, Era::Adult]);
    }

    /// The eras `boss` can be beaten in, sorted.
    fn beaten_in(world: &World, boss: Beat) -> Vec<Era> {
        let source = (world.sources.iter())
            .find(|s| s.item == boss.id())
            .unwrap();
        let mut eras: Vec<Era> = source.places.iter().map(|&p| world.places[p].1).collect();
        eras.sort();
        eras
    }

    #[test]
    fn gohma_counts_for_either_era() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[]);
        assert_eq!(beaten_in(&world, Beat::Gohma), [Era::Child, Era::Adult]);
    }

    #[test]
    fn burning_kakariko_waits_for_three_sages() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[]);
        let burning = (
            map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE.to_string(),
            Era::Adult,
        );
        let beat = |bosses: &[Beat]| {
            let mut have = Have::default();
            bosses.iter().for_each(|b| have.add(&b.id()));
            have
        };
        // The ways in from other maps: once live, the map's own parts
        // link to it too.
        let edges = (world.edges.iter())
            .filter(|e| world.places[e.to] == burning)
            .filter(|e| {
                e.from
                    .is_some_and(|f| !world.places[f].0.starts_with(&burning.0))
            });
        let (mut two, mut three) = (true, false);
        for e in edges {
            two &= !e
                .need
                .met(&beat(&[Beat::PhantomGanon, Beat::Volvagia]), Era::Adult);
            three |= e.need.met(
                &beat(&[Beat::PhantomGanon, Beat::Volvagia, Beat::Morpha]),
                Era::Adult,
            );
        }
        assert!(two, "burning with two sages done");
        assert!(three, "never burning");
    }

    /// The vanilla world with `on` set, and a finder for its places.
    pub(super) fn world(romfs: &Romfs, on: &[At]) -> World {
        let book = crate::rules::Book::built_in().unwrap();
        let new_game = crate::settings::NewGame {
            on: Words::of(on.iter().copied()),
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(romfs, &new_game).unwrap();
        World::build(romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap()
    }

    #[test]
    fn an_adult_start_reaches_what_a_child_start_does() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::built_in().unwrap();
        let reached = |pick: (Setting, serde_json::Value)| {
            let settings =
                crate::settings::favorites::randomizer_and(crate::settings::Settings::from([pick]));
            let new_game = crate::settings::NewGame::from_settings(&settings).unwrap();
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
            let vanilla = checks
                .iter()
                .map(|c| (c.hash, crate::keys::held(c)))
                .collect();
            let play = world.play(&crate::logic::held::start(&new_game), &vanilla);
            (world.places[world.start].clone(), play.reached)
        };
        let (start, adult) = reached((Setting::StartingAge, StartingAge::Adult.into()));
        assert_eq!(start, start_of(&Spawns::default(), Era::Adult));
        assert_eq!(start.0, map::MARKET_ADULT.get());
        // Adult forces open forest, so the child start gets it too.
        let (start, child) = reached((Setting::OpenForest, OpenForest::Open.into()));
        // His bed: the part his house is of the forest's map.
        let (map, era) = start_of(&Spawns::default(), Era::Child);
        assert_eq!((regions::map_of(&start.0), start.1), (map.as_str(), era));
        assert_ne!(start.0, map, "in the forest, not his house");
        assert!(!adult.is_empty());
        assert_eq!(adult, child);
    }

    #[test]
    fn only_a_shuffled_master_sword_can_keep_adult_bosses_out_of_reach() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::built_in().unwrap();
        let pedestal = crate::known::hash(crate::known::flow::DOOR_OF_TIME.get());
        let reached = |on: &[At], swap: Option<&str>| {
            let new_game = crate::settings::NewGame {
                on: on.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            };
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
            let mut placed: HashMap<u64, &str> = checks
                .iter()
                .map(|c| (c.hash, crate::keys::held(c)))
                .collect();
            if let Some(item) = swap {
                assert!(
                    placed.insert(pedestal, item).is_some(),
                    "the pedestal is dealt"
                );
            }
            world
                .play(&crate::logic::held::start(&new_game), &placed)
                .reached
        };
        let (door, forest) = (
            crate::settings::DoorOfTime::Open.at(),
            crate::settings::OpenForest::Open.at(),
        );
        let shuffle = At::On(Setting::MasterSwordShuffle);
        let off = reached(&[door, forest], None);
        // Dealt its own sword, the pedestal adds itself and nothing more.
        assert_eq!(reached(&[door, forest, shuffle], None).len(), off.len() + 1);
        let green = Some(item::OBJ_RUPEE_GREEN.get());
        let swordless = reached(&[door, forest, shuffle], green);
        assert!(
            swordless.len() < off.len(),
            "{} of {}",
            swordless.len(),
            off.len()
        );
    }

    #[test]
    fn rauru_s_check_sits_at_the_start_with_the_door_open() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rauru = |on: &[At]| {
            let world = world(&romfs, on);
            let pocket = gifts::pocket(&Words::of([crate::settings::DoorOfTime::Open]));
            let hash = pocket.into_iter().next().unwrap();
            let at = |l: &Location| world.places[l.place].clone();
            (world.locations.iter())
                .filter(|l| l.hash == hash)
                .map(at)
                .collect::<Vec<_>>()
        };
        let rewards = crate::settings::DungeonRewards::Anywhere.at();
        let open = rauru(&[rewards, crate::settings::DoorOfTime::Open.at()]);
        assert_eq!(open, [start_of(&Spawns::default(), Era::Child)]);
        let closed = rauru(&[rewards]);
        assert_eq!(closed, [(map::MARKET_ADULT.to_string(), Era::Adult)]);
    }

    #[test]
    fn links_pocket_sits_wherever_link_starts() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for age in [Era::Child, Era::Adult] {
            let new_game = crate::settings::NewGame {
                on: Words::of([crate::settings::LinksPocket::Anything]),
                age,
                ..Default::default()
            };
            let ctx = Ctx::unrolled(&new_game);
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let book = crate::rules::Book::built_in().unwrap();
            let world = World::build(&romfs, book, &ctx, &checks).unwrap();
            let at: Vec<_> = (world.locations.iter())
                .filter(|l| Check::LinksPocket == l.hash)
                .map(|l| world.places[l.place].clone())
                .collect();
            assert_eq!(at, [start_of(&ctx.spawns, age)], "{age:?}");
        }
    }

    /// The edges from `from` to `to`, both as adult Link.
    pub(super) fn adult_edges<'a>(
        world: &'a World,
        from: &impl ToString,
        to: &impl ToString,
    ) -> Vec<&'a Edge> {
        let at =
            |node: String| (world.places.iter()).position(|p| p.0 == node && p.1 == Era::Adult);
        let (from, to) = (at(from.to_string()), at(to.to_string()));
        (world.edges.iter())
            .filter(|e| e.from == from && Some(e.to) == to)
            .collect()
    }

    #[test]
    fn adult_link_walks_into_the_deku_tree_only_with_its_setting() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let way = |on: &[At]| {
            let world = world(&romfs, on);
            let edges = adult_edges(&world, map::KOKIRI_FOREST_ADULT, map::INSIDE_THE_DEKU_TREE);
            edges
                .iter()
                .any(|e| e.need.met(&Have::default(), Era::Adult))
        };
        assert!(way(&[At::On(Setting::AdultDekuTree)]));
        assert!(!way(&[]));
    }

    /// The Deku Tree's basement lies under the lobby's web, which fire or
    /// a fall from 3F breaks, and 3F is up the ivy past its Skullwalltulas:
    /// killed from below, or climbed past with the trick (#1421).
    #[test]
    fn the_deku_tree_basement_waits_on_the_lobby_web() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let basement = format!("{}#04", map::INSIDE_THE_DEKU_TREE);
        let reaches = |on: &[At], items: &[Item]| {
            let world = world(&romfs, on);
            let door = [Item::KokiriSword, Item::DekuShieldChest];
            let have = holding(&[&door[..], items].concat());
            world.reach(&have).iter().any(|p| p.0 == basement)
        };
        assert!(!reaches(&[], &[]));
        assert!(reaches(&[], &[Item::Slingshot]));
        assert!(reaches(&[At::On(Setting::TrickDeku3fNoRange)], &[]));
    }

    /// Gohma's door asks nothing: the rooms before it are derived and her
    /// fight is on her checks (`kill-gohma`), so a Deku Nut stun counts.
    #[test]
    fn gohmas_door_asks_nothing_of_either_age() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = world(&romfs, &[]);
        // The Deku Tree is live, so its door leaves from Gohma's room.
        let room = format!("{}#10", map::INSIDE_THE_DEKU_TREE);
        let doors = adult_edges(&world, &room, map::GOHMA_STAGE);
        let have = Have::default();
        assert!(doors.iter().any(|d| d.need.met(&have, Era::Adult)));
        assert!(doors.iter().any(|d| d.need.met(&have, Era::Child)));
    }

    /// The card's source follows the carpenters' cells: every jailed one
    /// opened (`logic::carpenters` has the rules per cell).
    #[test]
    fn the_card_s_source_waits_on_every_jailed_cell() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let card = crate::holders::carpenters::CARD.get();
        let source = |world: &World, items: &[Item]| {
            let s = world.sources.iter().find(|s| s.item == card).unwrap();
            s.need.met(&holding(items), Era::Adult)
        };
        let (sword, hook) = (Item::MasterSword, Item::Hookshot);
        let normal = world(&romfs, &[]);
        assert!(!source(&normal, &[sword]) && source(&normal, &[sword, hook]));
        let fast = world(&romfs, &[GerudoFortress::Fast.at()]);
        assert!(!source(&fast, &[]) && source(&fast, &[sword]));
        assert!(source(&world(&romfs, &[GerudoFortress::Freed.at()]), &[]));
        // Shuffled with nobody left to free, only the pool holds it.
        let pooled = world(
            &romfs,
            &[GerudoFortress::Freed.at(), At::On(Setting::NpcGifts)],
        );
        assert!(pooled.sources.iter().all(|s| s.item != card));
    }

    #[test]
    fn met_zelda_gives_her_three_checks_at_the_start_and_wakes_talon() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };

        let on = [Setting::MetZelda, Setting::NpcGifts, Setting::Songs].map(At::On);
        let met = world(&romfs, &on);
        let pocket = gifts::pocket(&Words::of(on));
        assert_eq!(pocket.len(), 3);
        for hash in pocket {
            let at: Vec<_> = (met.locations.iter())
                .filter(|l| l.hash == hash)
                .map(|l| {
                    (
                        met.places[l.place].clone(),
                        l.need.met(&Have::default(), Era::Child),
                    )
                })
                .collect();
            assert_eq!(
                at,
                [(start_of(&Spawns::default(), Era::Child), true)],
                "{hash}"
            );
        }
        // Talon's cuccos and the courtyard need no egg under Met Zelda.
        let talon = |world: &World| {
            let l = world
                .locations
                .iter()
                .find(|l| l.hash == Check::LLRTalonsChickens)
                .unwrap();
            l.need.met(&Have::default(), Era::Child)
        };
        assert!(talon(&met));
        assert!(!talon(&world(
            &romfs,
            &[At::On(Setting::NpcGifts), At::On(Setting::Songs)]
        )));
    }
}
