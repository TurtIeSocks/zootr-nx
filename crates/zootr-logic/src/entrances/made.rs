//! Made doors: loading zones the game has none of, built at a doorway from
//! the pieces of its own entrance sets (total entrance spec, "Made doors").
//! Each doorway gets two, so the one Link meets first says which way he's
//! going. He lands past both.
//!
//! A map change starts its arrival from the door bearing the arrival
//! point's name, so each zone is a whole entrance set named for the
//! arrival on its own side: its area, its door, its two anchors, its
//! arrival point and the logic group tying them together.

use anyhow::{Context, Result, ensure};
use ounce_formats::Byml;

use super::{BLOCK, Block, DOOR_ACTOR};
use crate::checks::{DYNAMIC, GYAML, SCALE, placement, referring, triple};
use crate::known::{MapName, actor, field, scene};
use crate::start_pos;

/// A doorway a made door stands in, between its near side (a hallway, the
/// field) and its far side (a room). Each distance is in metres past the
/// doorway, into the room.
pub(super) struct Doorway {
    /// The doorway's middle, on the floor.
    pub at: [f32; 3],
    /// The way into the room, flat and of length 1.
    pub way: [f32; 2],
    /// How far each zone reaches to either side of the way.
    pub wide: f32,
    /// Where the way in's area starts and ends, then the way back's, which
    /// lies past the way in's, or in the hallway where a door leads him
    /// there. Deep where Link may run through: a thin one misses him.
    pub zones: [[f32; 2]; 2],
    /// Where Link lands on the near side, then on the far side.
    pub lands: [f32; 2],
    /// The floor's height where he lands on the near side, then on the far
    /// side, where it isn't the doorway's.
    pub floors: [Option<f32>; 2],
}

/// The side of its doorway a made way stands on, and leads away from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Side {
    /// The hallway's or the field's: it leads into the room.
    Near,
    /// The room's: it leads out.
    Far,
}

impl Side {
    /// Its place in a [`Doorway`]'s pairs.
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn other(self) -> Self {
        match self {
            Side::Near => Side::Far,
            Side::Far => Side::Near,
        }
    }

    /// 1 into the room, -1 out of it.
    fn sign(self) -> f32 {
        match self {
            Side::Near => 1.0,
            Side::Far => -1.0,
        }
    }
}

/// One made way: the doorway and side it stands on, its door's name, where
/// it leads, the first of its run of hashes and its logic module.
pub(super) struct Way<'a> {
    pub doorway: &'a Doorway,
    pub side: Side,
    pub name: &'a str,
    pub block: Block,
    pub hash: u64,
    pub module: String,
    /// The other areas its module wants, by the names it knows them by:
    /// where each starts and ends past the doorway. Two at most, and one
    /// beside a warp circle.
    pub areas: Vec<(&'static str, [f32; 2])>,
    /// Whether a warp circle shows its zone.
    pub circle: bool,
    /// The event its zone starts.
    pub event: &'a str,
}

/// How far past its zone Link walks on as the screen fades, where nothing
/// lies past it.
const WALK_ON: f32 = 0.7;

impl Doorway {
    /// Whether a door leads Link to the way back, which then lies on its
    /// near side.
    pub fn door_out(&self) -> bool {
        self.zones[1][1] <= 0.0
    }

    /// How far in Link stops walking as the screen of `side`'s zone fades:
    /// between the two where he walks from one to the other. Walked on into
    /// the other zone, he'd set off both, and neither takes him.
    pub fn stops(&self, side: Side) -> f32 {
        let [[_, into], [out, _]] = self.zones;
        match side {
            _ if !self.door_out() => (into + out) / 2.0,
            Side::Near => into + WALK_ON,
            Side::Far => out - WALK_ON,
        }
    }

    /// How far past the doorway [`super::blows::INSIDE`] reaches, for the way on
    /// `side`: around where Link lands in the room, over the room's side of
    /// the doorway, or both where a door leads out, which he can't reach
    /// without crossing it.
    pub fn inside(&self, side: Side) -> [f32; 2] {
        let ([_, [_, out]], [_, lands]) = (self.zones, self.lands);
        match side {
            Side::Near => [lands - 0.5, lands + 1.5],
            Side::Far if self.door_out() => [0.5, lands + 1.5],
            Side::Far => [0.5, out],
        }
    }

    /// The placement `hash`, an area over what [`super::blows::INSIDE`] reaches for
    /// the way back.
    pub fn in_the_room(&self, hash: u64) -> Byml {
        self.area(hash, self.inside(Side::Far), self.floor(Side::Far))
    }

    /// The placement `hash`, an area from `from` to `to` past the doorway: a
    /// box of its scale each way, turned to the doorway.
    fn area(&self, hash: u64, [from, to]: [f32; 2], floor: f32) -> Byml {
        let size = triple([self.wide, 2.0, (to - from) / 2.0]);
        let at = self.point((from + to) / 2.0, floor - 0.5);
        let turn = self.facing(Side::Near);
        placement(actor::AREA.get(), hash, at, turn, vec![(SCALE, size)])
    }

    /// The point `past` metres past the doorway, at height `y`.
    fn point(&self, past: f32, y: f32) -> Byml {
        triple(self.spot(past, y))
    }

    /// [`Self::point`], as numbers.
    fn spot(&self, past: f32, y: f32) -> [f32; 3] {
        let [x, _, z] = self.at;
        [x + self.way[0] * past, y, z + self.way[1] * past]
    }

    /// The floor's height under `side`'s zone.
    fn zone_floor(&self, side: Side) -> f32 {
        self.floor(if self.door_out() { Side::Near } else { side })
    }

    /// The floor's height on `side`.
    fn floor(&self, side: Side) -> f32 {
        self.floors[side.index()].unwrap_or(self.at[1])
    }

    /// Where Link lands on `side`.
    pub fn lands(&self, side: Side) -> [f32; 3] {
        self.spot(self.lands[side.index()], self.floor(side))
    }

    /// Where Link lands on `side`, and the turn he lands with: away from
    /// the door.
    pub fn landing(&self, side: Side) -> (Byml, Byml) {
        (triple(self.lands(side)), self.facing(side.other()))
    }

    /// The turn of one walking away from `side`.
    fn facing(&self, side: Side) -> Byml {
        triple([0.0, self.yaw(side), 0.0])
    }

    pub fn yaw(&self, side: Side) -> f32 {
        let s = side.sign();
        (self.way[0] * s).atan2(self.way[1] * s)
    }
}

/// How far behind each zone its horse would wait.
const HORSE: f32 = 3.0;

/// The pieces of one zone, by their place in its run of hashes.
#[derive(Clone, Copy)]
enum Piece {
    Go,
    Horse,
    Area,
    Door,
    Landing,
    Group,
    Inside,
    /// The way back's warp circle, a room's second area, or on a boss way
    /// in's run the area [`super::locks`] adds.
    Spare,
}

impl Way<'_> {
    /// The hash its run keeps for a piece that isn't its own.
    pub fn spare(&self) -> u64 {
        self.hash(Piece::Spare)
    }

    /// The hash of `piece`, which no placement of the game's has.
    fn hash(&self, piece: Piece) -> u64 {
        self.hash + piece as u64
    }

    /// Its zone: its placements and its logic group.
    pub fn zone(&self) -> (Vec<Byml>, Byml) {
        let (d, side) = (self.doorway, self.side);
        let ([from, to], floor) = (d.zones[side.index()], d.zone_floor(side));
        let past = (from + to) / 2.0;
        let behind = past - side.sign() * HORSE;
        let placed = |piece, gyaml: &str, at: Byml, turn: Byml, more: Vec<(&str, Byml)>| {
            placement(gyaml, self.hash(piece), at, turn, more)
        };
        let named = |name: &str| vec![("Name", Byml::from(name))];
        let mut dynamic: Vec<(&str, Byml)> = (BLOCK.iter().map(|k| k.get()))
            .zip(self.block.clone())
            .filter_map(|(k, v)| Some((k, v?)))
            .collect();
        dynamic.push((field::FIRST_EVENT_NAME.get(), self.event.into()));
        let link = |to| {
            let reference = field::REFERENCE.get();
            Byml::from_iter([
                ("Dst", Byml::U64(self.hash(to))),
                (GYAML, reference.into()),
                ("Name", reference.into()),
                ("Src", Byml::U64(self.hash(Piece::Door))),
            ])
        };
        let mut door = named(self.name);
        door.push((DYNAMIC, Byml::from_iter(dynamic)));
        door.push((
            "Links",
            Byml::Array(vec![link(Piece::Go), link(Piece::Horse)]),
        ));
        let anchor = actor::DESTINATION_ANCHOR.get();
        let (lands, turn) = d.landing(side);
        let mut actors = vec![
            placed(
                Piece::Go,
                anchor,
                d.point(d.stops(side), floor),
                d.facing(side),
                named(field::FIELD_DUNGEON_ENTRANCE_GO.get()),
            ),
            placed(
                Piece::Horse,
                anchor,
                d.point(behind, floor),
                d.facing(side.other()),
                named(field::HORSE_POS.get()),
            ),
            d.area(self.hash(Piece::Area), [from, to], floor),
            placed(
                Piece::Door,
                DOOR_ACTOR.get(),
                d.point(past, floor + 4.0),
                d.facing(side),
                door,
            ),
            placed(
                Piece::Landing,
                actor::START_POS.get(),
                lands,
                turn,
                named(self.name),
            ),
        ];
        let reference = |slot: &str, piece| referring(slot, slot, self.hash(piece));
        let mut references = vec![
            reference(field::AREA_6674.get(), Piece::Area),
            reference(
                field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR_57CF.get(),
                Piece::Door,
            ),
        ];
        for (&(slot, reach), piece) in self.areas.iter().zip([Piece::Inside, Piece::Spare]) {
            actors.push(d.area(self.hash(piece), reach, d.floor(Side::Far)));
            references.insert(1, reference(slot, piece));
        }
        if self.circle {
            let (at, turn) = (d.point(past, floor), d.facing(side));
            let circle = actor::OBJ_WARP_POINT_A_01.get();
            actors.push(placed(Piece::Spare, circle, at, turn, vec![]));
        }
        let group = Byml::from_iter([
            (field::HASH.get(), Byml::U64(self.hash(Piece::Group))),
            ("Logic", self.module.clone().into()),
            ("References", Byml::Array(references)),
        ]);
        (actors, group)
    }
}

/// The logic module named `module`, as a group names it: beside the
/// entrance set's own.
pub(super) fn module(module: &str) -> Result<String> {
    let class = field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_LOGIC_MODULE.get();
    let (set, _) = class.rsplit_once('_').context("the module is in no set")?;
    Ok(format!("Logic/Module/{set}/{module}.logic.module.ain"))
}

/// `like`, a door's way into some map, aimed at that map's arrival
/// `arrival` instead, which the plain map change's arrival walks out of.
pub(super) fn aimed(like: &Block, arrival: &str) -> Block {
    let mut block = booting(like, scene::SY_BANC_CHANGE_ARRIVE.get());
    for (key, value) in BLOCK.iter().zip(&mut block) {
        if *key == field::NEXT_START_POS_NAME {
            *value = Some(Byml::String(arrival.into()));
        }
    }
    block
}

/// `like` arriving by `event`, with no first-time event of its own.
pub(super) fn booting(like: &Block, event: &str) -> Block {
    let mut block = like.clone();
    for (key, value) in BLOCK.iter().zip(&mut block) {
        if *key == field::NEXT_EVENT_NAME {
            *value = Some(Byml::String(event.into()));
        } else if *key == field::INIT_EVENT_NAME || *key == field::INIT_EVENT_FLAG {
            *value = None;
        }
    }
    block
}

/// Puts `ways`' zones in the static map `root`, from Banc `rel`.
pub(super) fn place(rel: &str, root: &mut Byml, ways: &[Way]) -> Result<()> {
    for way in ways {
        // A piece each: two, and the warp circle takes the second.
        ensure!(
            way.areas.len() + usize::from(way.circle) <= 2,
            "{rel}: {} has more areas than a way holds",
            way.name
        );
        let (actors, group) = way.zone();
        let map = root.as_mut_map()?;
        for (key, more) in [("Actors", actors), (field::AI_GROUPS.get(), vec![group])] {
            let list = map
                .get_mut(key)
                .with_context(|| format!("{rel}: no {key}"))?;
            list.as_mut_array()?.extend(more);
        }
    }
    Ok(())
}

/// Adds `way`'s arrival point to `root`, the arrival points by map, in
/// `map`'s, like another of that map's.
pub(super) fn arrival(root: &mut Byml, map: &MapName, way: &Way) -> Result<()> {
    let (at, turn) = way.doorway.landing(way.side);
    arrive(root, map, way.name, at, turn)
}

/// [`arrival`], at `at` instead.
pub(super) fn arrival_at(root: &mut Byml, map: &MapName, way: &Way, at: [f32; 3]) -> Result<()> {
    let (_, turn) = way.doorway.landing(way.side);
    arrive(root, map, way.name, triple(at), turn)
}

/// Adds an arrival point named `name` at `at`, turned by `turn`, to
/// `map`'s in the arrival points by map, like another of that map's.
pub(super) fn arrive(
    root: &mut Byml,
    map: &MapName,
    name: &str,
    at: Byml,
    turn: Byml,
) -> Result<()> {
    let maps = root.as_mut_map()?;
    let spots = maps
        .get_mut(map.get())
        .with_context(|| format!("no {map}"))?;
    let spots = spots.as_mut_map()?;
    let like = spots.values().next();
    let mut spot = like.with_context(|| format!("{map} has no spot"))?.clone();
    let keys = spot.as_mut_map()?;
    keys.insert(start_pos::TRANS.into(), at);
    keys.insert(start_pos::ROT.into(), turn);
    spots.insert(name.into(), spot);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_with_more_areas_than_pieces_is_refused() {
        needs_names!();
        let doorway = Doorway {
            at: [0.0; 3],
            way: [0.0, 1.0],
            wide: 1.0,
            zones: [[0.0, 1.0]; 2],
            lands: [1.0; 2],
            floors: [None; 2],
        };
        let way = Way {
            doorway: &doorway,
            side: Side::Near,
            name: "Fake",
            block: Default::default(),
            hash: 1,
            module: String::new(),
            areas: vec![("fake-slot", [0.0, 1.0]); 2],
            circle: true,
            event: "Fake",
        };
        let mut root = Byml::from_iter([("Actors", Byml::Array(vec![]))]);
        let err = place("Fake", &mut root, &[way]).unwrap_err();
        assert!(err.to_string().contains("more areas"), "{err:#}");
    }
}
