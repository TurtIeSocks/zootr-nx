//! A seed's checks placed on the map, each dungeon's front door on the map
//! outside it, and the floor each dungeon check sits on.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use anyhow::{Context, Result};
use ounce_formats::{BymlDoc, Fields};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use crate::actors::float;
use crate::area_volumes::Regions;
use crate::checks::{ItemCheck, banc_area};
use crate::dungeon::Dungeon;
use crate::generate::{Report, Spot};
use crate::gifts::first_of;
use crate::hints::{Stand, Teller};
use crate::known::{AreaName, FlowName, MapName, actor, map, scene};
use crate::per_dump::PerDump;
use crate::placed::Map;
use zootr_logic::shape::cached;

/// Each dungeon map's floors: the base game's, not the DLC's copy.
const MAP_PARAM: &str = "Banc/BancBasedResource/MapParam.byml";
const DLC: &str = "AoC1/";

/// Maps with no drawing: the Dream World's rest room, its chests all on one
/// spot, and its rematch rooms with a check in them. Their checks pin at
/// each way in instead (`ways_in`), and where none is found the map drops
/// their pins, so they list off it.
pub const LEFT_OUT: [&MapName; 6] = [
    map::BOSS_RUSH_INTERVAL_ROOM,
    map::GOHMA_STAGE,
    map::WOLFOS_STAGE,
    map::LIZALFOS_STAGE,
    map::GERUDO_THIEF_STAGE,
    map::GANONDORF_STAGE,
];

/// Checks standing in a room their area's picture leaves out, by name,
/// each pinned where the gift given in that room is: the Royal Family's
/// Tomb's fairies and ReDeads at its Triforce, beside the Sun's Song's
/// check.
const BESIDE: [(&str, &FlowName); 8] = [
    ("Graveyard Suns Song Adult Fairy", scene::MELODY_GET_SUN_03),
    ("Graveyard Suns Song Child Fairy", scene::MELODY_GET_SUN_03),
    (
        "Graveyard Royal Familys Tomb Adult ReDead 1",
        scene::MELODY_GET_SUN_03,
    ),
    (
        "Graveyard Royal Familys Tomb Adult ReDead 2",
        scene::MELODY_GET_SUN_03,
    ),
    (
        "Graveyard Royal Familys Tomb Adult ReDead 3",
        scene::MELODY_GET_SUN_03,
    ),
    (
        "Graveyard Royal Familys Tomb Child ReDead 1",
        scene::MELODY_GET_SUN_03,
    ),
    (
        "Graveyard Royal Familys Tomb Child ReDead 2",
        scene::MELODY_GET_SUN_03,
    ),
    (
        "Graveyard Royal Familys Tomb Child ReDead 3",
        scene::MELODY_GET_SUN_03,
    ),
];

/// A check where it sits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Pin {
    #[serde(with = "crate::generate::u64_text")]
    #[cfg_attr(feature = "specta", specta(type = String))]
    pub hash: u64,
    /// Checks standing on this same spot, which this pin speaks for too: the
    /// Boulder Room's two puzzles put their rupees on one set of spots.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::generate::u64_text::many"
    )]
    #[cfg_attr(feature = "specta", specta(type = Vec<String>))]
    pub also: Vec<u64>,
    /// The map placing it, by Banc param name: for a check in a
    /// [`LEFT_OUT`] map, the map of a way in.
    pub map: String,
    /// x, y (up), z in m: for a check in a [`LEFT_OUT`] map, its way in.
    pub at: [f32; 3],
    /// Its dungeon floor's label (`B1`, `2F`), in a map with floors, or its
    /// room plan's floor.
    pub floor: Option<String>,
    /// The room plan it draws on, by its area's name: a grotto's, or a
    /// room's past its picture's edge. It draws there alone, where it
    /// stands, and its map's picture shows the room's badge instead.
    pub room: Option<String>,
    /// The pause map's area it stands in, where its map holds several (the
    /// field's holds the lake and the ranch): what the game's own
    /// `LocationArea` volumes name at it. None where its map holds one area,
    /// or it draws on a room plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub stands_in: Option<String>,
}

impl Pin {
    /// Whether its map has no drawing ([`LEFT_OUT`]).
    pub fn left_out(&self) -> bool {
        LEFT_OUT.iter().any(|&map| self.map == map)
    }
}

/// A gossip stone, a teller of a dedicated hint, or a dog, where it stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct HintPin {
    /// A stone's instance name, which picks its line, or a teller's name, or
    /// a dog's.
    pub name: String,
    /// The map placing it, by Banc param name, and the Banc folder it's in.
    pub map: String,
    pub area: String,
    /// x, y (up), z in m.
    pub at: [f32; 3],
    /// Its dungeon floor's label, in a map with floors, or its room
    /// plan's floor.
    pub floor: Option<String>,
    /// The room plan it draws on, as a check's ([`Pin::room`]).
    pub room: Option<String>,
    /// The pause map's area it stands in, as a check's ([`Pin::stands_in`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub stands_in: Option<String>,
}

/// A dungeon's front door, where it stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FrontDoor {
    /// The dungeon behind it in vanilla, by `--door`'s id.
    pub id: String,
    pub label: String,
    /// That dungeon's map.
    pub dungeon: String,
    /// The map it stands in, and where.
    pub map: String,
    pub at: [f32; 3],
}

/// Each spot with a placement, pinned once in each map placing it (a
/// child and an adult map share a hash). A check no map file places stands
/// in for another placement: a silver rupee's where its rupee does, a gift
/// where its giver does. A check in a [`LEFT_OUT`] map pins at each way
/// in. A dungeon check takes its floor from its name, else from its height
/// on the `floors` the caller already read. A check in a room plan names
/// it, and takes its floor from the room's floors in `floors`, by the
/// room's name: a grotto's check, and one in a room past its picture's
/// edge ([`super::past`]).
pub fn pins_on(
    romfs: &Romfs,
    floors: &HashMap<String, Floors>,
    spots: &[Spot],
) -> Result<Vec<Pin>> {
    let mut pins = posed(romfs, floors, spots)?;
    super::past::roomed(&mut pins, super::past::past()?);
    for p in &mut pins {
        if let Some(room) = &p.room {
            p.floor = floors.get(room).map(|f| f.of(p.hash, p.at[1]));
        }
    }
    for p in &mut pins {
        p.stands_in = standing_in(romfs, &p.map, p.at, p.room.as_deref())?;
    }
    Ok(pins)
}

/// The area the spot `at` stands in, on a map the pause map splits between
/// areas (the field's, holding the lake and the ranch), so each area's map
/// shows what's its own alone. A spot in a room plan draws on that plan, and
/// a map holding one area names none.
pub(super) fn standing_in(
    romfs: &Romfs,
    map: &str,
    at: [f32; 3],
    room: Option<&str>,
) -> Result<Option<String>> {
    static SPLIT: PerDump<Arc<HashMap<MapName, Regions>>> = PerDump::new();
    let split = SPLIT.get(romfs, || Ok(Arc::new(Regions::all(romfs)?)))?;
    Ok(match room {
        Some(_) => None,
        None => (split.get(&MapName::of(map)))
            .and_then(|r| r.at(at))
            .map(str::to_owned),
    })
}

/// [`pins_on`], each check where it stands: the grottos' in their rooms,
/// none in a room past its picture's edge.
pub fn posed(romfs: &Romfs, floors: &HashMap<String, Floors>, spots: &[Spot]) -> Result<Vec<Pin>> {
    let mut stand_ins = super::givers::givers(romfs)?;
    let silver = crate::silver::spots(romfs)?;
    for &(_, rupee, copy) in &silver {
        stand_ins.insert(copy, vec![rupee]);
    }
    let silver: HashSet<u64> = silver.iter().map(|s| s.2).collect();
    let mut beside = HashSet::new();
    for (name, flow) in BESIDE {
        let check = crate::check_names::named(name).with_context(|| format!("no check {name}"))?;
        let gift = first_of(flow).context("no gift there")?;
        let givers = stand_ins.get(&gift.hash()).cloned().unwrap_or_default();
        stand_ins.insert(check, givers);
        beside.insert(check);
    }
    let mut by_area: BTreeMap<&str, Vec<&Spot>> = BTreeMap::new();
    spots
        .iter()
        .for_each(|s| by_area.entry(&s.area).or_default().push(s));
    let grottos = super::grottos::grottos()?;
    let ways = ways_in(romfs)?;
    let mut out = Vec::new();
    for (area, spots) in by_area {
        let maps: Vec<_> = (crate::placed::poses_in(romfs, &AreaName::of(area))?.into_iter())
            .map(|(map, poses)| (MapName::of(crate::world::plain_map(&map)), poses))
            .collect();
        let mut pinned = HashSet::new();
        for spot in spots {
            for (map, pose) in (maps.iter()).filter_map(|(m, poses)| {
                let stand_in = stand_ins.get(&spot.hash).into_iter().flatten();
                let own = (!beside.contains(&spot.hash)).then_some(&spot.hash);
                let pose = (own.into_iter())
                    .chain(stand_in)
                    .find_map(|h| poses.get(h))?;
                Some((*m, pose))
            }) {
                let placed = match ways.get(&map) {
                    Some(ways) => ways.clone(),
                    None => vec![(map, pose.at)],
                };
                for (map, at) in placed {
                    if pinned.contains(&(spot.hash, map)) {
                        continue;
                    }
                    // Two puzzles can stand their rupees on the same spots (the
                    // Boulder Room's two doors): one pin speaks for both checks.
                    if silver.contains(&spot.hash)
                        && let Some(twin) = (out.iter_mut()).find(|p: &&mut Pin| {
                            silver.contains(&p.hash) && p.map == map && stacked(p.at, at)
                        })
                    {
                        twin.also.push(spot.hash);
                        continue;
                    }
                    let floor = (floors.get(map.get())).map(|f| {
                        named_floor(&spot.custom).unwrap_or_else(|| f.of(spot.hash, at[1]))
                    });
                    pinned.insert((spot.hash, map));
                    out.push(Pin {
                        hash: spot.hash,
                        also: Vec::new(),
                        map: map.to_string(),
                        at,
                        floor,
                        room: (grottos.check(&map, spot.hash)).or_else(|| grottos.under(&map, at)),
                        stands_in: None,
                    });
                }
            }
        }
    }
    Ok(out)
}

/// A ride the rule files take into a [`LEFT_OUT`] map: the map it leaves
/// from and the arrival point it leaves beside, spelled as rule files
/// spell them, and the map it leads to.
struct WayIn {
    from: MapName,
    leaves: String,
    to: MapName,
}

/// The rides into [`LEFT_OUT`] maps that leave from an arrival point, read
/// once: the Dream World's beds.
fn rides_in() -> Result<&'static [WayIn]> {
    static RIDES: OnceLock<Vec<WayIn>> = OnceLock::new();
    let book = crate::rules::Book::built_in()?;
    Ok(RIDES.get_or_init(|| {
        (book.rides.iter())
            .filter_map(|r| {
                let to = MapName::of(crate::world::plain_map(&r.to));
                Some(WayIn {
                    from: MapName::of(&r.from),
                    leaves: r.leaves.clone().filter(|_| LEFT_OUT.contains(&&to))?,
                    to,
                })
            })
            .collect()
    }))
}

/// Each way into each [`LEFT_OUT`] map, by that map: the map it leaves
/// from, drawn, and where.
type WaysIn = HashMap<MapName, Vec<(MapName, [f32; 3])>>;

/// Each way into a [`LEFT_OUT`] map. A bed into the Dream World stands
/// beside the spot Link wakes on, which its ride leaves from. The rule files
/// lead it to the rest room alone, and it's the way into every room there.
fn ways_in(romfs: &Romfs) -> Result<WaysIn> {
    let rides = rides_in()?;
    let mut placed = HashMap::new();
    for r in rides {
        let read = || Ok(Map::open(romfs, &r.from)?.placements());
        cached(&mut placed, r.from, read)?;
    }
    let mut ways = ways_from(rides, &placed)?;
    let beds = ways.get(map::BOSS_RUSH_INTERVAL_ROOM).cloned();
    for room in LEFT_OUT {
        ways.entry(*room)
            .or_insert_with(|| beds.clone().unwrap_or_default());
    }
    Ok(ways)
}

/// Each of `rides` at its arrival point among the start positions `placed`
/// in its map, by the map it leads to.
fn ways_from(
    rides: &[WayIn],
    placed: &HashMap<MapName, Vec<crate::placed::Placement>>,
) -> Result<WaysIn> {
    let mut out = WaysIn::new();
    for r in rides {
        let spelled = crate::logic::regions::spelled;
        let start = (placed.get(&r.from).into_iter().flatten())
            .filter(|p| *actor::START_POS == p.name)
            .find(|p| p.label.as_deref().map(spelled).as_deref() == Some(r.leaves.as_str()))
            .with_context(|| format!("{} has no arrival {}", r.from, r.leaves))?;
        let from = MapName::of(crate::world::plain_map(&r.from));
        let way = (from, start.pose.at);
        out.entry(r.to).or_default().push(way);
    }
    Ok(out)
}

/// Whether two points are one spot to the eye: a hand's width apart at most.
fn stacked(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 0.5)
}

/// Every named gossip stone, once in each map placing it: most stand in a
/// child and an adult map. A stone with no name reads no line of its own,
/// so it's left out. A stone in a grotto names it, on the grotto's floors in
/// `floors`.
pub fn stones(romfs: &Romfs, floors: &HashMap<String, Floors>) -> Result<Vec<HintPin>> {
    let grottos = super::grottos::grottos()?;
    let files = crate::checks::banc_files(romfs)?;
    let areas: BTreeSet<&str> = files.iter().filter_map(|r| banc_area(r)).collect();
    let mut out: Vec<HintPin> = Vec::new();
    for area in areas {
        let placed = crate::placed::placed_by_map(romfs, |rel| banc_area(rel) == Some(area))?;
        for (map, placements) in placed {
            let map = MapName::of(crate::world::plain_map(&map));
            let named = (placements.iter())
                .filter(|p| *actor::OBJ_GOSSIP_STONE_A_01 == p.name)
                .filter_map(|p| Some((p.label.as_ref()?, p.pose.at)));
            for (name, at) in named {
                if (out.iter()).any(|s| s.name == *name && s.map == map) {
                    continue;
                }
                let room = grottos.stone(&map, name);
                let on = room.as_deref().unwrap_or(map.get());
                out.push(HintPin {
                    name: name.clone(),
                    map: map.to_string(),
                    area: area.to_owned(),
                    at,
                    floor: floors.get(on).map(|f| f.at(at[1])),
                    stands_in: standing_in(romfs, map.get(), at, room.as_deref())?,
                    room,
                });
            }
        }
    }
    Ok(out)
}

/// Each placement a dedicated hint is told from, as a spot named for its
/// teller: what pins it as a check pins.
pub fn teller_spots() -> Vec<Spot> {
    (Teller::ALL.iter())
        .flat_map(|t| t.stands.iter().map(move |s| (t, s)))
        .filter_map(|(teller, (area, stand))| match stand {
            Stand::Placed(at) => Some(Spot {
                custom: teller.title.to_owned(),
                hash: *at,
                area: area.to_string(),
                ..Spot::default()
            }),
            Stand::Ours(..) => None,
        })
        .collect()
}

/// Every teller of a dedicated hint, once in each map it's told in.
pub fn tellers(romfs: &Romfs, floors: &HashMap<String, Floors>) -> Result<Vec<HintPin>> {
    let placed = pins_on(romfs, floors, &teller_spots())?;
    let mut out = Vec::new();
    for teller in Teller::ALL {
        for (area, stand) in teller.stands {
            let pin = |map: &str, at: [f32; 3], floor, room, stands_in| HintPin {
                name: teller.name.to_owned(),
                map: map.to_owned(),
                area: area.to_string(),
                at,
                floor,
                room,
                stands_in,
            };
            match stand {
                Stand::Placed(hash) => {
                    out.extend((placed.iter().filter(|q| q.hash == *hash)).map(|q| {
                        let (floor, room) = (q.floor.clone(), q.room.clone());
                        pin(&q.map, q.at, floor, room, q.stands_in.clone())
                    }))
                }
                Stand::Ours(map, at) => {
                    let floor = floors.get(map.get()).map(|f| f.at(at[1]));
                    let stands_in = standing_in(romfs, map.get(), *at, None)?;
                    out.push(pin(map.get(), *at, floor, None, stands_in));
                }
            }
        }
    }
    Ok(out)
}

/// Where each hint of `report` is told: its stones, then its tellers. A
/// seed without one kind has none of its pins.
pub fn hints(
    romfs: &Romfs,
    floors: &HashMap<String, Floors>,
    report: &Report,
) -> Result<Vec<HintPin>> {
    let mut out = match report.stones.is_empty() {
        true => vec![],
        false => stones(romfs, floors)?,
    };
    if !report.special.is_empty() {
        let mut tellers = tellers(romfs, floors)?;
        tellers.retain(|t| report.special.iter().any(|h| h.name == t.name));
        out.extend(tellers);
    }
    Ok(out)
}

/// Every check a seed can shuffle, as the spots a seed's report lists:
/// for dump tests and probes that pin them all.
pub fn every_check(romfs: &Romfs) -> Result<Vec<Spot>> {
    Ok(bare(&crate::ledger::every_shuffle_roster(romfs)?))
}

/// `checks` as spots that hold nothing: enough to pin them by.
pub fn bare(checks: &[ItemCheck]) -> Vec<Spot> {
    (checks.iter())
        .map(|c| Spot {
            custom: crate::check_names::of(c.hash)
                .unwrap_or_default()
                .to_owned(),
            hash: c.hash,
            area: c.area.to_string(),
            ..Spot::default()
        })
        .collect()
}

/// The floor a check's name says, like `1F` in "Dodongos Cavern 1F Map
/// Chest".
fn named_floor(name: &str) -> Option<String> {
    (name.split_whitespace())
        .find(|w| super::art::level(w).is_some())
        .map(str::to_owned)
}

/// A dungeon map's floors, lowest first, each with its ground height, and
/// each room's lowest and highest floor.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Floors {
    grounds: Vec<(i32, f32)>,
    rooms: HashMap<i32, (i32, i32)>,
    /// Each placement's level where a floor plan says it, by hash.
    placed: HashMap<u64, i32>,
}

/// How far under a floor's ground still counts as that floor, in m.
const GIVE: f32 = 1.0;

impl Floors {
    /// A floor plan's floors: `grounds` by height, `placed` by placement.
    pub fn planned(grounds: Vec<(i32, f32)>, placed: HashMap<u64, i32>) -> Self {
        Floors {
            grounds,
            rooms: HashMap::new(),
            placed,
        }
    }

    /// The floor placement `hash` at height `y` stands on.
    fn of(&self, hash: u64, y: f32) -> String {
        match self.placed.get(&hash) {
            Some(&level) => super::art::label(level),
            None => self.at(y),
        }
    }

    /// The floor at height `y`: the highest whose ground is at or below it,
    /// with a little give for a check standing on the floor's edge.
    pub fn at(&self, y: f32) -> String {
        super::art::label(self.level(y))
    }

    /// How high floor `label`'s ground is, when the map has it.
    pub fn ground(&self, label: &str) -> Option<f32> {
        let mut grounds = self.grounds.iter();
        let found = grounds.find(|(l, _)| super::art::label(*l) == label);
        found.map(|g| g.1)
    }

    /// Each floor by its label, the lowest first, and how high it goes: no
    /// height for the highest.
    pub fn tops(&self) -> Vec<(String, Option<f32>)> {
        let next = self.grounds.iter().skip(1).map(|g| Some(g.1 - GIVE));
        (self.grounds.iter().zip(next.chain([None])))
            .map(|((level, _), top)| (super::art::label(*level), top))
            .collect()
    }

    /// From how low to how high floor `label` goes, as [`Self::at`] tells
    /// them apart, when the map has it.
    pub fn band(&self, label: &str) -> Option<[f32; 2]> {
        let at = (self.grounds.iter()).position(|(l, _)| super::art::label(*l) == label)?;
        let from = |i: usize| self.grounds.get(i).map(|g| g.1 - GIVE);
        Some([
            if at == 0 { f32::MIN } else { from(at)? },
            from(at + 1).unwrap_or(f32::MAX),
        ])
    }

    fn level(&self, y: f32) -> i32 {
        (self.grounds.iter().rev())
            .find(|(_, ground)| *ground <= y + GIVE)
            .or(self.grounds.first())
            .map_or(1, |f| f.0)
    }

    /// The floor the game's map shows for Link at height `y` in `room`:
    /// his height's, kept within the room's floors (dungeon map floors
    /// research).
    pub fn shown(&self, room: i32, y: f32) -> String {
        let level = self.level(y);
        let level = match self.rooms.get(&room) {
            Some(&(low, high)) => level.clamp(low, high),
            None => level,
        };
        super::art::label(level)
    }
}

/// Each dungeon map's floors, from `MapParam`: floor `i` is level
/// `MinFloor + i`, where 0 is 1F and -1 is B1.
pub fn dungeon_floors(romfs: &Romfs) -> Result<HashMap<String, Floors>> {
    let found = romfs.search(MAP_PARAM)?;
    let (path, data) = (found.iter())
        .find(|(p, _)| !p.starts_with(DLC))
        .context("no map params")?;
    let doc = BymlDoc::parse(&romfs.dicts().decompress(path, data)?)?;
    let mut out = HashMap::new();
    for (map, param) in doc.root.as_map()?.iter() {
        let param = param.as_map()?;
        let (Some(min), Some(list)) = (param.get("MinFloor"), param.get("Floor")) else {
            continue;
        };
        let min = float(min).context("MinFloor")? as i32;
        let grounds = (list.as_array()?.iter())
            .map(|f| f.as_map().ok().and_then(|f| float(f.get("TransY")?)))
            .collect::<Option<Vec<f32>>>()
            .context("a floor without TransY")?;
        let levels = (0..).map(|i| super::art::level_of(min + i));
        let rooms = (param
            .get("Room")
            .map(|r| r.as_array())
            .transpose()?
            .unwrap_or_default()
            .iter())
        .enumerate()
        .filter_map(|(i, room)| {
            let list = room.look("Floor")?.as_array().ok()?;
            let levels: Vec<i32> = list
                .iter()
                .filter_map(|f| float(f).map(|f| super::art::level_of(f as i32)))
                .collect();
            Some((i as i32, (*levels.iter().min()?, *levels.iter().max()?)))
        })
        .collect();
        out.insert(
            map.to_string(),
            Floors {
                grounds: levels.zip(grounds).collect(),
                rooms,
                placed: HashMap::new(),
            },
        );
    }
    Ok(out)
}

/// What Follow shows for Link at height `y` on `map` (in a dungeon, in
/// `room`): the map whose picture draws it, and his floor where it has floors.
pub fn followed(
    floors: &HashMap<String, Floors>,
    map: &MapName,
    room: Option<i32>,
    y: f32,
) -> (MapName, Option<String>) {
    let map = MapName::of(crate::world::plain_map(map));
    let floor = (floors.get(map.get())).map(|f| match room {
        Some(room) => f.shown(room, y),
        None => f.at(y),
    });
    (map, floor)
}

/// Each dungeon's front door on every map placing it, child and adult
/// alike: the ways in from another map among `links`.
pub fn doors(links: &[super::links::Link]) -> Vec<FrontDoor> {
    (Dungeon::ALL.iter())
        .flat_map(|d| {
            let dungeon = d.name().get();
            (links.iter())
                .filter(move |l| l.to == dungeon && l.map != dungeon)
                .map(move |l| FrontDoor {
                    id: d.to_string(),
                    label: d.label().to_owned(),
                    dungeon: dungeon.to_owned(),
                    map: l.map.clone(),
                    at: l.at,
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;

    /// A left-out map's way in is each ride into it, at the start position
    /// it leaves beside, in the map drawing the one it leaves from.
    #[test]
    fn a_left_out_map_is_entered_where_its_rides_leave() {
        needs_names!();
        let placed = |name: &str, label: &str, at: [f32; 3]| crate::placed::Placement {
            name: name.to_owned(),
            hash: None,
            label: Some(label.to_owned()),
            pose: crate::placed::Pose {
                at,
                rotate: [0.0; 3],
                scale: [1.0; 3],
            },
            presence: None,
        };
        let start = actor::START_POS.get();
        let placed = HashMap::from([
            (
                MapName::of("FakeTown_Child"),
                vec![
                    placed("FakeBed", "WakeFromFakeDream", [9.0, 0.0, 9.0]),
                    placed(start, "WakeFromFakeDream", [1.0, 0.0, 2.0]),
                ],
            ),
            (
                MapName::of("FakeFarm_Adult_Alternative"),
                vec![placed(start, "WakeFromFakeDream", [3.0, 0.0, 4.0])],
            ),
        ]);
        let ride = |from: &str| WayIn {
            from: MapName::of(from),
            leaves: "wake-from-fake-dream".into(),
            to: *LEFT_OUT[0],
        };
        let rides = [ride("FakeTown_Child"), ride("FakeFarm_Adult_Alternative")];
        let ways = ways_from(&rides, &placed).unwrap();
        assert_eq!(
            ways[LEFT_OUT[0]],
            [
                (MapName::of("FakeTown_Child"), [1.0, 0.0, 2.0]),
                (MapName::of("FakeFarm_Adult"), [3.0, 0.0, 4.0]),
            ]
        );
        let nowhere = ways_from(&[ride("FakeShed_Child")], &placed);
        assert!(nowhere.is_err(), "a ride from no arrival is an error");
    }

    #[test]
    fn a_name_gives_its_floor_and_height_gives_the_rest() {
        assert_eq!(
            named_floor("Fake Cavern 1F Map Chest").as_deref(),
            Some("1F")
        );
        assert_eq!(
            named_floor("Fake Well B2 Lens Chest").as_deref(),
            Some("B2")
        );
        assert_eq!(named_floor("Fake Fields Big Chest"), None);
        let floors = Floors {
            grounds: vec![(-1, 0.0), (1, 10.0), (2, 20.0)],
            rooms: HashMap::from([(3, (1, 1))]),
            placed: HashMap::from([(7, 2)]),
        };
        assert_eq!(floors.of(7, -5.0), "2F", "a floor plan's storey wins");
        assert_eq!(floors.of(8, -5.0), "B1");
        assert_eq!(floors.at(-5.0), "B1");
        assert_eq!(floors.at(9.5), "1F");
        assert_eq!(floors.at(25.0), "2F");
        assert_eq!(floors.shown(3, 25.0), "1F", "kept within its room's floors");
        assert_eq!(floors.shown(9, 25.0), "2F");
        assert_eq!(floors.band("B1"), Some([f32::MIN, 9.0]));
        assert_eq!(floors.band("1F"), Some([9.0, 19.0]));
        assert_eq!(floors.band("2F"), Some([19.0, f32::MAX]));
        assert_eq!(floors.band("B3"), None);
        let tops = floors.tops();
        let tops: Vec<_> = tops.iter().map(|(l, y)| (l.as_str(), *y)).collect();
        assert_eq!(tops, [("B1", Some(9.0)), ("1F", Some(19.0)), ("2F", None)]);
        assert_eq!(
            (floors.ground("2F"), floors.ground("B3")),
            (Some(20.0), None)
        );
    }

    #[test]
    fn every_silver_rupee_check_stands_where_its_rupee_does() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spots = crate::silver::spots(&romfs).unwrap();
        let checks: Vec<Spot> = (spots.iter())
            .map(|&(map, _, copy)| Spot {
                hash: copy,
                area: map.to_string(),
                ..Spot::default()
            })
            .collect();
        let floors = dungeon_floors(&romfs).unwrap();
        let pinned: std::collections::HashSet<u64> = (pins_on(&romfs, &floors, &checks).unwrap())
            .into_iter()
            .flat_map(|p| std::iter::once(p.hash).chain(p.also))
            .collect();
        let lost: Vec<u64> = (spots.iter())
            .map(|s| s.2)
            .filter(|h| !pinned.contains(h))
            .collect();
        assert!(lost.is_empty(), "no pin: {lost:?}");
    }

    #[test]
    fn stacked_silver_rupees_share_a_pin() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spots = crate::silver::spots(&romfs).unwrap();
        let checks: Vec<Spot> = (spots.iter())
            .map(|&(map, _, copy)| Spot {
                hash: copy,
                area: map.to_string(),
                ..Spot::default()
            })
            .collect();
        let floors = dungeon_floors(&romfs).unwrap();
        let pins = pins_on(&romfs, &floors, &checks).unwrap();
        for (i, p) in pins.iter().enumerate() {
            let twin = pins[..i]
                .iter()
                .find(|q| q.map == p.map && stacked(q.at, p.at));
            assert!(twin.is_none(), "two pins at {:?}", p.at);
        }
        // Every check is on a pin, and only the Boulder Room's share one.
        let on: Vec<u64> = (pins.iter())
            .flat_map(|p| std::iter::once(p.hash).chain(p.also.iter().copied()))
            .collect();
        assert!(spots.iter().all(|s| on.contains(&s.2)));
        let shared: Vec<&Pin> = pins.iter().filter(|p| !p.also.is_empty()).collect();
        assert_eq!(shared.len(), crate::silver::PER_PUZZLE);
        assert!(shared.iter().all(|p| p.also.len() == 1));
    }

    /// The Dream World's chests pin at each bed that takes Link there, at
    /// either age: the Market house's, and the ranch house's in the
    /// field's map.
    #[test]
    fn the_dream_world_s_checks_pin_at_each_bed() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        needs_names!();
        use crate::known::area;
        let floors = dungeon_floors(&romfs).unwrap();
        let pinned = |check: Check| {
            let spot = Spot {
                hash: check.hash(),
                area: area::DREAM_WORLD.to_string(),
                ..Spot::default()
            };
            pins_on(&romfs, &floors, &[spot]).unwrap()
        };
        let pins = pinned(Check::DreamWorldBossRushChest1);
        let beds =
            |pins: &[Pin]| -> Vec<_> { pins.iter().map(|p| (p.map.clone(), p.at)).collect() };
        for check in [
            Check::DreamWorldGohmaGrass1,
            Check::DreamWorldWolfosGrass1,
            Check::DreamWorldLizalfosPot1,
            Check::DreamWorldGerudoThiefPot1,
            Check::DreamWorldGanondorfPot1,
        ] {
            assert_eq!(beds(&pinned(check)), beds(&pins), "{check:?}");
        }
        let maps: BTreeSet<&str> = pins.iter().map(|p| p.map.as_str()).collect();
        assert!(!pins.iter().any(Pin::left_out), "{maps:?}");
        for m in [
            map::MARKET_CHILD,
            map::HYRULE_FIELD_CHILD,
            map::HYRULE_FIELD_ADULT,
            map::GORON_CITY_CHILD,
            map::KAKARIKO_VILLAGE_ADULT,
            map::GERUDO_VALLEY_ADULT,
        ] {
            assert!(maps.contains(m.get()), "no bed in {m}: {maps:?}");
        }
        assert_eq!(maps.len(), pins.len(), "one bed a map");
        let regions = crate::area_volumes::Regions::all(&romfs).unwrap();
        for p in pins.iter().filter(|p| p.map.starts_with("HyruleField")) {
            let at = regions.get(&MapName::of(&p.map)).and_then(|r| r.at(p.at));
            assert_eq!(at, Some("LonLonRanch"), "{p:?}");
        }
    }

    /// The field's map holds the lake and the ranch: each of its pins names
    /// the area its spot stands in, so each area's map shows its own checks
    /// alone. A pin in a room plan, and one on a map holding one area, name
    /// none.
    #[test]
    fn a_pin_on_a_map_holding_several_areas_names_the_one_it_stands_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let floors = dungeon_floors(&romfs).unwrap();
        let pins = pins_on(&romfs, &floors, &every_check(&romfs).unwrap()).unwrap();
        let field = [map::HYRULE_FIELD_CHILD.get(), map::HYRULE_FIELD_ADULT.get()];
        let on = |map: &str| -> Vec<&Pin> {
            pins.iter()
                .filter(move |p| p.map == map && p.room.is_none())
                .collect()
        };
        let unnamed: Vec<&Pin> = field
            .iter()
            .flat_map(|m| on(m))
            .filter(|p| p.stands_in.is_none())
            .collect();
        assert!(unnamed.is_empty(), "no area named: {unnamed:?}");
        let named: BTreeSet<&str> = field
            .iter()
            .flat_map(|m| on(m))
            .filter_map(|p| p.stands_in.as_deref())
            .collect();
        assert_eq!(
            named,
            BTreeSet::from(["HyruleField", "LakeHylia", "LonLonRanch"])
        );
        let area_of = |prefix: &str| -> BTreeSet<&str> {
            field
                .iter()
                .flat_map(|m| on(m))
                .filter(|p| crate::check_names::of(p.hash).is_some_and(|n| n.starts_with(prefix)))
                .filter_map(|p| p.stands_in.as_deref())
                .collect()
        };
        for (prefix, area) in [
            ("LH ", "LakeHylia"),
            ("LLR ", "LonLonRanch"),
            ("HF ", "HyruleField"),
        ] {
            assert_eq!(area_of(prefix), BTreeSet::from([area]), "{prefix}");
        }
        assert!(
            pins.iter()
                .filter(|p| p.room.is_some())
                .all(|p| p.stands_in.is_none()),
            "a room plan's pin names an area",
        );
        let forest: Vec<&Pin> = pins
            .iter()
            .filter(|p| p.map == map::KOKIRI_FOREST_CHILD.get())
            .collect();
        assert!(
            forest.iter().all(|p| p.stands_in.is_none()),
            "a map holding one area named one"
        );
    }

    /// A gossip stone names its area as a check does.
    #[test]
    fn a_stone_on_a_map_holding_several_areas_names_the_one_it_stands_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let stones = stones(&romfs, &dungeon_floors(&romfs).unwrap()).unwrap();
        let named = |map: &str| -> BTreeSet<Option<&str>> {
            (stones.iter())
                .filter(|s| s.map == map && s.room.is_none())
                .map(|s| s.stands_in.as_deref())
                .collect()
        };
        let field = named(map::HYRULE_FIELD_CHILD.get());
        assert!(field.contains(&Some("LakeHylia")), "{field:?}");
        assert!(!field.contains(&None), "{field:?}");
        let forest = named(map::KOKIRI_FOREST_CHILD.get());
        assert_eq!(forest, BTreeSet::from([None]));
    }

    #[test]
    fn every_dungeon_has_its_front_door_on_a_map() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let regions = crate::area_volumes::Regions::all(&romfs).unwrap();
        let floors = dungeon_floors(&romfs).unwrap();
        let links = super::super::links::links(&romfs, &floors, &regions).unwrap();
        let doors = doors(&links);
        // The Deku Tree's door stands in both ages' Kokiri Forest.
        let deku: Vec<&str> = (doors.iter())
            .filter(|d| d.dungeon == map::INSIDE_THE_DEKU_TREE.get())
            .map(|d| d.map.as_str())
            .collect();
        assert!(deku.contains(&map::KOKIRI_FOREST_CHILD.get()), "{deku:?}");
        assert!(deku.contains(&map::KOKIRI_FOREST_ADULT.get()), "{deku:?}");
        let missing: Vec<&Dungeon> = (Dungeon::ALL.iter())
            .filter(|d| !doors.iter().any(|door| door.id == d.word()))
            .collect();
        assert!(missing.is_empty(), "no door found for {missing:?}");
    }
}
