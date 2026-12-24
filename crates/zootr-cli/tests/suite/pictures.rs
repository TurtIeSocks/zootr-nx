//! The pause map's pictures, which the app draws its map on: each held to
//! the game's own placements. How a picture is read is tested beside it.

use std::collections::BTreeMap;
use std::path::Path;

use ounce_romfs::Romfs;
use zootr_game::game::{DEV_DUMP, dev_dump, no_names, unpacked_where};
use zootr_game::known::{MapName, map};
use zootr_game::placed::placements_in;
use zootr_seed::map::art::{self, Area, Capture, DungeonFloors, captures, picture};
use zootr_seed::map::fit;
use zootr_seed::map::pins::dungeon_floors;
use zootr_seed::map::rooms::{Masks, drawn, landings, masks};

use crate::written::Shared;

/// Every dungeon's drawn floors, and each floor's mask of its rooms.
pub struct Pictures {
    romfs: Romfs,
    pub areas: Vec<Area>,
    pub floors: DungeonFloors,
    masks: Masks,
}

pub fn pictures() -> Option<&'static Pictures> {
    static PICTURES: Shared<Pictures> = Shared::new();
    PICTURES.get(|| {
        let romfs = dev_dump()?;
        if no_names() {
            return None;
        }
        let game = Path::new(DEV_DUMP);
        let (areas, floors) = drawn(&romfs, game).unwrap();
        let masks = masks(&romfs, game, &floors).unwrap();
        Some(Pictures {
            romfs,
            areas,
            floors,
            masks,
        })
    })
}

#[test]
fn every_drawn_floor_has_a_mask() {
    let Some(p) = pictures() else { return };
    let unmasked: Vec<_> = (p.floors.iter())
        .flat_map(|(d, fs)| fs.iter().map(move |f| (d, &f.label)))
        .filter(|(d, f)| !p.masks.get(*d).is_some_and(|m| m.contains_key(*f)))
        .collect();
    assert!(p.floors.len() >= 10, "only {} dungeons", p.floors.len());
    assert!(unmasked.is_empty(), "no mask: {unmasked:?}");
}

/// The well's lowest floor holds its three rooms and nothing of the
/// lobby's room 0, which only the filler around it carries.
#[test]
fn each_floor_holds_its_own_rooms() {
    let Some(p) = pictures() else { return };
    let rooms = |dungeon: &MapName, floor: &str| -> Vec<u32> {
        p.masks[dungeon.get()][floor].sizes().into_keys().collect()
    };
    assert_eq!(rooms(map::BOTTOM_OF_THE_WELL, "B2"), [8, 9, 10]);
    for floor in ["2F", "3F", "4F", "5F"] {
        assert!(!rooms(map::FIRE_TEMPLE, floor).contains(&0), "Fire {floor}");
    }
    for floor in ["B1", "B2"] {
        assert!(
            !rooms(map::INSIDE_THE_DEKU_TREE, floor).contains(&0),
            "Deku {floor}"
        );
    }
    assert!(rooms(map::FIRE_TEMPLE, "1F").contains(&0));
}

/// Each dungeon's placements in their room, of those its data puts in
/// one. Most misses hang on a wall, off the painted floor (a lamp, a
/// torch): `zootr probe rooms MAP` lists them.
const PINNED: [(&MapName, usize, usize); 10] = [
    (map::BOTTOM_OF_THE_WELL, 164, 172),
    (map::DODONGO_CAVERN, 187, 213),
    (map::FIRE_TEMPLE, 318, 339),
    (map::FOREST_TEMPLE, 137, 165),
    (map::ICE_CAVERN, 268, 274),
    (map::INSIDE_JABU_JABU_BELLY, 107, 126),
    (map::INSIDE_THE_DEKU_TREE, 126, 149),
    (map::SHADOW_TEMPLE, 264, 281),
    (map::SPIRIT_TEMPLE, 309, 400),
    (map::WATER_TEMPLE, 204, 245),
];

/// What a dungeon's data puts in a room stands in that room on its
/// floor's mask, for each dungeon as many as [`PINNED`] says.
#[test]
fn placements_land_in_their_rooms() {
    let Some(p) = pictures() else { return };
    let heights = dungeon_floors(&p.romfs, Path::new(DEV_DUMP)).unwrap();
    let mut rates = BTreeMap::new();
    for area in &p.areas {
        let (Some(map), Some(frame)) = (&area.maps[0], area.frame) else {
            continue;
        };
        let (Some(masks), Some(heights)) = (p.masks.get(&area.pictures[0]), heights.get(map))
        else {
            continue;
        };
        let landed = landings(&p.romfs, &MapName::of(map), frame, masks, heights).unwrap();
        let hits = landed.iter().filter(|l| l.lands()).count();
        rates.insert(map.clone(), (hits, landed.len()));
    }
    let pinned: BTreeMap<String, (usize, usize)> = (PINNED.iter())
        .map(|(m, hits, of)| (m.get().to_owned(), (*hits, *of)))
        .collect();
    assert_eq!(rates, pinned);
}

/// The menu and the capture table share an order: every area's picture
/// fits its map best at its own camera, but for the few that can't tell
/// (checked by eye with `zootr probe map-fit AREA --out`): the Lost
/// Woods is fog all over, the ruined Market and Ganon's Castle have
/// little placed on their picture, and much of Zora's Fountain and the
/// Colossus lies off the drawn land. Every picture clears a low floor.
#[test]
fn each_area_picture_fits_its_map_best_at_its_own_camera() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let game = Path::new(DEV_DUMP);
    let cams = captures(&romfs, game).unwrap();
    let (mut checked, mut beaten) = (0, Vec::new());
    let all = art::areas(&romfs, game).unwrap();
    for (i, area) in all.iter().enumerate() {
        for age in 0..2 {
            let Some(map) = &area.maps[age] else { continue };
            let pic = (fit::check_picture(area, age).iter())
                .find_map(|n| picture(&romfs, game, n).unwrap())
                .unwrap_or_else(|| panic!("{} has no picture", area.name));
            let mask = fit::Mask::of(&pic);
            let placed = placements_in(&romfs, &MapName::of(map)).unwrap();
            let score = |cam: Capture| {
                let frame = cam.frame(pic.width, pic.height);
                let uvs: Vec<[f32; 2]> = (placed.iter())
                    .map(|p| fit::uv(frame, p.pose.at[0], p.pose.at[2]))
                    .collect();
                mask.score(&uvs)
            };
            let own = score(cams[i].unwrap());
            assert!(own > 0.04, "{} {map}: {own:.3}", area.name);
            // An area inside another's map (the ranch in Hyrule Field)
            // is beaten by its host's camera, which frames the same map.
            let shared = |j: usize| {
                all.get(j)
                    .is_some_and(|a| a.maps.contains(&Some(map.clone())))
            };
            let best = (cams.iter().enumerate())
                .filter(|&(j, _)| j != i && !shared(j))
                .map(|(j, cam)| (cam.map_or(0.0, score), j))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((other, j)) = best.filter(|b| b.0 > own) {
                beaten.push(format!("{map} (camera {j} {other:.3} over {own:.3})"));
            }
            checked += 1;
        }
    }
    assert!(checked > 50, "only {checked} pictures checked");
    const UNSURE: [&str; 5] = [
        "LostWood",
        "Market",
        "GanonCastle",
        "ZoraFountain",
        "DesertColossus",
    ];
    beaten.retain(|b| !UNSURE.iter().any(|u| b.starts_with(u)));
    assert!(beaten.is_empty(), "beaten by another camera: {beaten:?}");
}

/// Each world map spot lands on the drawn land, not the parchment
/// border.
#[test]
fn each_world_spot_lands_on_the_land() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let game = Path::new(DEV_DUMP);
    let mut world = None;
    unpacked_where(
        &romfs,
        game,
        |p| p.contains(art::WORLD_ARCHIVE),
        |_, data, _| {
            if world.is_none() {
                world = ounce_formats::textures_named(data, |n| n == art::WORLD)
                    .ok()
                    .and_then(|mut t| t.pop());
            }
            Ok(())
        },
    )
    .unwrap();
    let world = world.expect("no world map picture");
    // Land is inked everywhere (trees, dunes, rooftops); the parchment
    // border around it has no ink. Each spot needs ink within reach.
    let inked = |x: usize, y: usize| {
        let i = (y * world.width + x) * 4;
        let [r, g, b] = [world.rgba[i], world.rgba[i + 1], world.rgba[i + 2]].map(u32::from);
        r + g + b < 3 * 90
    };
    const REACH: usize = 48;
    let areas = art::areas(&romfs, game).unwrap();
    for area in &areas {
        let name = &area.name;
        let [u, v] = area.world.unwrap_or_else(|| panic!("{name} has no spot"));
        let (x, y) = (
            (u * world.width as f32) as usize,
            (v * world.height as f32) as usize,
        );
        let patch =
            (y - REACH..y + REACH).flat_map(|y| (x - REACH..x + REACH).map(move |x| (x, y)));
        let ink = patch.filter(|&(x, y)| inked(x, y)).count();
        assert!(ink > 40, "{name}'s spot has no ink near it ({ink})");
    }
}
