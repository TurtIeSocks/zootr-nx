//! `zootr logic derive --dog-spots`: where a moved dog can stand (dogs
//! spec, Placement), for [`zootr_logic::dog_spots`]. A spot is on the
//! navmesh and solid floor, dry whatever the flags, level all round its
//! path, clear of doors, ways out of the map, hazards and objects, and in a
//! part of the logic beyond doubt ([`Sure`]) that Link reaches with every
//! item. The same place serves both ages where it can. Where none does, a
//! part has spots for the one age that visits it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::f32::consts::TAU;

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_formats::vec3::{dist, flat};
use ounce_romfs::Romfs;

use super::objects::{self, Kind};
use crate::nav::bounds::sure::Sure;
use crate::nav::bounds::{Sight, Under, Verdict};
use crate::nav::clear::standing_in;
use crate::nav::floors::Round;
use crate::nav::graph::Graph;
use crate::nav::shape::Solid;
use crate::nav::sheets::{self, Sheet};
use crate::nav::{Level, kinds};
use zootr_game::known::{MapName, actor};
use zootr_game::rng::Rng;
use zootr_game::world::{Era, eras_of, plain_map};
use zootr_ids::areas;
use zootr_ids::dogs::{Dog, Spot, Stand};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::vocab::place_word;
use zootr_logic::area_volumes::Regions;
use zootr_logic::dog_spots::{self, place, stand};
use zootr_logic::logic::regions::map_word;
use zootr_logic::rules::Book;
use zootr_logic::rules::kinds::Kind as Derived;
use zootr_logic::rules::rooms::{Key, MAIN, room_part};
use zootr_seed::bare::Bare;
use zootr_seed::map::shown::Shown;

/// How far from its spot a dog's path may run, the widest that fits.
const LOOPS: [f32; 3] = [3.0, 1.8, 0.8];
/// Clear floor past the path, in m: a dog's half length.
const BESIDE: f32 = 0.6;
/// How much higher or lower than its spot the path may run, in m.
const LEVEL: f32 = 0.35;
/// How far past the path's reach a door or a way out of the map, an arrival
/// and any other object is, in m.
const FROM_DOOR: f32 = 2.0;
const FROM_ARRIVAL: f32 = 1.5;
const FROM_THING: f32 = 0.6;
/// How much higher or lower than a spot a thing still counts, in m.
const STOREY: f32 = 2.5;
/// How far over and under the navmesh its solid floor may lie, in m.
const NEAR: f32 = 0.5;
/// How far apart two spots are, in m.
const APART: f32 = 5.0;
/// How much of a part's floor asks for one more spot, in square m, and
/// the most spots it gets.
const EACH: f32 = 60.0;
const MOST: usize = 40;
/// How far from a stray of the vanilla game the Market's streets go, in m.
const TOWN: f32 = 40.0;
/// How far apart the points tried on a face are, in m.
const GRID: f32 = 1.0;
/// How many points of a part are tried for each spot it can have.
const TRIES: usize = 60;

/// The regions left out, minigames all: a dog would stand in play, or
/// behind a counter that costs rupees to pass.
const GAMES: &[&str] = &[
    "inside-bombchu-bowling",
    "inside-fishing-hole",
    "inside-kakariko-shooting-gallery",
    "inside-market-shooting-gallery",
    "inside-treasure-chest-game",
];
/// The parts left out by their names: the horseback archery range, Dampe's
/// race, which shuts behind Link, and the river that takes him to Lake Hylia.
const LEFT_OUT: &[(&str, &str)] = &[
    ("gerudo-fortress-adult", "archery"),
    ("graveyard-adult", "race"),
    ("gerudo-valley-adult", "The river to"),
    ("gerudo-valley-child", "The river to"),
];
/// The rooms of Ganon's Castle past which Link doesn't come back: the
/// tower's escape and Ganondorf's.
const NO_RETURN: &[(Dungeon, u32)] = &[(Dungeon::GanonsCastle, 62), (Dungeon::GanonsCastle, 63)];

type Part = (u32, Key);

/// One map, read for judging spots on it.
struct Ground<'l> {
    level: &'l Level,
    sight: Sight<'l>,
    sure: Sure,
    /// Every water there, whichever flags are set.
    waters: Vec<Sheet>,
    walls: Round<'l>,
    /// What a dog keeps clear of: where it stands, and how far past the
    /// path.
    things: Vec<([f32; 3], f32)>,
}

impl<'l> Ground<'l> {
    fn of(romfs: &Romfs, level: &'l Level, book: &Book) -> Result<Self> {
        let sight = Sight::physical(romfs, level)?;
        let sure = Sure::of(romfs, level, sight.graph(), book)?;
        let derived: HashMap<u32, &Derived> = book.kinds.iter().map(|k| (k.hash, k)).collect();
        let things = (level.placed.iter())
            .filter_map(|p| {
                let derived = derived.get(&murmur3(&p.name)).copied();
                let clear = match objects::kind_of(&p.name, derived) {
                    _ if p.name == actor::START_POS.get() => FROM_ARRIVAL,
                    _ if kinds::is_door(&p.name) => FROM_DOOR,
                    Some(Kind::Wall) | None => return None,
                    Some(_) => FROM_THING,
                };
                Some((p.pose.at, clear))
            })
            .collect();
        Ok(Self {
            level,
            sight,
            sure,
            waters: sheets::sheets(romfs, &level.placed)?,
            walls: Round::of(&level.walls),
            things,
        })
    }

    fn graph(&self) -> &Graph<'l> {
        self.sight.graph()
    }

    /// The part `p` is surely in, and the floor's height there.
    fn part(&self, p: [f32; 3]) -> Option<(Part, f32)> {
        let foot = self.graph().floor(p, LEVEL)?;
        Some((self.sure.parts[foot.face]?, foot.height))
    }

    /// Whether water ever covers solid floor there, however deep: a dog doesn't
    /// swim. Past the water's own depth, a floor with something solid
    /// between them is dry.
    fn wet(&self, [x, y, z]: [f32; 3]) -> bool {
        self.waters.iter().any(|water| {
            let Some(placed) = water.surface(x, z) else {
                return false;
            };
            let top = Shown::highest(water.placed).map_or(placed, |high| high.max(placed));
            let from = [x, y + NEAR, z];
            let under = || top <= from[1] || !self.walls.crosses(from, [x, top, z]);
            top >= y && (y >= placed - water.deep || under())
        })
    }

    /// The solid floor by the navmesh there, a few cm off it. The Water
    /// Temple's navmesh runs on under its river's bed, where a dog falls, and
    /// the well's lies just over its bog, where a dog wades.
    fn solid(&self, p: [f32; 3]) -> Option<[f32; 3]> {
        Some([p[0], self.walls.solid_at(p, NEAR)?, p[2]])
    }

    /// The part a dog at `at` with a path `loops` round it stands in, and
    /// its floor's height, when nothing there is in its way.
    fn stand(&self, at: [f32; 3], loops: f32) -> Option<(Part, f32)> {
        let (part, y) = self.part(at)?;
        let at = [at[0], y, at[2]];
        let reach = loops + BESIDE;
        let near = |&(t, clear): &([f32; 3], f32)| {
            flat(t, at) < reach + clear && (t[1] - y).abs() < STOREY
        };
        let out = |o: &Solid| {
            o.touches([at[0], at[2]], reach + FROM_DOOR) && (o.low - STOREY..o.high).contains(&y)
        };
        if self.things.iter().any(near) || self.sure.outs.iter().any(out) {
            return None;
        }
        let ring = |r: f32| {
            (0..12).map(move |i| {
                let (sin, cos) = (TAU * i as f32 / 12.0).sin_cos();
                [at[0] + r * sin, y, at[2] + r * cos]
            })
        };
        let round = [at].into_iter().chain(ring(reach / 2.0)).chain(ring(reach));
        for p in round {
            // Floor no part surely has is still in reach of the spot's.
            let foot = self.graph().floor(p, LEVEL)?;
            let elsewhere = self.sure.parts[foot.face].is_some_and(|on| on != part);
            let p = [p[0], foot.height, p[2]];
            if elsewhere
                || self.solid(p).is_none_or(|floor| self.wet(floor))
                || standing_in(self.graph(), p, |_| false).is_some()
            {
                return None;
            }
        }
        let here = self.sight.at(at);
        let sound =
            here.under == Under::Navmesh && !matches!(here.verdict, Verdict::OutOfBounds(_));
        sound.then_some((part, y))
    }

    /// Whether `at` is about where the town's strays wander: past there lie
    /// the temple's grounds and the road to the castle.
    fn in_town(&self, at: [f32; 3]) -> bool {
        let stray = |name: &str| {
            Dog::ALL
                .iter()
                .any(|d| d.stray().is_some_and(|s| s.actor == name))
        };
        (self.level.placed.iter()).any(|p| stray(&p.name) && flat(p.pose.at, at) < TOWN)
    }

    /// Whether logic reaches `part` at any age.
    fn reaches(&self, part: Part) -> bool {
        self.sure.reached.values().any(|r| r.contains(&part))
    }

    /// Each sure part's floor: points on it to try, and how big it is.
    fn floors(&self) -> BTreeMap<Part, (f32, Vec<[f32; 3]>)> {
        let mesh = self.graph().mesh;
        let mut out: BTreeMap<Part, (f32, Vec<[f32; 3]>)> = BTreeMap::new();
        for (f, part) in self.sure.parts.iter().enumerate() {
            let Some(part) = part.filter(|p| self.reaches(*p)) else {
                continue;
            };
            let ring: Vec<[f32; 3]> = mesh.ring(f).iter().map(|e| mesh.vertices[e.a]).collect();
            let (size, points) = out.entry(part).or_default();
            *size += spread(&ring);
            points.push(self.graph().centers[f]);
            let bound = |k: usize| {
                (ring.iter()).fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| {
                    (a.min(v[k]), b.max(v[k]))
                })
            };
            let steps = |(low, high): (f32, f32)| {
                ((low / GRID).ceil() as i32..=(high / GRID).floor() as i32).map(|i| i as f32 * GRID)
            };
            for x in steps(bound(0)) {
                for z in steps(bound(2)) {
                    points.extend(mesh.height_on(f, x, z).map(|y| [x, y, z]));
                }
            }
        }
        out
    }
}

/// The size of the flat ring `ring` seen from above, in square m.
fn spread(ring: &[[f32; 3]]) -> f32 {
    let next = ring.iter().cycle().skip(1);
    let twice: f32 = (ring.iter().zip(next))
        .map(|(a, b)| a[0] * b[2] - b[0] * a[2])
        .sum();
    twice.abs() / 2.0
}

/// Every spot, a place's maps together, the overworld's first.
pub fn found(romfs: &Romfs, only: Option<&str>) -> Result<Vec<Spot>> {
    let book = Book::load()?;
    let regions = Regions::every(romfs)?;
    let mut places: BTreeMap<(bool, String), Vec<MapName>> = BTreeMap::new();
    for room in &book.rooms {
        let map = MapName::of(&room.node);
        let dungeon = Dungeon::from_name(&map).is_some();
        let word = map_word(&map);
        if only.is_some_and(|o| o != word) {
            continue;
        }
        let maps = places.entry((dungeon, word)).or_default();
        if !maps.contains(&map) {
            maps.push(map);
        }
    }
    let mut out = vec![];
    for maps in places.values() {
        out.extend(on(romfs, maps, &book, &regions)?);
    }
    let bare = Bare::build(romfs, &book)?;
    let reached = reached(&bare);
    let mut met = vec![];
    for spot in out {
        let mut nodes = vec![];
        for stand in &spot.stands {
            nodes.extend(dog_spots::nodes(&bare.rooms, stand)?);
        }
        if nodes.iter().any(|n| reached.contains(&**n)) {
            met.push(spot);
        }
    }
    Ok(met)
}

/// Every place logic gets either Link to with every item. [`Sure`] walks one
/// map alone, whatever a way in asks of the age that takes it.
fn reached(bare: &Bare) -> HashSet<&str> {
    let play = bare.world.play(&bare.everything, &HashMap::new());
    let seen = bare.world.seen(&play.have);
    let places = bare.world.places.iter().zip(seen);
    places
        .filter(|(_, seen)| *seen)
        .map(|((n, _), _)| n.as_str())
        .collect()
}

/// The spots on one place's `maps`.
fn on(
    romfs: &Romfs,
    maps: &[MapName],
    book: &Book,
    regions: &HashMap<MapName, Regions>,
) -> Result<Vec<Spot>> {
    let levels: Vec<Level> = (maps.iter())
        .map(|m| Level::of(romfs, m))
        .collect::<Result<_>>()?;
    let grounds: Vec<Ground> = (levels.iter())
        .map(|l| Ground::of(romfs, l, book))
        .collect::<Result<_>>()?;
    let mut out: Vec<Spot> = vec![];
    // Spots for both ages first, then for one where a part has none.
    for both in [true, false] {
        for (i, ground) in grounds.iter().enumerate() {
            let map = ground.level.map;
            let word = place_word(&map);
            for (part, (size, mut points)) in ground.floors() {
                let held = |out: &[Spot]| {
                    let name = room_part(part.0, part.1);
                    let here =
                        |s: &&Spot| (s.stands.iter()).any(|s| s.map == word && s.part == name);
                    out.iter().filter(here).count()
                };
                if left_out(book, &map, part) || !both && held(&out) > 0 {
                    continue;
                }
                let most = ((size / EACH) as usize).clamp(1, MOST);
                let name = format!("{map}#{}{}", part.0, part.1);
                Rng::named(0, &name).shuffle(&mut points);
                // The town's streets need a spot for every dog.
                points.sort_by_cached_key(|&p| !ground.in_town(p));
                points.truncate(most * TRIES);
                for loops in LOOPS {
                    for &at in &points {
                        if held(&out) >= most {
                            break;
                        }
                        let Some((on, _)) = ground.stand(at, loops) else {
                            continue;
                        };
                        let Some(stands) = stands(&grounds, i, at, loops, both) else {
                            continue;
                        };
                        let near = |s: &Spot| {
                            (s.stands.iter()).any(|s| s.map == word && dist(s.at, at) < APART)
                        };
                        if on != part || out.iter().any(near) {
                            continue;
                        }
                        let area = area_of(&map, regions, at)?;
                        let street = (grounds.iter()).any(|g| {
                            let here = |s: &Stand| {
                                place(s)
                                    .is_ok_and(|(map, (_, key))| map == g.level.map && key == MAIN)
                            };
                            stands.iter().any(here) && g.in_town(at)
                        });
                        out.push(Spot {
                            area,
                            loops,
                            street,
                            stands,
                        });
                    }
                }
            }
        }
    }
    Ok(out)
}

/// A dog's stands at `at` on every map of a place: all of them for `both`
/// ages, else every map of the age of the `i`th. None where one of those
/// can't hold it, or logic doesn't reach it there.
fn stands(
    grounds: &[Ground],
    i: usize,
    at: [f32; 3],
    loops: f32,
    both: bool,
) -> Option<Vec<Stand>> {
    let eras: Vec<Era> = eras_of(&grounds[i].level.map);
    (grounds.iter())
        .filter(|g| both || eras_of(&g.level.map) == eras)
        .map(|g| {
            let (part, y) = g.stand(at, loops)?;
            g.reaches(part)
                .then(|| stand(&g.level.map, part, [at[0], y, at[2]]))
        })
        .collect()
}

/// Whether `part` of `map` is a minigame's, or a place Link doesn't come
/// back from.
fn left_out(book: &Book, map: &MapName, (room, key): Part) -> bool {
    let word = place_word(map);
    let file = (book.rooms.iter()).find(|r| r.node == **map && r.file.room == room);
    let dungeon = Dungeon::from_name(map);
    file.is_none_or(|r| {
        let region =
            (r.file.part.iter().filter(|p| p.key == key)).find_map(|p| p.region.as_deref());
        let named =
            |text: &str| (r.file.part_names().get(&key)).is_some_and(|name| name.contains(text));
        region.is_some_and(|r| GAMES.contains(&r))
            || LEFT_OUT.iter().any(|(m, name)| *m == word && named(name))
    }) || NO_RETURN
        .iter()
        .any(|&(d, r)| dungeon == Some(d) && r == room)
}

/// The pause map's area `at` lies in, or the dungeon, as the player reads it.
fn area_of(map: &MapName, regions: &HashMap<MapName, Regions>, at: [f32; 3]) -> Result<String> {
    if let Some(dungeon) = Dungeon::from_name(map) {
        return Ok(dungeon.label().to_owned());
    }
    let area = (regions.get(&MapName::of(plain_map(map)))).and_then(|r| r.at(at).or(r.main()));
    let area = area.with_context(|| format!("{map} has no area at {at:?}"))?;
    Ok(areas::on_the_pause_map(area)?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::map;

    /// The river's navmesh runs on under its bed, where a dog fell, and the
    /// east room is under water till Link lowers it.
    #[test]
    fn a_dog_stands_on_solid_dry_ground() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let level = Level::of(&romfs, map::WATER_TEMPLE).unwrap();
        let ground = Ground::of(&romfs, &level, &book).unwrap();
        let (river, east) = ([-80.0, 101.6, -100.0], [40.0, 100.0, -8.0]);
        assert!(ground.solid(river).is_none());
        assert!(ground.solid(east).is_some_and(|p| ground.wet(p)));
        let dry = [-78.0, 126.03, -94.0];
        assert!(ground.stand(dry, LOOPS[1]).is_some());

        let level = Level::of(&romfs, map::BOTTOM_OF_THE_WELL).unwrap();
        let ground = Ground::of(&romfs, &level, &book).unwrap();
        let bog = [-9.0, 87.34, 1.4];
        assert!(ground.solid(bog).is_some_and(|p| ground.wet(p)));
        assert!(ground.stand(bog, LOOPS[2]).is_none());
    }

    /// The valley's navmesh runs on past its way out to Hyrule Field, over
    /// scenery Link only sees, and the Market's floor through its own. The
    /// fortress side's own spot is drawn on a mountain over it.
    #[test]
    fn a_dog_stands_where_link_gets_to() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let stands = |map: &MapName, at: [f32; 3]| {
            let level = Level::of(&romfs, map).unwrap();
            let ground = Ground::of(&romfs, &level, &book).unwrap();
            assert!(!ground.sure.outs.is_empty(), "{map}");
            ground.stand(at, LOOPS[2]).is_some()
        };
        assert!(!stands(map::GERUDO_VALLEY_CHILD, [516.0, 49.97, 160.0]));
        assert!(!stands(map::GERUDO_VALLEY_ADULT, [-208.0, 143.58, -36.0]));
        assert!(!stands(map::MARKET_CHILD, [-1.41, 102.12, 69.55]));
        assert!(stands(map::MARKET_CHILD, [-2.0, 100.06, -6.0]));
    }
}
