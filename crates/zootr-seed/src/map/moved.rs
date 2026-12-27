//! The pieces of a dungeon the game's own code moves: no tag of theirs says
//! where they are, so each was read from the running game (2026-12-27).

use oot_api::Placement;

use crate::dungeon::Dungeon;
use crate::saved::{
    Bool, DEKU_TREE_ROOM_A_CLEARED, DEKU_TREE_ROOM_E, FIRE_TEMPLE_PILLAR,
    FOREST_TEMPLE_CORRIDOR_ONE, FOREST_TEMPLE_CORRIDOR_TWO, SPIRIT_TEMPLE_LIFT, Saved,
    WATER_TEMPLE_STINGER_ROOM,
};
use crate::world::Presence;

/// What becomes of a piece once it's moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    /// It isn't there any more.
    Gone,
    /// It's only there then.
    Comes,
    /// It's this much higher, in m.
    Up(f32),
    /// It's turned about the line along z through its spot, in degrees from
    /// x to up.
    Turned(f32),
}

/// A piece the game's code moves.
#[derive(Debug)]
pub struct Moved {
    pub piece: Placement,
    pub dungeon: Dungeon,
    /// The floors whose drawing shows whether it's moved, and the states of
    /// theirs it is in.
    pub floors: &'static [&'static str],
    pub states: &'static [u32],
    /// What the game keeps it by, and what that reads once it's moved.
    flag: Saved<Bool>,
    set: bool,
    pub then: Then,
    /// How far over its spot Link stands on it, in m, where its body is no
    /// mesh but a drum.
    pub drum: Option<f32>,
}

/// How far under its spot Link stands on a web of the Deku Tree's, in m.
const SAG: f32 = -0.63;
/// The Forest Temple's floors its corridors are on.
const FOREST: &[&str] = &["2F", "3F"];

const MOVED: [Moved; 12] = {
    const fn web(piece: Placement, floors: &'static [&str], flag: Saved<Bool>) -> Moved {
        Moved {
            piece,
            dungeon: Dungeon::DekuTree,
            floors,
            states: &[0],
            flag,
            set: true,
            then: Then::Gone,
            drum: Some(SAG),
        }
    }
    const fn pillar(piece: Placement, then: Then) -> Moved {
        Moved {
            piece,
            dungeon: Dungeon::FireTemple,
            floors: &["1F", "2F"],
            states: &[1],
            flag: FIRE_TEMPLE_PILLAR,
            set: true,
            then,
            drum: Some(-0.02),
        }
    }
    /// The room a corridor ends in: its floor is flat whichever way it's
    /// drawn.
    const fn corridor(
        piece: Placement,
        states: &'static [u32],
        flag: Saved<Bool>,
        set: bool,
        by: f32,
    ) -> Moved {
        Moved {
            piece,
            dungeon: Dungeon::ForestTemple,
            floors: FOREST,
            states,
            flag,
            set,
            then: Then::Turned(by),
            drum: None,
        }
    }
    const fn lift(piece: Placement) -> Moved {
        Moved {
            piece,
            dungeon: Dungeon::SpiritTemple,
            floors: &["3F", "4F"],
            states: &[2],
            flag: SPIRIT_TEMPLE_LIFT,
            set: true,
            then: Then::Up(133.9 - 153.1),
            drum: None,
        }
    }
    [
        web(
            Placement::DekuTreeLobbyWeb,
            &["1F", "2F", "3F"],
            DEKU_TREE_ROOM_A_CLEARED,
        ),
        web(Placement::DekuTreeBasementWeb, &["B1"], DEKU_TREE_ROOM_E),
        pillar(Placement::FireTemplePillarRaised, Then::Gone),
        pillar(Placement::FireTemplePillarDropped, Then::Comes),
        corridor(
            Placement::ForestTempleCorridor1,
            &[2, 3],
            FOREST_TEMPLE_CORRIDOR_TWO,
            false,
            90.0,
        ),
        corridor(
            Placement::ForestTempleCorridor2,
            &[1, 3],
            FOREST_TEMPLE_CORRIDOR_ONE,
            true,
            -90.0,
        ),
        lift(Placement::SpiritTempleLift),
        lift(Placement::SpiritTempleLiftTarget1),
        lift(Placement::SpiritTempleLiftTarget2),
        lift(Placement::SpiritTempleLiftTarget3),
        lift(Placement::SpiritTempleLiftTarget4),
        Moved {
            piece: Placement::WaterTempleStingerPool,
            dungeon: Dungeon::WaterTemple,
            floors: &["1F"],
            states: &[1],
            flag: WATER_TEMPLE_STINGER_ROOM,
            set: true,
            then: Then::Up(99.9 - 96.0),
            drum: None,
        },
    ]
};

impl Moved {
    /// The piece placed as `placed`, where it's one.
    pub fn of(placed: u64) -> Option<&'static Self> {
        MOVED.iter().find(|m| m.piece.hash() == placed)
    }

    /// Those of the dungeon whose pictures are named `dungeon`: its map's
    /// name.
    pub fn on(dungeon: &str) -> impl Iterator<Item = &'static Self> {
        MOVED
            .iter()
            .filter(move |m| m.dungeon.name().get() == dungeon)
    }

    /// What shows it as placed, or once `moved`.
    pub fn shown(&self, moved: bool) -> Presence {
        Presence {
            flag: format!("#{:08x}", self.flag.id()),
            negated: moved != self.set,
        }
    }

    /// Where the point `p` of it is once it's moved, its spot at `at`: none
    /// where it's gone, or only there then.
    pub fn at(&self, p: [f32; 3], at: [f32; 3]) -> Option<[f32; 3]> {
        match self.then {
            Then::Gone => None,
            Then::Comes => Some(p),
            Then::Up(by) => Some([p[0], p[1] + by, p[2]]),
            Then::Turned(by) => {
                let (sin, cos) = by.to_radians().sin_cos();
                let (x, y) = (p[0] - at[0], p[1] - at[1]);
                Some([at[0] + x * cos - y * sin, at[1] + x * sin + y * cos, p[2]])
            }
        }
    }
}
