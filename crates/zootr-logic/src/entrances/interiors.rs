//! Interiors (total entrance spec, stage 5): a house's room is part of its
//! village's map, behind a door with no loading zone. With the setting on,
//! each doorway gets two made ways ([`super::made`]). Link opens the game's
//! own door, so its key and its hours still hold, and the way in takes him
//! just past it, in the room. The way back does the same outside.

use std::f32::consts::FRAC_1_SQRT_2;

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::doorstep::{ALONG, BEFORE, MODULE};
use super::made::{self, Doorway, Side, Way};
use super::table::{folder, shared_area};
use super::{Block, Role, Table};
use crate::known::{AreaName, MapName, map, scene};
use crate::placed::is_static;
use crate::world::{Era, eras_of, node_of};

/// A room behind a door, in `map`'s maps.
pub struct Interior {
    /// As `--door` and the spoiler name it.
    pub id: &'static str,
    pub label: &'static str,
    /// Its map, as the child's names it.
    pub map: &'static MapName,
    /// The one age whose map has the room, where only one's does.
    pub only: Option<Era>,
    /// Where the other age lands instead of the room, by its id. Outside
    /// its own door where that's `None`.
    pub lends: Option<&'static str>,
    /// Where the other age lands outside its door, where the spot by it is
    /// rubble or shut in.
    aside: Option<[f32; 3]>,
    doorway: Doorway,
    /// Its other doorway, which leads where this one does.
    second: Option<Doorway>,
}

/// The doorway of a house at `at`, `way` leading in. A door turns on its
/// hinge, 0.75 m to a side of its middle, and stays open. Outside, the floor
/// lies `out` over the doorway's where Link lands, and `room` in the room.
///
/// A box under about 1.5 m deep lets a running Link pass it between checks
/// (boss rooms note), and his body reaches 0.4 past him. So the ways start
/// far enough apart that he never touches one from the other's side.
const fn house(at: [f32; 3], way: [f32; 2], out: f32, room: f32) -> Doorway {
    Doorway {
        at,
        way,
        wide: 1.2,
        zones: [[0.9, 2.9], [-2.9, -0.9]],
        lands: [-2.6, 2.6],
        floors: [Some(at[1] + out), Some(at[1] + room)],
    }
}

impl Interior {
    /// The middle of its main doorway.
    pub fn at(&self) -> [f32; 3] {
        self.doorway.at
    }
}

/// How far to a door's other side [`BEFORE`] reaches, from its nearest.
const STANDS: [f32; 2] = [0.4, 2.4];

const fn room(
    id: &'static str,
    label: &'static str,
    map: &'static MapName,
    doorway: Doorway,
) -> Interior {
    Interior {
        id,
        label,
        map,
        only: None,
        lends: None,
        aside: None,
        doorway,
        second: None,
    }
}

/// A room of the child's Market. The adult's is in ruins: he lands at
/// `aside`, the nearest street he can walk.
const fn shop(
    id: &'static str,
    label: &'static str,
    aside: [f32; 3],
    doorway: Doorway,
) -> Interior {
    Interior {
        only: Some(Era::Child),
        aside: Some(aside),
        ..room(id, label, map::MARKET_CHILD, doorway)
    }
}

/// A room only the adult can get into in Kakariko.
const fn adults(id: &'static str, label: &'static str, doorway: Doorway) -> Interior {
    Interior {
        only: Some(Era::Adult),
        ..room(id, label, map::KAKARIKO_VILLAGE_CHILD, doorway)
    }
}

/// `room`, whose place `lends` takes for the age it lacks.
const fn lent(room: Interior, lends: &'static str) -> Interior {
    Interior {
        lends: Some(lends),
        ..room
    }
}

/// Each room, its doorway's way in read off its door: a Kokiri door turns
/// its back to the room, and of the others some face in. A door turned
/// (pi, Y, pi) faces yaw pi - Y. The floors are the map's navmesh's.
pub const INTERIORS: [Interior; 29] = [
    room(
        "links-house",
        "Link's House",
        map::KOKIRI_FOREST_CHILD,
        house([-40.992, 118.379, 13.773], [-0.9132, 0.4075], -0.03, 0.02),
    ),
    room(
        "midos-house",
        "Mido's House",
        map::KOKIRI_FOREST_CHILD,
        house([-51.618, 112.173, -33.706], [0.0, -1.0], -0.03, 0.03),
    ),
    room(
        "kokiri-shop",
        "Kokiri Shop",
        map::KOKIRI_FOREST_CHILD,
        house([-1.684, 110.108, -18.27], [-0.0611, -0.9981], 0.05, 0.05),
    ),
    Interior {
        second: Some(house(
            [-39.76, 105.33, 99.845],
            [-0.858, 0.5136],
            -0.24,
            0.02,
        )),
        ..room(
            "impas-house",
            "Impa's House",
            map::KAKARIKO_VILLAGE_CHILD,
            house([-49.292, 105.332, 92.948], [0.5136, 0.858], -0.41, 0.01),
        )
    },
    room(
        "sarias-house",
        "Saria's House",
        map::KOKIRI_FOREST_CHILD,
        house([-9.869, 111.733, 13.056], [0.0, 1.0], -0.05, 0.14),
    ),
    room(
        "know-it-all-brothers-house",
        "House of the Know-It-All Brothers",
        map::KOKIRI_FOREST_CHILD,
        house([-73.677, 117.147, -15.051], [-0.9656, -0.2601], -0.1, 0.01),
    ),
    room(
        "twins-house",
        "House of the Twins",
        map::KOKIRI_FOREST_CHILD,
        house([12.125, 109.93, 14.297], [0.3806, 0.9247], 0.08, 0.05),
    ),
    room(
        "skulltula-house",
        "Skulltula House",
        map::KAKARIKO_VILLAGE_CHILD,
        house([-31.007, 102.904, 61.681], [0.3806, 0.9247], -0.8, 0.04),
    ),
    room(
        "windmill",
        "Windmill",
        map::KAKARIKO_VILLAGE_CHILD,
        house([-7.107, 104.627, 44.094], [1.0, 0.0], 0.06, 0.02),
    ),
    room(
        "boss-house",
        "Boss House",
        map::KAKARIKO_VILLAGE_CHILD,
        house([-53.323, 97.878, 34.402], [0.0829, -0.9966], -0.54, 0.0),
    ),
    Interior {
        second: Some(house(
            [-31.756, 107.376, 6.037],
            [-0.9816, -0.1908],
            -0.55,
            -0.09,
        )),
        ..room(
            "kakariko-potion-shop",
            "Kakariko Potion Shop",
            map::KAKARIKO_VILLAGE_CHILD,
            house([-43.042, 107.371, 8.631], [0.9816, 0.1908], -0.5, 0.02),
        )
    },
    lent(
        adults(
            "kakariko-bazaar",
            "Kakariko Bazaar",
            house([-68.184, 104.191, 8.954], [-0.6428, -0.766], -0.29, 0.0),
        ),
        "market-bazaar",
    ),
    lent(
        adults(
            "kakariko-shooting-gallery",
            "Kakariko Shooting Gallery",
            house([-73.906, 98.505, 62.777], [0.9999, 0.0104], 0.18, -0.5),
        ),
        "market-shooting-gallery",
    ),
    adults(
        "grannys-potion-shop",
        "Granny's Potion Shop",
        house([-21.903, 103.559, 29.42], [-0.9986, -0.0523], -0.38, 0.0),
    ),
    room(
        "guard-house",
        "Guard House",
        map::MARKET_CHILD,
        house([6.985, 102.023, 55.766], [1.0, 0.0], 0.15, 0.06),
    ),
    lent(
        shop(
            "market-bazaar",
            "Market Bazaar",
            [10.8, 100.61, 16.8],
            house([12.997, 100.456, 16.651], [1.0, 0.0], -0.37, -0.02),
        ),
        "kakariko-bazaar",
    ),
    lent(
        shop(
            "market-shooting-gallery",
            "Market Shooting Gallery",
            [-14.0, 101.13, -5.2],
            house([-14.983, 100.276, -7.869], [0.0, -1.0], -0.22, 0.0),
        ),
        "kakariko-shooting-gallery",
    ),
    shop(
        "market-potion-shop",
        "Market Potion Shop",
        [13.2, 100.43, 6.0],
        house([15.041, 100.104, 5.833], [1.0, 0.0], -0.02, -0.02),
    ),
    shop(
        "mask-shop",
        "Happy Mask Shop",
        [9.6, 100.1, -7.6],
        house([8.948, 100.255, -11.912], [0.0, -1.0], -0.19, 0.02),
    ),
    shop(
        "bombchu-shop",
        "Bombchu Shop",
        [-16.0, 101.15, 21.6],
        house([-22.318, 100.434, 25.718], [0.0, 1.0], -0.3, 0.01),
    ),
    shop(
        "bombchu-bowling",
        "Bombchu Bowling Alley",
        [-14.8, 100.75, 6.8],
        house([-16.625, 100.355, 6.787], [-1.0, 0.0], -0.17, -0.1),
    ),
    shop(
        "treasure-chest-game",
        "Treasure Chest Game",
        [-44.4, 100.63, -9.2],
        house([-61.002, 97.388, 11.241], [-1.0, 0.0], -0.12, 0.0),
    ),
    shop(
        "richards-house",
        "Richard's House",
        [-43.2, 100.63, -8.8],
        house(
            [-50.558, 97.848, 24.453],
            [-FRAC_1_SQRT_2, FRAC_1_SQRT_2],
            0.09,
            0.0,
        ),
    ),
    shop(
        "alley-house",
        "Alley House",
        [-46.8, 100.46, -12.0],
        house([-47.522, 98.3, -12.838], [0.1736, -0.9848], -0.45, 0.0),
    ),
    room(
        "hylia-lab",
        "Lakeside Laboratory",
        map::HYRULE_FIELD_CHILD,
        house([-167.94, 137.67, 419.613], [-0.9983, 0.0578], 0.11, 0.2),
    ),
    room(
        "fishing-hole",
        "Fishing Hole",
        map::HYRULE_FIELD_CHILD,
        house([-99.655, 134.02, 487.86], [0.7468, 0.665], -0.42, 0.04),
    ),
    room(
        "stables",
        "Lon Lon Ranch Stables",
        map::HYRULE_FIELD_CHILD,
        house([-60.648, 150.7, 207.482], [0.9805, 0.1967], -0.08, 0.0),
    ),
    room(
        "talons-house",
        "Talon's House",
        map::HYRULE_FIELD_CHILD,
        house([-59.424, 150.712, 197.0], [0.9778, 0.2095], -0.13, -0.05),
    ),
    room(
        "dampes-hut",
        "Dampe's Hut",
        map::GRAVEYARD_CHILD,
        house([-17.037, 100.792, 17.65], [0.0, 1.0], -0.43, 0.02),
    ),
];

/// A room's two doors' names: outside, then in the room.
macro_rules! names {
    ($($room:literal)*) => {
        [$([
            concat!("Rando_Room_", $room, "_Out"),
            concat!("Rando_Room_", $room, "_In"),
        ]),*]
    };
}

/// The doors' names by room.
const NAMES: [[&str; 2]; INTERIORS.len()] = names!(
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28
);

/// Each way through a doorway: into room `i`, and out.
pub fn ways() -> impl Iterator<Item = Role<usize>> {
    (0..INTERIORS.len()).flat_map(|i| [Role::Into(i), Role::OutOf(i)])
}

/// The area of `way`'s maps.
pub fn area_of(way: Role<usize>) -> AreaName {
    shared_area(INTERIORS[way.room()].map)
}

/// The name of `way`'s door, which is the arrival point's beside it.
pub fn name(way: Role<usize>) -> &'static str {
    NAMES[way.room()][side(way).index()]
}

/// The way whose landing `era` takes in place of `way`'s, if the room isn't
/// in that age's map: another room's way in, or the way out of its own.
pub fn lent_by(way: Role<usize>, era: Era) -> Option<Role<usize>> {
    let Role::Into(i) = way else {
        return None;
    };
    let room = &INTERIORS[i];
    room.only.filter(|&only| only != era)?;
    let other = |id| INTERIORS.iter().position(|r| r.id == id);
    Some(match room.lends {
        Some(id) => Role::Into(other(id)?),
        None => way.back(),
    })
}

fn side(way: Role<usize>) -> Side {
    match way {
        Role::Into(_) => Side::Near,
        Role::OutOf(_) => Side::Far,
    }
}

/// The other areas of the way on `side` of `doorway`: where he opens its
/// door, and from there to the end of the way.
fn areas(doorway: &Doorway, side: Side) -> Vec<(&'static str, [f32; 2])> {
    let [from, to] = doorway.zones[side.index()];
    let [near, far] = STANDS;
    let (before, along) = match side {
        Side::Near => ([-far, -near], [-far, to]),
        Side::Far => ([near, far], [from, far]),
    };
    vec![(BEFORE, before), (ALONG, along)]
}

/// `way` as the made ways of its room's doorways, the main one's first, with
/// `block` and their hashes a run of its own.
fn made(way: Role<usize>, block: &Block) -> Result<Vec<Way<'static>>> {
    const BASE: u64 = 0x5a6f_6f74_7262_1000;
    let (side, room) = (side(way), &INTERIORS[way.room()]);
    [Some(&room.doorway), room.second.as_ref()]
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, doorway)| {
            let run = way.room() * 4 + i * 2 + side.index();
            Ok(Way {
                doorway,
                side,
                name: name(way),
                block: block.clone(),
                hash: BASE + run as u64 * 8,
                module: made::module(MODULE)?,
                areas: areas(doorway, side),
                circle: false,
                // A room's door has no shutter to end a section for.
                event: scene::SY_BANC_CHANGE_GO.get(),
            })
        })
        .collect()
}

/// Whether room `i` is in `map`.
pub fn in_map(i: usize, map: &MapName) -> bool {
    INTERIORS[i]
        .only
        .is_none_or(|era| eras_of(map).contains(&era))
}

/// Puts both ways of each doorway in Banc `rel`'s maps in `root`, each
/// leading through its own doorway as `table` has it: the door rewrite
/// moves them. Whether `rel` has one.
pub fn place(rel: &str, root: &mut Byml, table: &Table) -> Result<bool> {
    let (node, _) = node_of(rel);
    if !is_static(rel) {
        return Ok(false);
    }
    let mut all = Vec::new();
    let area = shared_area(&node);
    let here = |w: &Role<usize>| area_of(*w) == area && in_map(w.room(), &node);
    for way in ways().filter(here) {
        let exit = table
            .interior(way)
            .context("a room's door not in the table")?;
        all.extend(made(way, table.exit(exit).block(Era::Child))?);
    }
    made::place(rel, root, &all)?;
    Ok(!all.is_empty())
}

/// Adds each room's two arrival points to `root`, the arrival points by
/// map, in each of its area's maps: the one outside in every map, the
/// room's only where the room is.
pub fn arrivals(root: &mut Byml) -> Result<()> {
    let maps: Vec<MapName> = root.as_map()?.keys().map(|k| MapName::of(k)).collect();
    for way in ways() {
        let made = made(way, &Default::default())?;
        let main = made.first().context("a room with no doorway")?;
        let area = area_of(way);
        for map in maps.iter().filter(|m| area == *folder(m)) {
            let there = in_map(way.room(), map);
            match (way, INTERIORS[way.room()].aside) {
                (Role::Into(_), Some(aside)) if !there => {
                    made::arrival_at(root, map, main, aside)?;
                }
                (Role::OutOf(_), _) if !there => {}
                _ => made::arrival(root, map, main)?,
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{actors, load_banc, str_field};
    use crate::entrances::{Entrances, Shuffle, door_of_actor, rewrite};
    use crate::known::{Name, area, field};
    use crate::rng::Rng;

    /// Where each made door of `rooms` in Banc `file` leads once `entrances`
    /// moves them: its name, then the map child Link loads and the arrival.
    fn made_doors(
        table: &Table,
        entrances: &Entrances,
        file: &str,
        rooms: &[usize],
    ) -> Vec<[String; 3]> {
        let romfs = crate::game::dev_dump().unwrap();
        let mut doc = load_banc(&romfs, file).unwrap();
        assert!(place(file, &mut doc.root, table).unwrap(), "{file}");
        rewrite(file, &mut doc.root, entrances, table).unwrap();
        let field = |d, key: &Name| str_field(d, key).unwrap_or("-").to_owned();
        (actors(&doc.root).unwrap().iter())
            .filter_map(|a| {
                let name = str_field(a, "Name")?;
                let d =
                    door_of_actor(a).filter(|_| rooms.iter().any(|&r| NAMES[r].contains(&name)))?;
                let to = [
                    field::NEXT_BANC_PARAM_NAME_CHILD,
                    field::NEXT_START_POS_NAME,
                ];
                Some([name.to_owned(), field(d, to[0]), field(d, to[1])])
            })
            .collect()
    }

    #[test]
    fn a_pinned_rooms_door_leads_into_the_other_room_and_back_out() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let shuffle = Shuffle {
            interiors: true,
            ..Default::default()
        };
        let pins = [
            "kokiri-forest>links-house=kokiri-forest>midos-house",
            "kokiri-forest>midos-house=kokiri-forest>links-house",
            "kokiri-forest>kokiri-shop=kakariko-village>impas-house",
            "kakariko-village>impas-house=kokiri-forest>kokiri-shop",
        ]
        .map(String::from);
        let e = Entrances::roll(&table, shuffle, &pins, &mut Rng::new(0)).unwrap();
        let [kokiri, kakariko] = [map::KOKIRI_FOREST_CHILD, map::KAKARIKO_VILLAGE_CHILD];
        let door = |name: &str, map: &MapName, to: &str| [name, map.get(), to].map(String::from);
        let forest = made_doors(
            &table,
            &e,
            &crate::placed::static_file(area::KOKIRI_FOREST, kokiri),
            &[0, 1, 2],
        );
        assert_eq!(
            forest,
            [
                door("Rando_Room_0_Out", kokiri, "Rando_Room_1_In"),
                door("Rando_Room_0_In", kokiri, "Rando_Room_1_Out"),
                door("Rando_Room_1_Out", kokiri, "Rando_Room_0_In"),
                door("Rando_Room_1_In", kokiri, "Rando_Room_0_Out"),
                door("Rando_Room_2_Out", kakariko, "Rando_Room_3_In"),
                door("Rando_Room_2_In", kakariko, "Rando_Room_3_Out"),
            ]
        );
        let alt = map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE;
        let village = made_doors(
            &table,
            &e,
            &crate::placed::static_file(area::KAKARIKO_VILLAGE, alt),
            &[3],
        );
        // Her front door's two ways, then her side door's.
        let [into, out] = [
            door("Rando_Room_3_Out", kokiri, "Rando_Room_2_In"),
            door("Rando_Room_3_In", kokiri, "Rando_Room_2_Out"),
        ];
        assert_eq!(village, [into.clone(), into, out.clone(), out]);
    }

    #[test]
    fn a_room_one_age_lacks_lands_it_at_its_double_or_outside_its_door() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let lands = |id: &str, era| {
            let exit = table.exit(table.index(id).unwrap());
            let (map, spot) = exit.lands_at(era, era).unwrap();
            (map, spot.to_owned())
        };
        let at = |map: &MapName, id: &str, side: usize| {
            let i = INTERIORS.iter().position(|r| r.id == id).unwrap();
            (*map, NAMES[i][side].to_owned())
        };
        let [bazaar, mask] = ["market>market-bazaar", "market>mask-shop"];
        assert_eq!(
            lands(bazaar, Era::Child),
            at(map::MARKET_CHILD, "market-bazaar", 1)
        );
        assert_eq!(
            lands(bazaar, Era::Adult),
            at(map::KAKARIKO_VILLAGE_ADULT, "kakariko-bazaar", 1)
        );
        assert_eq!(
            lands(mask, Era::Child),
            at(map::MARKET_CHILD, "mask-shop", 1)
        );
        assert_eq!(
            lands(mask, Era::Adult),
            at(map::MARKET_ADULT, "mask-shop", 0)
        );
    }

    #[test]
    fn each_room_is_named_once_and_borrows_only_from_one_of_the_other_age() {
        for (i, room) in INTERIORS.iter().enumerate() {
            let same = INTERIORS.iter().filter(|r| r.id == room.id).count();
            assert_eq!(same, 1, "{}", room.id);
            for era in Era::BOTH {
                let missing = room.only.is_some_and(|only| only != era);
                let by = lent_by(Role::Into(i), era);
                assert_eq!(by.is_some(), missing, "{}", room.id);
                if let Some(Role::Into(by)) = by {
                    assert_eq!(INTERIORS[by].only, Some(era), "{}", room.id);
                }
            }
        }
    }

    /// Link's body reaches 0.4 m past him, so standing in a way he mustn't
    /// touch the door's other side, or it would take one who never opened it.
    #[test]
    fn a_way_and_the_doors_other_side_lie_too_far_apart_to_touch_both() {
        for room in &INTERIORS {
            for d in [Some(&room.doorway), room.second.as_ref()]
                .into_iter()
                .flatten()
            {
                for side in [Side::Near, Side::Far] {
                    let [from, to] = d.zones[side.index()];
                    let [(_, before), (_, along)] = areas(d, side)[..] else {
                        panic!("{}", room.id);
                    };
                    let gap = (from - before[1]).max(before[0] - to);
                    assert!(gap > 0.8, "{}: {gap}", room.id);
                    assert!(to - from >= 1.5, "{}", room.id);
                    let all = [from.min(before[0]), to.max(before[1])];
                    assert_eq!(along, all, "{}", room.id);
                }
            }
        }
    }
}
