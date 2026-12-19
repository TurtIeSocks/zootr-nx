//! The world graph: places (a Banc node in one era), the exits between
//! them, and what each check and vanilla source needs, resolved for one
//! seed's settings from the rule files, the logic graphs and the obstacles.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use crate::checks::ItemCheck;
use crate::entrances::DUNGEONS;
use crate::known::{Name, flag, item, map};
use crate::rules::rooms::names_water;
use crate::rules::{Book, Ctx, Expr, Have, Need};
use crate::tools::Tools;
use crate::world::{self, Era};
use crate::{cows, gifts, shops};

pub mod added;
pub mod always;
pub mod benchmark;
pub mod bypass;
mod data;
mod doorways;
mod exits;
mod fewest;
pub use data::Data;
pub use exits::Via;
pub use fewest::Fewest;
mod goal;
mod locations;
pub mod nothing;
pub mod opened;
mod play;
pub mod regions;
mod rides;
mod rooms;
pub(crate) use rooms::LEVEL;
mod scan;
pub mod scope;
pub mod sets;
pub mod spend;
pub mod worst;
use scan::{Scan, eras_of, places_of};
mod start;
pub use start::{Reach, Returns, Starts, start_of};
mod way;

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

pub type Place = (String, Era);

/// What every Business Scrub wants before it sells.
const STUN_SCRUB: &str = "stun-scrub";

/// Warp songs land on a start point named after the song, which is also the
/// melody item's suffix.
pub const WARP_SONGS: &[&Name] = &[
    flag::FOREST_MINUET,
    flag::FIRE_BOLERO,
    flag::WATER_SERENADE,
    flag::SHADOW_NOCTURNE,
    flag::SPIRIT_REQUIEM,
    flag::LIGHT_PRELUDE,
];

#[derive(Clone)]
pub struct Edge {
    /// `None` for a warp, usable from any place in the destination's era.
    pub from: Option<usize>,
    pub to: usize,
    pub need: Need,
    /// The rule as its rule file writes it, when `need` is that rule alone:
    /// the check panel reads it. `None` where `need` is built up (a gate's
    /// flag, a dungeon's inside, its keys).
    pub words: Option<Expr>,
}

/// A check at one place. A dungeon check can be at both eras' copies.
pub struct Location {
    pub hash: u64,
    pub place: usize,
    pub need: Need,
}

/// An item Link gets outside the shuffle, or a flag he sets in a room.
#[derive(Clone)]
pub struct Source {
    pub name: String,
    /// Reaching any one of them is enough.
    pub places: Vec<usize>,
    /// The item actor, or the flag as `#hash`.
    pub item: String,
    pub gives: Gives,
    pub need: Need,
    /// The rule as its file writes it, when `need` is that rule alone,
    /// as [`Edge::words`].
    pub words: Option<Expr>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    Item,
    /// A room file's `[[flag]]`.
    Flag,
}

pub struct World {
    pub places: Vec<Place>,
    pub edges: Vec<Edge>,
    /// Each edge a door of the entrance table makes.
    pub vias: Vec<Via>,
    /// The (from, to) of each edge through a door the seed's roll gave a
    /// target other than its own.
    pub moved: HashSet<(usize, usize)>,
    pub starts: Starts,
    pub locations: Vec<Location>,
    pub sources: Vec<Source>,
    /// Obstacle counts by tool, per node.
    pub obstacles: BTreeMap<String, BTreeMap<String, usize>>,
    /// Each exit into `GOAL`: its place and what it needs.
    goal: Vec<(usize, Need)>,
    /// Where the new file starts.
    start: usize,
}

/// Something collected in a playthrough.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Got {
    Check(u64),
    Source(usize),
}

/// What a playthrough collected.
pub struct Play {
    pub have: Have,
    /// What each round collected, everything reachable with what came before.
    pub rounds: Vec<Vec<Got>>,
    /// Every check reached.
    pub reached: HashSet<u64>,
    /// The round each of the world's locations was reached in, by index:
    /// a check's sphere at each of its eras.
    pub first: Vec<Option<usize>>,
}

impl World {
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
        let scan: &Scan = scan;
        let rooms = rooms::RoomPlaces::new(&book.rooms, &book.places, exits)?;
        let starts = (exits.iter().map(|e| (e.to.as_str(), e.to_start.as_str()))).chain(
            scan.warps
                .iter()
                .map(|(node, song, _)| (node.as_str(), song.as_str())),
        );
        let regions = regions::RegionPlaces::new(book, &scan.places, starts)?;
        let mut places: Vec<Place> = scan.places.iter().cloned().collect();
        // Each added place's map, for Return to Start.
        let mut maps = HashMap::new();
        for (room, node) in rooms.added() {
            places.extend(places_of(&scan.places, node, &room));
            maps.insert(room, node.to_owned());
        }
        for (region, node) in regions.added(&scan.places) {
            places.extend(places_of(&scan.places, node, &region));
            maps.insert(region, node.to_owned());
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
            regions,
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
            &b.regions,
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
        edges.extend(b.regions.edges(book, ctx, &scan.places, &at)?);
        let locations = b.locations(checks, tools)?;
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
        Ok(Self {
            places,
            edges,
            vias,
            moved,
            starts,
            locations,
            sources,
            obstacles: scan.obstacles.clone(),
            goal,
            start,
        })
    }

    pub fn start(&self) -> usize {
        self.start
    }

    /// The room link behind each boss door's edge through its own doorway,
    /// its keys aside, by the edge's index.
    pub(crate) fn boss_links(&self) -> HashMap<usize, &Expr> {
        (self.vias.iter())
            .filter_map(|v| Some((v.edge, v.link.as_ref()?)))
            .collect()
    }

    /// Every item actor any rule here mentions.
    pub fn items(&self) -> BTreeSet<&str> {
        let mut out = BTreeSet::new();
        let edges = self.edges.iter().map(|e| &e.need);
        let checks = self.locations.iter().map(|l| &l.need);
        let sources = self.sources.iter().map(|s| &s.need);
        // The win's own need too: Triforce pieces and Ganon's soul are
        // asked for nowhere else.
        let goal = self.goal.iter().map(|(_, n)| n);
        edges
            .chain(checks)
            .chain(sources)
            .chain(goal)
            .for_each(|n| n.items(&mut out));
        out
    }
}

/// A boss room counts for either era once doors move, since its
/// dungeon may stand behind the other era's door. Gohma's always does:
/// adult Link reaches her only through a door that asks for the adult
/// Deku Tree, and both eras' rules inside are audited. The blue warp
/// keeps Link's age (`entrances.md`, "Blue warps keep Link's age").
fn boss_rooms(ctx: &Ctx) -> HashSet<&'static str> {
    DUNGEONS
        .iter()
        .filter(|d| ctx.entrances.is_some() || d.node == map::INSIDE_THE_DEKU_TREE)
        .filter_map(|d| d.boss)
        .map(|b| &**b)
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
    regions: regions::RegionPlaces<'a>,
    /// Each place's index in the world's places.
    index: HashMap<Place, usize>,
    /// The boss rooms that count for either era ([`boss_rooms`]).
    boss_rooms: HashSet<&'static str>,
    gates: &'a BTreeMap<u64, String>,
    creation_ages: &'a HashMap<String, HashMap<u64, Era>>,
    shop_slots: &'a [shops::Slot],
    cows: &'a [cows::Cow],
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
            edges.push(Edge {
                from: None,
                // Each pad's start position is named after its song.
                to: self.lands_at(node, song, *era)?,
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

    /// The rules' sources, less those a dealt check stands for or a shop
    /// sells.
    fn sources(&self, checks: &[ItemCheck]) -> Result<Vec<Source>> {
        let (book, ctx) = (self.book, self.ctx);
        // A source a dealt check stands for, at its place with its item, or
        // a shop check takes the place of, leaves logic: the check puts the
        // item in the pool instead. A sale still sells what it sold.
        let stood_for: HashSet<(&str, &str)> = checks
            .iter()
            .filter(|c| !gifts::of(c).is_some_and(|g| g.is_sale()))
            .flat_map(|c| {
                let item = gifts::egg::own(c).unwrap_or(&c.item);
                let places = match book.check(c.hash).and_then(|e| e.place.as_ref()) {
                    Some((place, _)) => vec![place.as_str()],
                    // A live room's check stands in its map's node.
                    None => (self.rooms.check(c.hash).into_iter())
                        .map(|(_, map)| map)
                        .collect(),
                };
                places.into_iter().map(move |place| (place, item))
            })
            .collect();
        let sold = |item: &str| checks.iter().any(|c| shops::is_shop(c) && c.item == item);
        let mut sources = Vec::new();
        // A card in the pool with no check comes from where the seed put it.
        let pooled = crate::carpenters::pooled(&ctx.on);
        let gone = |item: &str| sold(item) || pooled == Some(item);
        for s in book.sources.iter().filter(|s| !gone(&s.item)) {
            if stood_for.contains(&(s.place.as_str(), s.item.as_str())) {
                continue;
            }
            let place = match &s.region {
                Some(region) => self.in_region(&s.place, region)?,
                None => s.place.clone(),
            };
            let age = Era::of(&s.era).with_context(|| format!("source {}", s.name))?;
            // The carpenters' keys, and a Great Fairy's offering: she asks
            // it whether her gift is a check or her own.
            let keys = crate::carpenters::logic::source_need(book, ctx, &s.item)?;
            let pay = added::fairy_pay(book, ctx, s)?;
            let more: Vec<Need> = keys.into_iter().chain(pay).collect();
            let places = (self.pinned(&s.place, age).into_iter())
                .map(|era| (self.at(&place, era)).with_context(|| format!("source {}", s.name)))
                .collect::<Result<_>>()?;
            let rule = book.need(&s.expr, ctx)?;
            sources.push(Source {
                name: s.name.clone(),
                places,
                item: s.item.clone(),
                gives: if s.flag { Gives::Flag } else { Gives::Item },
                words: more.is_empty().then(|| s.expr.clone()),
                need: match more.is_empty() {
                    true => rule,
                    false => Need::All([rule].into_iter().chain(more).collect()),
                },
            });
        }
        Ok(sources)
    }

    /// A room's flag, set once Link reaches its room and meets its needs,
    /// and a soil's bean, planted the same way, and a silver rupee, taken.
    fn room_flags(&self) -> Result<Vec<Source>> {
        let mut sources = Vec::new();
        for room in self.book.rooms.iter().filter(|r| r.live) {
            let flags =
                (room.file.flag.iter()).map(|f| (f.name.clone(), f.part, f.word(), &f.expr));
            let beans = (room.file.bean.iter()).map(|b| {
                (
                    format!("Bean in soil {}", b.soil),
                    b.part,
                    b.word(),
                    &b.expr,
                )
            });
            let rupees = (room.file.rupee.iter()).map(|r| {
                (
                    format!("Silver rupee {}", r.rupee),
                    r.part,
                    r.word(),
                    &r.expr,
                )
            });
            let levels = self.rooms.levels(&room.node);
            for (name, part, item, expr) in flags.chain(beans).chain(rupees) {
                let part = (room.file.room, crate::rules::rooms::part_of(part));
                // A flag set at one water level is a source at each level's
                // copy; any other is one source over every copy.
                let each: Vec<Vec<Option<&str>>> = match names_water(expr) {
                    true => levels.iter().map(|&l| vec![l]).collect(),
                    false => vec![levels.clone()],
                };
                for at in each {
                    let need = match at[..] {
                        [level] => self.book.need(expr, self.ctx_at(level))?,
                        _ => self.book.need(expr, self.ctx)?,
                    };
                    let mut places = vec![];
                    for level in at {
                        let node = self.rooms.node_at(&room.node, part, level);
                        for era in eras_of(&self.scan.places, &room.node) {
                            if !self.dropped(&node, &need, era) {
                                places.push(self.at(&node, era)?);
                            }
                        }
                    }
                    if places.is_empty() {
                        continue;
                    }
                    sources.push(Source {
                        name: name.clone(),
                        places,
                        item: item.clone(),
                        gives: Gives::Flag,
                        need,
                        words: Some(expr.clone()),
                    });
                }
            }
        }
        Ok(sources)
    }
}

/// `rule` with each `switch:<actor>` swapped for what the actor's pack
/// says hits it, or `always`.
fn switches(rule: &str, tools: &mut Tools) -> Result<String> {
    let spaced = rule.replace('(', " ( ").replace(')', " ) ");
    let mut out = Vec::new();
    for word in spaced.split_whitespace() {
        out.push(match word.strip_prefix("switch:") {
            Some(actor) => match tools.of_actor(actor)? {
                Some(tool) => format!("({tool})"),
                None => "always".into(),
            },
            None => word.to_owned(),
        });
    }
    Ok(out.join(" "))
}

#[cfg(test)]
pub(super) mod tests {
    use super::exits::tests::shuffled;
    use super::*;
    use crate::checks;
    use crate::entrances::{Entrances, Spawns};
    use crate::known::{actor, map};
    use crate::scrubs;

    #[test]
    fn a_dealt_check_takes_over_from_its_source() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sources = |on: &[&str]| {
            let world = world(&romfs, on);
            world
                .sources
                .into_iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
        };
        let off = sources(&[]);
        let on = sources(&[crate::settings::NPC_GIFTS]);
        for name in ["Light Arrows", "Fire Arrows", "Ruto's Letter", "Cucco"] {
            assert!(off.iter().any(|n| n == name), "{name} without the gifts");
            assert!(!on.iter().any(|n| n == name), "{name} with the gifts");
        }
        // Dampe's race is a check whatever the settings, so the Hookshot is
        // never a source.
        assert!(!off.iter().chain(&on).any(|n| n == "Hookshot"));
        // The bean seller still sells beans after his first sale.
        let sold = sources(&[crate::settings::MERCHANTS]);
        for list in [&off, &on, &sold] {
            assert!(list.iter().any(|n| n == "Magic Beans"));
        }
        // The trade chain's Biggoron check gives the Claim Check. The world
        // builds, so every trade check has a place.
        let traded = sources(&[crate::settings::NPC_GIFTS, crate::settings::TRADE_CHAIN]);
        assert!(on.iter().any(|n| n == "Claim Check"));
        assert!(!traded.iter().any(|n| n == "Claim Check"));
    }

    #[test]
    fn scrubs_sell_only_once_stunned() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        let new_game = crate::settings::NewGame {
            scrubs: crate::settings::Scrubs::All,
            ..Default::default()
        };
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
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
        let reached = |items: &[&Name]| {
            let mut have = crate::fill::start(&new_game);
            items.iter().for_each(|i| have.add(i.get()));
            world
                .reach(&have)
                .into_iter()
                .cloned()
                .collect::<BTreeSet<_>>()
        };
        let (bridge, grotto) = (at(5406759280757349546), at(2214083465643671502));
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
        assert_eq!(beaten_in(&off, "barinade"), [Era::Child]);
        let on = shuffled(&romfs, Entrances::default(), &[]);
        assert_eq!(beaten_in(&on, "barinade"), [Era::Child, Era::Adult]);
    }

    /// The eras `boss` can be beaten in, sorted.
    fn beaten_in(world: &World, boss: &str) -> Vec<Era> {
        let beat = crate::rules::vocab::id(&format!("beat:{boss}")).unwrap();
        let source = world.sources.iter().find(|s| s.item == beat).unwrap();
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
        assert_eq!(beaten_in(&world, "gohma"), [Era::Child, Era::Adult]);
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
        let beat = |words: &[&str]| {
            let mut have = Have::default();
            for w in words {
                have.add(&crate::rules::vocab::id(&format!("beat:{w}")).unwrap());
            }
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
                .met(&beat(&["phantom-ganon", "volvagia"]), Era::Adult);
            three |= e
                .need
                .met(&beat(&["phantom-ganon", "volvagia", "morpha"]), Era::Adult);
        }
        assert!(two, "burning with two sages done");
        assert!(three, "never burning");
    }

    /// The vanilla world with `on` set, and a finder for its places.
    pub(super) fn world(romfs: &Romfs, on: &[&str]) -> World {
        let book = crate::rules::Book::load().unwrap();
        let new_game = crate::settings::NewGame {
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let checks = checks::dealt(romfs, &new_game).unwrap();
        World::build(romfs, &book, &Ctx::new(&new_game), &checks).unwrap()
    }

    #[test]
    fn an_adult_start_reaches_what_a_child_start_does() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        let reached = |pick: (&str, serde_json::Value)| {
            let pick = (pick.0.to_string(), pick.1);
            let settings =
                crate::settings::favorites::randomizer_and(crate::settings::Settings::from([pick]));
            let new_game = crate::settings::NewGame::from_settings(&settings, &[]).unwrap();
            let checks = checks::dealt(&romfs, &new_game).unwrap();
            let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
            let vanilla = checks
                .iter()
                .map(|c| (c.hash, crate::keys::held(c)))
                .collect();
            let play = world.play(&crate::fill::start(&new_game), &vanilla);
            (world.places[world.start()].clone(), play.reached)
        };
        let (start, adult) = reached((crate::settings::STARTING_AGE, "adult".into()));
        assert_eq!(start, start_of(&Spawns::default(), Era::Adult));
        assert_eq!(start.0, map::MARKET_ADULT.get());
        // Adult forces open forest, so the child start gets it too.
        let (start, child) = reached((crate::presets::OPEN_FOREST, true.into()));
        assert_eq!(start, start_of(&Spawns::default(), Era::Child));
        assert!(!adult.is_empty());
        assert_eq!(adult, child);
    }

    #[test]
    fn only_a_shuffled_master_sword_can_keep_adult_bosses_out_of_reach() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        let pedestal = crate::known::hash(crate::known::flow::DOOR_OF_TIME.get());
        let reached = |on: &[&str], swap: Option<&str>| {
            let new_game = crate::settings::NewGame {
                on: on.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            };
            let checks = checks::dealt(&romfs, &new_game).unwrap();
            let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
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
            world.play(&crate::fill::start(&new_game), &placed).reached
        };
        let (door, forest) = (crate::settings::DOOR_OPEN, crate::presets::OPEN_FOREST);
        let shuffle = crate::settings::MASTER_SWORD;
        let off = reached(&[door, forest], None);
        // Dealt its own sword, the pedestal adds itself and nothing more.
        assert_eq!(reached(&[door, forest, shuffle], None).len(), off.len() + 1);
        let green = Some(actor::OBJ_RUPEE_GREEN.get());
        let swordless = reached(&[door, forest, shuffle], green);
        assert!(
            swordless.len() < off.len(),
            "{} of {}",
            swordless.len(),
            off.len()
        );
    }

    #[test]
    fn links_pocket_sits_at_the_start_with_the_door_open() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rauru = |on: &[&str]| {
            let world = world(&romfs, on);
            let pocket = gifts::pocket(&[crate::settings::DOOR_OPEN.to_string()].into());
            let hash = pocket.into_iter().next().unwrap();
            let at = |l: &Location| world.places[l.place].clone();
            (world.locations.iter())
                .filter(|l| l.hash == hash)
                .map(at)
                .collect::<Vec<_>>()
        };
        let rewards = crate::settings::DUNGEON_REWARDS;
        let open = rauru(&[rewards, crate::settings::DOOR_OPEN]);
        assert_eq!(open, [start_of(&Spawns::default(), Era::Child)]);
        let closed = rauru(&[rewards]);
        assert_eq!(closed, [(map::MARKET_ADULT.to_string(), Era::Adult)]);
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
        let way = |on: &[&str]| {
            let world = world(&romfs, on);
            let edges = adult_edges(&world, map::KOKIRI_FOREST_ADULT, map::INSIDE_THE_DEKU_TREE);
            edges
                .iter()
                .any(|e| e.need.met(&Have::default(), Era::Adult))
        };
        assert!(way(&[crate::presets::ADULT_DEKU_TREE]));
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
        let reaches = |on: &[&str], items: &[&str]| {
            let world = world(&romfs, on);
            let mut have = Have::default();
            let door = ["item:kokiri-sword", "item:deku-shield-chest"];
            for i in door.iter().chain(items) {
                have.add(&crate::rules::vocab::id(i).unwrap());
            }
            world.reach(&have).iter().any(|p| p.0 == basement)
        };
        assert!(!reaches(&[], &[]));
        assert!(reaches(&[], &["item:slingshot"]));
        assert!(reaches(&[crate::settings::TRICK_DEKU_3F_NO_RANGE], &[]));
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
    /// opened (`carpenters::logic` has the rules per cell).
    #[test]
    fn the_card_s_source_waits_on_every_jailed_cell() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::settings::{FORTRESS_FAST, FORTRESS_FREED};
        let card = crate::carpenters::CARD.get();
        let have = |items: &[&str]| {
            let mut have = Have::default();
            items
                .iter()
                .for_each(|i| have.add(&crate::rules::vocab::id(i).unwrap()));
            have
        };
        let source = |world: &World, items: &[&str]| {
            let s = world.sources.iter().find(|s| s.item == card).unwrap();
            s.need.met(&have(items), Era::Adult)
        };
        let (sword, hook) = ("item:master-sword", "item:hookshot");
        let normal = world(&romfs, &[]);
        assert!(!source(&normal, &[sword]) && source(&normal, &[sword, hook]));
        let fast = world(&romfs, &[FORTRESS_FAST]);
        assert!(!source(&fast, &[]) && source(&fast, &[sword]));
        assert!(source(&world(&romfs, &[FORTRESS_FREED]), &[]));
        // Shuffled with nobody left to free, only the pool holds it.
        let pooled = world(&romfs, &[FORTRESS_FREED, crate::settings::NPC_GIFTS]);
        assert!(pooled.sources.iter().all(|s| s.item != card));
    }

    #[test]
    fn met_zelda_gives_her_three_checks_at_the_start_and_wakes_talon() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::settings::{MET_ZELDA, NPC_GIFTS, SONGS};
        let on = [MET_ZELDA, NPC_GIFTS, SONGS];
        let met = world(&romfs, &on);
        let pocket = gifts::pocket(&on.map(str::to_owned).into());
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
        const TALON: u64 = 14014730143884270499;
        let talon = |world: &World| {
            let l = world.locations.iter().find(|l| l.hash == TALON).unwrap();
            l.need.met(&Have::default(), Era::Child)
        };
        assert!(talon(&met));
        assert!(!talon(&world(&romfs, &[NPC_GIFTS, SONGS])));
    }

    #[test]
    fn switches_take_their_tool() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tools = Tools::new(&romfs);
        assert_eq!(
            switches(
                &format!("adult and switch:{}", actor::OBJ_STEP_SWITCH_A_01),
                &mut tools
            )
            .unwrap(),
            "adult and always"
        );
        let eye = switches(
            &format!("switch:{} or fire", actor::OBJ_EYE_SWITCH_A_02),
            &mut tools,
        )
        .unwrap();
        assert!(eye.starts_with("(projectile"), "{eye}");
        assert!(eye.ends_with(") or fire"), "{eye}");
    }
}
