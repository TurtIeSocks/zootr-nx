//! The rooms that shut Link in with their enemies. One that's a statue can't
//! be beaten, so a card tells Link how to leave ([`MISSING_SOUL`]): each time
//! he walks in with a soul missing. A room he has cleared needs no word,
//! since he can't have without the souls.

use std::collections::BTreeSet;

use anyhow::Result;
use oot_api::{Check, Placement};
use ounce_formats::{Byml, murmur3};

use super::event_box::EventBox;
use super::{Person, foes};
use crate::gamedata::Op;
use crate::known::{AreaName, MapName, area, flag, map};
use crate::placed::static_file;
use crate::rules::Book;
use crate::rules::locking::Fight::{self, Flag, Foe};
use crate::rules::locking::TOMB;
use crate::settings::NewGame;
use crate::shows;
use crate::start_card::MISSING_SOUL;
use crate::steps::arg;

struct Room {
    fight: Fight,
    area: &'static AreaName,
    map: &'static MapName,
    /// The middle of its floor, and the widths and height of a box on it:
    /// clear of its doors, so Link's inside as he meets it.
    at: [f32; 3],
    size: [f32; 3],
}

const fn room(
    fight: Fight,
    (area, map): (&'static AreaName, &'static MapName),
    at: [f32; 3],
    size: [f32; 3],
) -> Room {
    Room {
        fight,
        area,
        map,
        at,
        size,
    }
}

/// Each of [`LOCKING`](crate::rules::locking::LOCKING)'s fights, and the
/// tomb's in both of its maps.
const ROOMS: [Room; 33] = [
    room(
        Flag(flag::INSIDE_THE_DEKU_TREE_ROOM_B_CLEARED),
        (area::INSIDE_THE_DEKU_TREE, map::INSIDE_THE_DEKU_TREE),
        [-20.7, 109.3, 9.4],
        [13.0, 5.0, 14.0],
    ),
    room(
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_DODONGO_CAVE_01),
        (area::DODONGO_CAVERN, map::DODONGO_CAVERN),
        [91.0, 100.0, -50.5],
        [30.0, 5.0, 24.0],
    ),
    room(
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_DODONGO_CAVE_02),
        (area::DODONGO_CAVERN, map::DODONGO_CAVERN),
        [109.0, 115.4, -30.5],
        [18.0, 5.0, 22.0],
    ),
    room(
        Foe(Check::JabuB1BigOcto.hash()),
        (area::INSIDE_JABU_JABU_BELLY, map::INSIDE_JABU_JABU_BELLY),
        [-33.0, 84.9, -90.0],
        [15.0, 5.0, 20.0],
    ),
    room(
        Flag(flag::INSIDE_JABU_JABU_BELLY_ROOM09_DOOR),
        (area::INSIDE_JABU_JABU_BELLY, map::INSIDE_JABU_JABU_BELLY),
        [-32.5, 92.3, -132.2],
        [16.0, 5.0, 14.0],
    ),
    room(
        Flag(flag::INSIDEJABUJABU_ROOM12_CLEARED),
        (area::INSIDE_JABU_JABU_BELLY, map::INSIDE_JABU_JABU_BELLY),
        [25.7, 92.3, -175.8],
        [14.0, 6.0, 14.0],
    ),
    room(
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_FOREST_TEMPLE_01),
        (area::FOREST_TEMPLE, map::FOREST_TEMPLE),
        [0.0, 105.5, -59.5],
        [20.0, 5.0, 18.0],
    ),
    room(
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_FOREST_TEMPLE_03),
        (area::FOREST_TEMPLE, map::FOREST_TEMPLE),
        [0.0, 114.5, -59.5],
        [22.0, 5.0, 18.0],
    ),
    room(
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_FOREST_TEMPLE_02),
        (area::FOREST_TEMPLE, map::FOREST_TEMPLE),
        [-68.0, 107.0, -26.5],
        [14.0, 5.0, 14.0],
    ),
    room(
        Foe(Check::FireTemple1FFlareDancer.hash()),
        (area::FIRE_TEMPLE, map::FIRE_TEMPLE),
        [-7.0, 100.0, -33.3],
        [18.0, 5.0, 20.0],
    ),
    room(
        Foe(Check::FireTemple3FFlareDancer.hash()),
        (area::FIRE_TEMPLE, map::FIRE_TEMPLE),
        [-71.9, 148.0, 2.4],
        [14.0, 5.0, 14.0],
    ),
    room(
        Flag(flag::WATER_TEMPLE_ROOM18_CLEARED),
        (area::WATER_TEMPLE, map::WATER_TEMPLE),
        [45.0, 100.0, -4.5],
        [14.0, 5.0, 14.0],
    ),
    room(
        Foe(Check::WaterTemple3FDarkLink.hash()),
        (area::WATER_TEMPLE, map::WATER_TEMPLE),
        [-77.9, 125.5, -61.8],
        [44.0, 5.0, 47.0],
    ),
    room(
        Flag(flag::SHADOW_TEMPLE_ROOM_B1_FC_CLEARED),
        (area::SHADOW_TEMPLE, map::SHADOW_TEMPLE),
        [2.6, 90.4, -26.5],
        [12.0, 5.0, 14.0],
    ),
    room(
        Foe(Check::ShadowTempleB1DeadHand.hash()),
        (area::SHADOW_TEMPLE, map::SHADOW_TEMPLE),
        [-73.0, 90.4, -10.2],
        [19.0, 5.0, 20.0],
    ),
    room(
        Flag(flag::SHADOW_TEMPLE_ROOM_B2_FB_CLEARED),
        (area::SHADOW_TEMPLE, map::SHADOW_TEMPLE),
        [84.0, 87.2, 21.5],
        [12.0, 5.0, 11.0],
    ),
    room(
        Flag(flag::SHADOW_TEMPLE_ROOM_B3_FB4_FF_DEFEAT_KEITH),
        (area::SHADOW_TEMPLE, map::SHADOW_TEMPLE),
        [31.0, 52.4, 33.0],
        [22.0, 12.0, 20.0],
    ),
    room(
        Flag(flag::SHADOW_TEMPLE_ROOM_B3_FB4_FH_CLEARED),
        (area::SHADOW_TEMPLE, map::SHADOW_TEMPLE),
        [125.0, 52.0, 6.2],
        [9.0, 5.0, 12.0],
    ),
    room(
        Flag(flag::SHADOW_TEMPLE_ROOM_B3_FB4_F_OPEN_COUNTER),
        (area::SHADOW_TEMPLE, map::SHADOW_TEMPLE),
        [-181.8, 41.3, -17.0],
        [12.0, 5.0, 14.0],
    ),
    room(
        Flag(flag::SPIRIT_TEMPLE_ROOM12_UNLOCKED),
        (area::SPIRIT_TEMPLE, map::SPIRIT_TEMPLE),
        [-55.6, 132.1, 21.3],
        [16.0, 5.0, 20.0],
    ),
    room(
        Flag(flag::SPIRIT_TEMPLE_ROOM22_UNLOCKED_01),
        (area::SPIRIT_TEMPLE, map::SPIRIT_TEMPLE),
        [38.7, 126.4, -23.7],
        [14.0, 8.0, 13.0],
    ),
    room(
        Flag(flag::SPIRIT_TEMPLE_ROOM25_UNLOCKED),
        (area::SPIRIT_TEMPLE, map::SPIRIT_TEMPLE),
        [55.8, 132.1, 21.3],
        [16.0, 5.0, 20.0],
    ),
    room(
        Foe(Placement::NabooruIronKnuckle.hash()),
        (area::SPIRIT_TEMPLE, map::SPIRIT_TEMPLE),
        [0.0, 135.0, -89.0],
        [22.0, 5.0, 22.0],
    ),
    // Up to the balcony he walks in on, ten over the floor.
    room(
        Foe(Check::BotWB2DeadHand.hash()),
        (area::BOTTOM_OF_THE_WELL, map::BOTTOM_OF_THE_WELL),
        [0.0, 92.3, -101.0],
        [18.0, 13.0, 21.0],
    ),
    room(
        Flag(flag::ICE_CAVERN_ROOM04_UNLOCKED),
        (area::ICE_CAVERN, map::ICE_CAVERN),
        [-46.4, 109.6, 38.0],
        [14.0, 5.0, 18.0],
    ),
    room(
        Flag(flag::GERUDO_TRAINING_GROUND_DUNGEON_ROOM01_DEFEAT_ENEMY_A),
        (area::GERUDO_TRAINING_GROUND, map::GERUDO_TRAINING_GROUND),
        [-47.4, 97.8, -5.4],
        [26.0, 5.0, 20.0],
    ),
    room(
        Flag(flag::GERUDO_TRAINING_GROUND_DUNGEON_ROOM07_DEFEAT_ENEMY),
        (area::GERUDO_TRAINING_GROUND, map::GERUDO_TRAINING_GROUND),
        [44.4, 98.0, -5.4],
        [26.0, 5.0, 20.0],
    ),
    room(
        Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM12_DEFEAT_ENEMY),
        (area::INSIDE_GANON_CASTLE, map::INSIDE_GANON_CASTLE),
        [-40.6, 99.7, -21.0],
        [11.0, 6.0, 16.0],
    ),
    room(
        Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM20_CLEARED),
        (area::INSIDE_GANON_CASTLE, map::INSIDE_GANON_CASTLE),
        [0.0, 136.2, -24.6],
        [24.0, 5.0, 20.0],
    ),
    room(
        Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM22_CLEARED),
        (area::INSIDE_GANON_CASTLE, map::INSIDE_GANON_CASTLE),
        [0.0, 142.9, -24.6],
        [20.0, 5.0, 24.0],
    ),
    room(
        Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM24_CLEARED),
        (area::INSIDE_GANON_CASTLE, map::INSIDE_GANON_CASTLE),
        [0.0, 149.6, -24.6],
        [24.0, 5.0, 20.0],
    ),
    room(
        TOMB,
        (area::GRAVEYARD, map::GRAVEYARD_CHILD),
        [75.0, 97.2, 2.6],
        [17.0, 7.0, 16.0],
    ),
    room(
        TOMB,
        (area::GRAVEYARD, map::GRAVEYARD_ADULT),
        [75.0, 97.2, 2.6],
        [17.0, 7.0, 16.0],
    ),
];

impl Room {
    /// The BoolExp its card shows on.
    fn missing(&self) -> String {
        let fight = match self.fight {
            Foe(foe) => foe,
            Flag(flag) => murmur3(flag.get()).into(),
        };
        format!("Rando_SoulLocked_{}_{fight}", self.map)
    }

    /// Its enemies among `waiting`.
    fn foes<'a>(&self, book: &Book, waiting: &'a [Person]) -> Vec<&'a Person> {
        let foes = book.foes(self.fight, self.map.get());
        waiting.iter().filter(|p| foes.contains(&p.hash)).collect()
    }
}

/// Each room with a card in `new_game`, and its enemies among `waiting`.
fn rooms<'a>(
    new_game: &NewGame,
    waiting: &'a [Person],
) -> Result<Vec<(&'static Room, Vec<&'a Person>)>> {
    if !on(new_game) {
        return Ok(Vec::new());
    }
    let book = Book::built_in()?;
    let rooms = ROOMS.iter().map(|r| (r, r.foes(book, waiting)));
    Ok(rooms.filter(|(_, foes)| !foes.is_empty()).collect())
}

/// Whether a soul `new_game` shuffles can leave Link shut in, with the warp
/// the card tells him to take.
pub(crate) fn on(new_game: &NewGame) -> bool {
    new_game.returns() && foes::wait(new_game)
}

/// The BoolExps the rooms' cards show on: a soul is missing.
pub fn exps(new_game: &NewGame, waiting: &[Person]) -> Result<Vec<(String, Vec<Op>)>> {
    let missing = |(room, foes): (&Room, Vec<&Person>)| {
        let souls: BTreeSet<&str> = foes.iter().map(|p| p.soul.get()).collect();
        let owned = souls.into_iter().map(shows::owned).reduce(shows::and);
        (room.missing(), shows::not(owned.expect("an enemy's soul")))
    };
    Ok(rooms(new_game, waiting)?.into_iter().map(missing).collect())
}

/// Put the card's boxes in `root`, the Banc `rel`. Whether it has any.
pub fn place(rel: &str, root: &mut Byml, new_game: &NewGame, waiting: &[Person]) -> Result<bool> {
    let mut placed = false;
    for (room, _) in rooms(new_game, waiting)? {
        if rel != static_file(room.area, room.map) {
            continue;
        }
        let gate = room.missing();
        let spot = EventBox {
            name: &gate,
            at: room.at,
            size: room.size,
            event: &arg(MISSING_SOUL.event),
            gate: &gate,
        };
        spot.place(root)?;
        placed = true;
    }
    Ok(placed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{TRANSLATE, actors, bancs, vec3};
    use crate::game::dev_dump;
    use crate::rules::locking::LOCKING;
    use crate::settings::{Setting, Words};

    /// How far off a box an enemy may stand.
    const BESIDE: f32 = 4.0;

    fn all_away() -> NewGame {
        NewGame {
            on: Words::of(crate::living::settings().chain([Setting::ReturnToStart])),
            ..Default::default()
        }
    }

    #[test]
    fn every_locking_room_has_its_card() {
        needs_names!();
        let fights = LOCKING.iter().map(|(_, fight)| *fight).chain([TOMB]);
        for fight in fights.clone() {
            assert!(ROOMS.iter().any(|r| r.fight == fight), "{fight:?}");
        }
        for room in &ROOMS {
            assert!(fights.clone().any(|f| f == room.fight), "{:?}", room.fight);
        }
    }

    /// Each enemy's place is in or beside its room's box, on the map that has
    /// it.
    #[test]
    fn each_card_is_in_its_enemies_room_and_waits_for_their_souls() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = all_away();
        let waiting = super::super::find(&romfs, &new_game, &[]).unwrap();
        let stuck = NewGame {
            on: Words::of(crate::living::settings()),
            ..Default::default()
        };
        assert!(
            exps(&stuck, &waiting).unwrap().is_empty(),
            "no warp to tell of"
        );
        let exps = exps(&new_game, &waiting).unwrap();
        let held = rooms(&new_game, &waiting).unwrap();
        assert_eq!(exps.len(), held.len());
        for (rel, doc) in bancs(&romfs).unwrap() {
            let mut doc = ounce_formats::BymlDoc::clone(&doc.unwrap());
            let before = actors(&doc.root).unwrap().len();
            let here = held
                .iter()
                .filter(|(r, _)| rel == static_file(r.area, r.map));
            let rooms = here.count();
            assert_eq!(
                place(&rel, &mut doc.root, &new_game, &waiting).unwrap(),
                rooms > 0
            );
            assert_eq!(
                actors(&doc.root).unwrap().len(),
                before + 2 * rooms,
                "{rel}"
            );
        }
        for ((room, foes), (gate, program)) in held.iter().zip(&exps) {
            assert_eq!(*gate, room.missing());
            for foe in foes {
                let soul = shows::owned(foe.soul.get());
                assert!(program.windows(soul.len()).any(|w| w == soul), "{gate}");
                let [Some((at, _))] = &foe.spots[..] else {
                    panic!("{} has one spot", foe.actor);
                };
                let at = Byml::from_iter([(TRANSLATE, at.clone())]);
                let [x, y, z] = vec3(&at, TRANSLATE).unwrap();
                let ([mid_x, floor, mid_z], [wide, high, deep]) = (room.at, room.size);
                for (off, width) in [(x - mid_x, wide), (z - mid_z, deep)] {
                    assert!(off.abs() <= width / 2.0 + BESIDE, "{gate} by {off}");
                }
                // Some are placed over the floor and drop, none under it.
                assert!((floor - 0.1..floor + high).contains(&y), "{gate} at {y}");
            }
        }
    }
}
