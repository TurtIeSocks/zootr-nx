//! The rooms that shut Link in with an enemy. One that's a statue can't be
//! beaten, so a card tells Link how to leave ([`MISSING_SOUL`]): each time
//! he walks in with the soul missing. A room he has cleared needs no word,
//! since he can't have without the soul.

use anyhow::Result;
use oot_api::Placement;
use ounce_formats::Byml;

use super::event_box::EventBox;
use super::{Person, foes};
use crate::gamedata::Op;
use crate::known::{AreaName, MapName, area, map};
use crate::placed::static_file;
use crate::settings::NewGame;
use crate::shows;
use crate::start_card::MISSING_SOUL;
use crate::steps::arg;

struct Room {
    foe: Placement,
    area: &'static AreaName,
    map: &'static MapName,
    /// The middle of its floor, and the widths and height of a box on it:
    /// clear of its doors, so Link's inside as he meets it.
    at: [f32; 3],
    size: [f32; 3],
}

const ROOMS: [Room; 7] = [
    Room {
        foe: Placement::BigOcto,
        area: area::INSIDE_JABU_JABU_BELLY,
        map: map::INSIDE_JABU_JABU_BELLY,
        at: [-33.0, 84.9, -90.0],
        size: [15.0, 5.0, 20.0],
    },
    Room {
        foe: Placement::FireTempleLowerFlareDancer,
        area: area::FIRE_TEMPLE,
        map: map::FIRE_TEMPLE,
        at: [-7.0, 100.0, -33.3],
        size: [18.0, 5.0, 20.0],
    },
    Room {
        foe: Placement::FireTempleUpperFlareDancer,
        area: area::FIRE_TEMPLE,
        map: map::FIRE_TEMPLE,
        at: [-71.9, 148.0, 2.4],
        size: [14.0, 5.0, 14.0],
    },
    Room {
        foe: Placement::DarkLink,
        area: area::WATER_TEMPLE,
        map: map::WATER_TEMPLE,
        at: [-77.9, 125.5, -61.8],
        size: [44.0, 5.0, 47.0],
    },
    Room {
        foe: Placement::ShadowTempleDeadHand,
        area: area::SHADOW_TEMPLE,
        map: map::SHADOW_TEMPLE,
        at: [-73.0, 90.4, -10.2],
        size: [19.0, 5.0, 20.0],
    },
    Room {
        foe: Placement::NabooruIronKnuckle,
        area: area::SPIRIT_TEMPLE,
        map: map::SPIRIT_TEMPLE,
        at: [0.0, 135.0, -89.0],
        size: [22.0, 5.0, 22.0],
    },
    // Up to the balcony he walks in on, ten over the floor.
    Room {
        foe: Placement::WellDeadHand,
        area: area::BOTTOM_OF_THE_WELL,
        map: map::BOTTOM_OF_THE_WELL,
        at: [0.0, 92.3, -101.0],
        size: [18.0, 13.0, 21.0],
    },
];

impl Room {
    /// The BoolExp its card shows on.
    fn missing(&self) -> String {
        format!("Rando_SoulLocked_{}", self.foe.hash())
    }

    /// Its enemy, if they're among `waiting`.
    fn foe<'a>(&self, waiting: &'a [Person]) -> Option<&'a Person> {
        waiting.iter().find(|p| p.hash == self.foe.hash())
    }
}

/// Each room with a card in `new_game`, and its enemy among `waiting`.
fn rooms<'a>(
    new_game: &NewGame,
    waiting: &'a [Person],
) -> impl Iterator<Item = (&'static Room, &'a Person)> {
    let rooms = ROOMS.iter().filter(|_| on(new_game));
    rooms.filter_map(|r| Some((r, r.foe(waiting)?)))
}

/// Whether a soul `new_game` shuffles can leave Link shut in, with the warp
/// the card tells him to take.
pub(crate) fn on(new_game: &NewGame) -> bool {
    new_game.returns() && foes::wait(new_game)
}

/// The BoolExps the rooms' cards show on: the soul is missing.
pub fn exps(new_game: &NewGame, waiting: &[Person]) -> Vec<(String, Vec<Op>)> {
    let missing = |(r, p): (&Room, &Person)| (r.missing(), shows::not(shows::owned(p.soul.get())));
    rooms(new_game, waiting).map(missing).collect()
}

/// Put the card's boxes in `root`, the Banc `rel`. Whether it has any.
pub fn place(rel: &str, root: &mut Byml, new_game: &NewGame, waiting: &[Person]) -> Result<bool> {
    let mut placed = false;
    for (room, _) in rooms(new_game, waiting) {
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
    use crate::settings::{Setting, Words};

    /// Each enemy's place is inside its room's box, on the map that has it.
    #[test]
    fn each_card_is_in_its_enemys_room_and_waits_for_their_soul() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of(crate::living::settings().chain([Setting::ReturnToStart])),
            ..Default::default()
        };
        let waiting = super::super::find(&romfs, &new_game).unwrap();
        let stuck = NewGame {
            on: Words::of(crate::living::settings()),
            ..Default::default()
        };
        assert!(exps(&stuck, &waiting).is_empty(), "no warp to tell of");
        let exps = exps(&new_game, &waiting);
        assert_eq!(exps.len(), ROOMS.len());
        for (rel, doc) in bancs(&romfs).unwrap() {
            let mut doc = ounce_formats::BymlDoc::clone(&doc.unwrap());
            let before = actors(&doc.root).unwrap().len();
            let here = ROOMS.iter().filter(|r| rel == static_file(r.area, r.map));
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
        for (room, (gate, program)) in ROOMS.iter().zip(&exps) {
            let foe = room.foe(&waiting).unwrap();
            assert_eq!(*gate, room.missing());
            assert_eq!(*program, shows::not(shows::owned(foe.soul.get())));
            let [(at, _)] = &foe.spots[..] else {
                panic!("{} has one spot", foe.actor);
            };
            let at = Byml::from_iter([(TRANSLATE, at.clone())]);
            let [x, y, z] = vec3(&at, TRANSLATE).unwrap();
            let ([mid_x, floor, mid_z], [wide, high, deep]) = (room.at, room.size);
            for (off, width) in [(x - mid_x, wide), (z - mid_z, deep)] {
                assert!(off.abs() <= width / 2.0, "{} by {off}", foe.actor);
            }
            // Some are placed over the floor and drop, none under it.
            assert!((floor - 0.1..floor + high).contains(&y), "{}", foe.actor);
        }
    }
}
