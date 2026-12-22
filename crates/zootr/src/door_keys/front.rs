//! The front of Impa's house. The game leaves its double door standing open,
//! its leaves part of the house, so her key would lock nothing. With the
//! doors locked, two doors hang in the doorway in their place, and her key
//! opens both.

use std::f32::consts::PI;

use anyhow::{Context, Result, ensure};
use oot_api::{Holds, placement};
use ounce_formats::{Byml, BymlMap, ModBuilder, ShapeMesh, hide_shape};

use super::files::{BAKED, MODEL, WALLS};
use super::locks::{link, list};
use crate::checks::{self, GYAML, SCALE, TRANSLATE, hash_of};
use crate::known::{Name, actor};
use crate::shape::{self, rotation};
use crate::shows::copy_hash;
use crate::warp::{Placement, Pose, pose_of};

/// The house in the child's village, the adult's and the burned one.
const HOUSES: [oot_api::Placement; 3] = [
    placement!(12487532397393612423),
    placement!(12917961458851605964),
    placement!(4761559128635061582),
];

/// The two who go in and out, in each village. A villager opens only the doors
/// their placement links to, and these have none: they'd walk into the shut
/// front all day.
const RESIDENTS: [oot_api::Placement; 6] = [
    placement!(17098880092592091529),
    placement!(12103214172692277280),
    placement!(3259653779204563081),
    placement!(12017054652689871297),
    placement!(4413124610030527498),
    placement!(3049509132581664510),
];

/// The shape its open leaves are in its model.
const LEAVES: &str = "door_facade_low5_kannuki_polySurface7828__Mt_Wood_Kakariko_Door_A";
/// The box the open leaves' walls fill, in the house's space.
const SWUNG: [[f32; 3]; 2] = [[-1.9, 0.55, 7.53], [2.25, 3.35, 9.0]];

/// Each door: its kind, its hinge in the house's space, and whether it is
/// built with its outside behind it, as a left-hinged one is.
const DOORS: [(&Name, [f32; 3], bool); 2] = [
    (actor::OBJ_KAKARIKO_DOOR_A_01, [1.46, 0.58, 7.46], false),
    (actor::OBJ_KAKARIKO_DOOR_A_02, [-1.1, 0.58, 7.46], true),
];
/// Half the doorway's width and its height at the middle, over a door's.
const FIT: [f32; 3] = [1.28 / 1.45, 2.72 / 2.5, 1.0];

/// The doors in the front of each house in [`HOUSES`].
pub(super) const ADDED: [oot_api::Placement; 6] = {
    let mut added = [HOUSES[0]; 6];
    let mut i = 0;
    while i < added.len() {
        let door = i % 2;
        let hash = copy_hash(HOUSES[i / 2].hash, 1 + door);
        added[i] = oot_api::Placement::new(hash, DOORS[door].0.0);
        i += 1;
    }
    added
};

/// The doors in the front of the house `hash` standing at `house`: each
/// one's kind, hash and pose.
fn hung(hash: u64, house: &Pose) -> [(&'static Name, u64, Pose); 2] {
    let turn = rotation(house.rotate);
    let yaw = turn[0][2].atan2(turn[2][2]);
    std::array::from_fn(|i| {
        let (kind, hinge, back) = DOORS[i];
        let pose = Pose {
            at: shape::place(hinge, house),
            rotate: [0.0, yaw + if back { PI } else { 0.0 }, 0.0],
            scale: FIT,
        };
        (kind, copy_hash(hash, 1 + i), pose)
    })
}

/// The front door of the house among `placed`, a map's placements as the
/// game has them. One of the pair: they share a doorway and a key.
pub fn door(placed: &[Placement]) -> Option<Placement> {
    let house = (placed.iter()).find(|p| p.hash.is_some_and(|h| HOUSES.holds(h)))?;
    let [(kind, hash, pose), _] = hung(house.hash?, &house.pose);
    Some(Placement {
        name: kind.get().into(),
        hash: Some(hash),
        label: None,
        pose,
        presence: None,
    })
}

/// Hangs the doors in the front of the house `root` holds, if it does, and
/// shows them to who lives there.
pub(super) fn hang(root: &mut Byml) -> Result<()> {
    let house = checks::actors(root)?
        .iter()
        .find_map(|a| Some((hash_of(a).filter(|h| HOUSES.holds(*h))?, pose_of(a))));
    let Some((hash, house)) = house else {
        return Ok(());
    };
    let doors = hung(hash, &house);
    let actors = list(root, "Actors")?;
    for villager in actors.iter_mut() {
        let Some(who) = hash_of(villager).filter(|h| RESIDENTS.holds(*h)) else {
            continue;
        };
        list(villager, "Links")?.extend(doors.iter().map(|(_, door, _)| link(who, *door)));
    }
    actors.extend(doors.map(|(kind, own, pose)| {
        let floats = |v: [f32; 3]| Byml::Array(v.map(Byml::Float).to_vec());
        let id = Byml::Map(BymlMap::from_iter([("ID".into(), Byml::U64(own))]));
        let placement = BymlMap::from_iter([("Placement".into(), id)]);
        Byml::Map(BymlMap::from_iter([
            (GYAML.into(), Byml::String(kind.get().into())),
            ("Hash".into(), Byml::U64(own)),
            ("Phive".into(), Byml::Map(placement)),
            ("Rotate".into(), floats(pose.rotate)),
            (SCALE.into(), floats(pose.scale)),
            (TRANSLATE.into(), floats(pose.at)),
        ]))
    }));
    Ok(())
}

/// Takes the open leaves off the house: what they show, and their walls.
pub(super) fn clear(builder: &mut ModBuilder) -> Result<()> {
    let model = hide_shape(&builder.read(MODEL)?, LEAVES)?;
    builder.write(MODEL, &model)?;
    let [lo, hi] = SWUNG;
    let within = |p: &[f32; 3]| (0..3).all(|i| (lo[i]..hi[i]).contains(&p[i]));
    let panels = ShapeMesh::without(&builder.read(WALLS)?, |c| c.iter().all(within))?;
    ensure!(!panels.is_empty(), "the open leaves have no walls");
    for baked in BAKED {
        let mut tile = builder.read(baked)?;
        for (old, new) in &panels {
            let mut found = memchr::memmem::find_iter(&tile, old);
            let (at, more) = (found.next(), found.next());
            let at = at.filter(|_| more.is_none());
            let at = at.with_context(|| format!("{baked}: the house's walls aren't there once"))?;
            tile[at..at + new.len()].copy_from_slice(new);
        }
        builder.write(baked, &tile)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::game::dev_dump;
    use crate::warp::{map_of, placed_by_map};

    /// Every village's house gets its pair, a doorway's width apart, and
    /// both who live there open them.
    #[test]
    fn each_village_gets_the_pair_and_its_residents_open_it() {
        let Some(romfs) = dev_dump() else { return };
        let placed = placed_by_map(&romfs, |rel| rel.contains("KakarikoVillage")).unwrap();
        let mut hung = BTreeSet::new();
        let mut residents = BTreeSet::new();
        for rel in checks::banc_files(&romfs).unwrap() {
            let mut root = checks::load_banc(&romfs, &rel).unwrap().root;
            let before = checks::actors(&root).unwrap().len();
            hang(&mut root).unwrap();
            let actors = checks::actors(&root).unwrap();
            let pair = &actors[before..];
            let homes = |a: &&Byml| hash_of(a).is_some_and(|h| RESIDENTS.holds(h));
            if pair.is_empty() {
                let lost = actors.iter().filter(homes).count();
                assert_eq!(lost, 0, "{rel} has who lives in a house it hasn't");
                continue;
            }
            let at: BTreeMap<u64, _> = (pair.iter())
                .map(|d| (hash_of(d).unwrap(), checks::vec3(d, TRANSLATE).unwrap()))
                .collect();
            let [a, b] = at.values().copied().collect::<Vec<_>>()[..] else {
                panic!("{rel}: {} doors", at.len());
            };
            assert!((checks::dist(a, b) - 2.56).abs() < 0.01, "{rel}");
            let door = door(&placed[map_of(&rel)]).unwrap();
            assert_eq!(at[&door.hash.unwrap()], door.pose.at, "{rel}");
            hung.extend(at.keys().copied());
            for who in actors.iter().filter(homes) {
                let links = who.as_map().unwrap()["Links"].as_array().unwrap();
                let to: BTreeSet<u64> = (links.iter())
                    .filter_map(|l| l.as_map().ok()?.get("Dst")?.as_int::<u64>().ok())
                    .collect();
                assert!(at.keys().all(|d| to.contains(d)), "{rel}");
                residents.insert(hash_of(who).unwrap());
            }
        }
        assert_eq!(hung, BTreeSet::from(ADDED.map(|d| d.hash)));
        assert_eq!(residents, BTreeSet::from(RESIDENTS.map(|r| r.hash)));
    }

    /// The open leaves neither show nor stop Link once the doors hang.
    #[test]
    fn the_open_leaves_go() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-front-door");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        clear(&mut builder).unwrap();
        let shown = builder.read(MODEL).unwrap();
        assert_ne!(shown, romfs.read(MODEL).unwrap());
        assert_eq!(hide_shape(&shown, LEAVES).unwrap(), shown);
        let [lo, hi] = SWUNG;
        let within = |p: &[f32; 3]| (0..3).all(|i| (lo[i]..hi[i]).contains(&p[i]));
        let walls = romfs.read(WALLS).unwrap();
        let panels = ShapeMesh::without(&walls, |c| c.iter().all(within)).unwrap();
        for baked in BAKED {
            let (was, now) = (romfs.read(baked).unwrap(), builder.read(baked).unwrap());
            assert_eq!(was.len(), now.len(), "{baked}");
            for (old, _) in &panels {
                let stands = memchr::memmem::find(&now, old).is_some();
                assert!(!stands, "{baked} keeps a leaf's walls");
            }
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
