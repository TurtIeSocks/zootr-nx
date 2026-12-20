//! Made doors: loading zones the game has none of, built at a doorway from
//! the pieces of its own entrance sets (total entrance spec, "Made doors").
//! Each doorway gets two, one on each side, so the one Link meets first
//! says which way he's going. He lands past both.
//!
//! A map change starts its arrival from the door bearing the arrival
//! point's name, so each zone is a whole entrance set named for the
//! arrival on its own side: its area, its door, its two anchors, its
//! arrival point and the logic group tying them together.

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::{BLOCK, Block, DOOR_ACTOR, blows};
use crate::checks::{DYNAMIC, GYAML, SCALE, placement, triple};
use crate::known::{actor, field, scene};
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
    /// Where the way in's area starts and ends, then the way back's. Deep
    /// where Link may run through: a thin one misses him.
    pub zones: [[f32; 2]; 2],
    /// Where Link lands on the near side, then on the far side.
    pub lands: [f32; 2],
    /// The floor's height past the way back, where it isn't the doorway's.
    pub room_floor: Option<f32>,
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
    /// Whether its module wants [`blows::INSIDE`] too.
    pub inside: bool,
    /// The event its zone starts.
    pub event: &'a str,
}

impl Doorway {
    /// How far in Link walks as either zone's screen fades: between the
    /// two. Walked on into the other zone, he'd set off both, and neither
    /// takes him.
    pub fn between(&self) -> f32 {
        let [[_, into], [out, _]] = self.zones;
        (into + out) / 2.0
    }

    /// How far past the doorway [`blows::INSIDE`] reaches, for the way on
    /// `side`: around where Link lands in the room, or over the room's side
    /// of the doorway.
    fn inside(&self, side: Side) -> [f32; 2] {
        let ([_, [_, out]], [_, lands]) = (self.zones, self.lands);
        match side {
            Side::Near => [lands - 0.5, lands + 1.5],
            Side::Far => [0.5, out],
        }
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

    /// The floor's height on `side`.
    fn floor(&self, side: Side) -> f32 {
        match side {
            Side::Near => self.at[1],
            Side::Far => self.room_floor.unwrap_or(self.at[1]),
        }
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
}

impl Way<'_> {
    /// The hash of `piece`, which no placement of the game's has.
    fn hash(&self, piece: Piece) -> u64 {
        self.hash + piece as u64
    }

    /// Its zone: its placements and its logic group.
    pub fn zone(&self) -> (Vec<Byml>, Byml) {
        let (d, side) = (self.doorway, self.side);
        let ([from, to], floor) = (d.zones[side.index()], d.floor(side));
        let past = (from + to) / 2.0;
        let behind = past - side.sign() * HORSE;
        let placed = |piece, gyaml: &str, at: Byml, turn: Byml, more: Vec<(&str, Byml)>| {
            placement(gyaml, self.hash(piece), at, turn, more)
        };
        let named = |name: &str| vec![("Name", Byml::from(name))];
        // An area is a box of its scale each way, turned to the doorway.
        let area = |piece, [from, to]: [f32; 2], floor: f32| {
            let size = triple([d.wide, 2.0, (to - from) / 2.0]);
            let at = d.point((from + to) / 2.0, floor - 0.5);
            placed(
                piece,
                actor::AREA.get(),
                at,
                d.facing(Side::Near),
                vec![(SCALE, size)],
            )
        };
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
        let anchor = field::DESTINATION_ANCHOR.get();
        let (lands, turn) = d.landing(side);
        let mut actors = vec![
            placed(
                Piece::Go,
                anchor,
                d.point(d.between(), floor),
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
            area(Piece::Area, d.zones[side.index()], floor),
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
        let reference = |slot: &str, piece| {
            Byml::from_iter([
                ("Id", Byml::from(slot)),
                ("Path", slot.into()),
                ("Reference", Byml::U64(self.hash(piece))),
            ])
        };
        let mut references = vec![
            reference(field::AREA_6674.get(), Piece::Area),
            reference(
                field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR_57CF.get(),
                Piece::Door,
            ),
        ];
        if self.inside {
            let room = d.floor(Side::Far);
            actors.push(area(Piece::Inside, d.inside(side), room));
            references.insert(1, reference(blows::INSIDE, Piece::Inside));
        }
        let group = Byml::from_iter([
            ("Hash", Byml::U64(self.hash(Piece::Group))),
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
    let mut block = like.clone();
    for (key, value) in BLOCK.iter().zip(&mut block) {
        if *key == field::NEXT_START_POS_NAME {
            *value = Some(Byml::String(arrival.into()));
        } else if *key == field::NEXT_EVENT_NAME {
            *value = Some(Byml::String(scene::SY_BANC_CHANGE_ARRIVE.get().into()));
        } else if *key == field::INIT_EVENT_NAME || *key == field::INIT_EVENT_FLAG {
            *value = None;
        }
    }
    block
}

/// Puts `ways`' zones in the static map `root`, from Banc `rel`.
pub(super) fn place(rel: &str, root: &mut Byml, ways: &[Way]) -> Result<()> {
    for way in ways {
        let (actors, group) = way.zone();
        let map = root.as_mut_map()?;
        for (key, more) in [("Actors", actors), ("AiGroups", vec![group])] {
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
pub(super) fn arrival(root: &mut Byml, map: &str, way: &Way) -> Result<()> {
    let (at, turn) = way.doorway.landing(way.side);
    arrive(root, map, way.name, at, turn)
}

/// Adds an arrival point named `name` at `at`, turned by `turn`, to
/// `map`'s in the arrival points by map, like another of that map's.
pub(super) fn arrive(root: &mut Byml, map: &str, name: &str, at: Byml, turn: Byml) -> Result<()> {
    let maps = root.as_mut_map()?;
    let spots = maps.get_mut(map).with_context(|| format!("no {map}"))?;
    let spots = spots.as_mut_map()?;
    let like = spots.values().next();
    let mut spot = like.with_context(|| format!("{map} has no spot"))?.clone();
    let keys = spot.as_mut_map()?;
    keys.insert(start_pos::TRANS.into(), at);
    keys.insert(start_pos::ROT.into(), turn);
    spots.insert(name.into(), spot);
    Ok(())
}
