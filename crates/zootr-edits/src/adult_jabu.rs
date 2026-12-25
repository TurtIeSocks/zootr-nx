//! Jabu-Jabu in the adult fountain (the Adult Jabu-Jabu setting). The adult
//! map has no Jabu, no door to him and no arrival from his belly, so each
//! comes from the child map, read fresh each seed.

use std::collections::HashSet;

use anyhow::{Context, Result, bail, ensure};
use oot_api::{Holds, Placement};
use ounce_formats::{Byml, Fields};
use ounce_romfs::{ModBuilder, Romfs};

use crate::known::{area, field, flag, map};
use crate::settings::AdultJabu;
use crate::{checks, foliage, jabu_wall, placed, start_pos};

/// The child fountain's pieces adult Link needs. The logic groups naming
/// any of them come too, with everything those name: without the group the
/// mouth never opens and the door never fires.
const PIECES: [Placement; 8] = [
    // Jabu, and the door's event request actor.
    Placement::ZFJabu,
    Placement::ZFJabuDoor,
    Placement::ZFJabuDoorWalkInSpot,
    Placement::ZFJabuDoorHorseSpot,
    // Link's arrival from the belly, and the belly's preload.
    Placement::ZFJabuArrival,
    Placement::ZFJabuPreload,
    Placement::ZFJabuMouthWall,
    Placement::ZFJabuMouthLookTarget,
];

/// What stands inside Jabu at [`SPOT`]: the adult fountain's ruined arch
/// (two pillars and the arch, their rock down to the lakebed, the moss and
/// the bird on it). Gone in both modes: it's only in open water off the ice,
/// and the arch's pieces already carry a gate of their own.
const INSIDE: [Placement; 20] = [
    Placement::ZFArchPillar1,
    Placement::ZFArchPillar2,
    Placement::ZFArchPillar3,
    Placement::ZFArchPillar4,
    Placement::ZFArchRubble,
    // Their rock under the water.
    Placement::ZFArchRock1,
    Placement::ZFArchRock2,
    Placement::ZFArchRock3,
    Placement::ZFArchMoss1,
    Placement::ZFArchMoss2,
    Placement::ZFArchMoss3,
    Placement::ZFArchMoss4,
    Placement::ZFArchMoss5,
    Placement::ZFArchMoss6,
    Placement::ZFArchMoss7,
    Placement::ZFArchMoss8,
    Placement::ZFArchMoss9,
    Placement::ZFArchMoss10,
    Placement::ZFArchMoss11,
    Placement::ZFArchBird,
];

/// The Octoroks Jabu would swallow at [`SPOT`], moved to open water the
/// maintainer picked, each kept at its own height. The fountain keeps all
/// four.
const MOVED: [(u64, [f32; 2]); 2] = [
    (Placement::ZFOctorokByJabusHead.hash(), [36.93, -45.94]),
    (Placement::ZFOctorokInJabusBody.hash(), [32.06, -8.83]),
];

/// Where the arch stood, low corner and high corner. The moss, turf, stones
/// and plants painted on it are foliage, not actors, so they stay floating
/// when the arch goes unless this box strips them too.
const ARCH: ([f32; 3], [f32; 3]) = ([44.0, 90.0, -14.0], [60.0, 135.0, 0.0]);

/// The folder holding the fountain's foliage.
const FOLIAGE: &str = "Foliage/Placement/Scene/ZoraFountain";

/// Where Jabu floats in the adult fountain: his centre on the ground plane
/// and his turn from the child spot, in radians. In the child spot he would
/// stand on the ice path to the Ice Cavern and the heart piece on the ice.
/// Every copy turns and moves with him, so his door stays on his mouth.
/// The maintainer picked it live: his mouth by the ice, his fins just clear
/// of the cliff, and room to swim past his tail.
pub struct Spot {
    pub at: [f32; 2],
    pub turn: f32,
}

pub const SPOT: Spot = Spot {
    at: [47.53, -18.92],
    turn: (-34.71_f32).to_radians(),
};

/// Where Link lands walking out of Jabu's belly, and the way he faces
/// (radians about Y): the way the mouth faces, as the child's arrival
/// does. The child's arrival turned with Jabu falls in open water off the
/// ice. The maintainer picked the spot live (2026-12-12).
const LANDING: ([f32; 3], f32) = (
    [40.1, 102.1, -24.2],
    SPOT.turn - std::f32::consts::FRAC_PI_2,
);

/// Jabu himself, among [`PIECES`].
const JABU: Placement = Placement::ZFJabu;

/// His mouth's air wall, among [`PIECES`].
const WALL: Placement = Placement::ZFJabuMouthWall;

/// Link's arrival from the belly, among [`PIECES`].
const ARRIVAL: Placement = Placement::ZFJabuArrival;

/// Copies Jabu's pieces into `rel` when it's one of the adult fountain's
/// files. After Morpha, each copy without a gate of its own stands only
/// once the Water sage is done, the gate the fountain's rubble already has.
pub fn copy(romfs: &Romfs, rel: &str, root: &mut Byml, mode: AdultJabu) -> Result<bool> {
    let adult = map::ZORA_FOUNTAIN_ADULT.get();
    if mode == AdultJabu::Off || !rel.contains(&format!("{adult}_")) {
        return Ok(false);
    }
    let razed = make_room(root)?;
    every_piece(romfs)?;
    let child = checks::load_banc(romfs, &rel.replace(adult, map::ZORA_FOUNTAIN_CHILD.get()))?;
    let mut wanted: HashSet<u64> = PIECES.iter().map(|p| p.hash()).collect();
    let groups: Vec<Byml> = (child.root.as_map()?.get(field::AI_GROUPS.get()))
        .map(|g| g.as_array())
        .transpose()?
        .unwrap_or_default()
        .iter()
        .filter(|g| references(g).iter().any(|h| wanted.contains(h)))
        .cloned()
        .collect();
    groups.iter().for_each(|g| wanted.extend(references(g)));
    let mut groups = groups;
    for group in &mut groups {
        let own = checks::str_field(group, "Logic").and_then(crate::jabu_mouth::to_adult);
        if let Some(own) = own {
            group
                .as_mut_map()?
                .insert("Logic".into(), Byml::String(own.into()));
        }
    }
    let mut copies: Vec<Byml> = (checks::actors(&child.root)?.iter())
        .filter(|a| checks::hash_of(a).is_some_and(|h| wanted.contains(&h)))
        .cloned()
        .collect();
    if copies.is_empty() && groups.is_empty() {
        return Ok(razed);
    }
    let have: HashSet<u64> = checks::actors(root)?
        .iter()
        .filter_map(checks::hash_of)
        .collect();
    if let Some(clash) = copies
        .iter()
        .filter_map(checks::hash_of)
        .find(|h| have.contains(h))
    {
        bail!("{rel} already has {clash}, which Jabu's copy brings");
    }
    let centre = centre(romfs)?;
    for actor in &mut copies {
        match checks::hash_of(actor) == Some(ARRIVAL.hash()) {
            true => land(actor, checks::TRANSLATE, checks::ROTATE)?,
            false => place(actor, centre, &SPOT)?,
        }
        if checks::hash_of(actor) == Some(WALL.hash()) && jabu_wall::LIVE.within(romfs).is_some() {
            jabu_wall::stand_in(actor)?;
        }
    }
    if mode == AdultJabu::AfterMorpha {
        for actor in &mut copies {
            if checks::hash_of(actor) == Some(WALL.hash()) {
                // Its own gate is his mouth alone, which this one asks too.
                actor.as_mut_map()?.remove("Presence");
                checks::gate(actor, jabu_wall::SHUT, false)?;
            } else if !gated(actor) {
                checks::gate(actor, flag::SAGE_OF_WATER_IS_COMPLETED_EXP.get(), false)?;
            }
        }
    }
    let map = root.as_mut_map()?;
    if !groups.is_empty() {
        let list = map
            .entry(field::AI_GROUPS.get().into())
            .or_insert_with(|| Byml::Array(Vec::new()));
        list.as_mut_array()?.extend(groups);
    }
    let list = map
        .entry("Actors".into())
        .or_insert_with(|| Byml::Array(Vec::new()));
    list.as_mut_array()?.extend(copies);
    Ok(true)
}

/// Errors unless the child fountain's two files hold every one of
/// [`PIECES`], as a missing one would leave the adult fountain part of Jabu.
fn every_piece(romfs: &Romfs) -> Result<()> {
    let (folder, child) = (area::ZORA_FOUNTAIN, map::ZORA_FOUNTAIN_CHILD);
    let mut have = HashSet::new();
    for rel in [
        placed::static_file(folder, child),
        placed::dynamic_file(folder, child),
    ] {
        let doc = checks::load_banc(romfs, &rel)?;
        have.extend(
            checks::actors(&doc.root)?
                .iter()
                .filter_map(checks::hash_of),
        );
    }
    let lost = PIECES.iter().find(|p| !have.contains(&p.hash()));
    ensure!(lost.is_none(), "{child} has no {lost:?}");
    Ok(())
}

/// The child fountain's pieces where their copies stand in the adult
/// fountain: what derive places the copied door, and Link's arrival from
/// the belly, by. The map has neither without the copy.
pub fn placed(romfs: &Romfs) -> Result<Vec<placed::Placement>> {
    let child = map::ZORA_FOUNTAIN_CHILD;
    let centre = centre(romfs)?;
    let mut by_map = placed::placed_by_map(romfs, |rel| placed::map_of(rel) == child)?;
    let mut pieces = by_map
        .remove(child)
        .with_context(|| format!("no {child}"))?;
    pieces.retain(|p| p.hash.is_some_and(|h| PIECES.holds(h)));
    for p in &mut pieces {
        p.pose.at = match p.hash == Some(ARRIVAL.hash()) {
            true => LANDING.0,
            false => moved(p.pose.at, centre, &SPOT),
        };
    }
    Ok(pieces)
}

/// Jabu's centre in the child fountain, which every copy turns about.
fn centre(romfs: &Romfs) -> Result<[f32; 3]> {
    let rel = placed::static_file(area::ZORA_FOUNTAIN, map::ZORA_FOUNTAIN_CHILD);
    let doc = checks::load_banc(romfs, &rel)?;
    (checks::actors(&doc.root)?.iter())
        .find(|a| checks::hash_of(a) == Some(JABU.hash()))
        .and_then(|a| checks::vec3(a, checks::TRANSLATE))
        .with_context(|| format!("no Jabu in {rel}"))
}

/// Turns `node` about `centre` by the spot's turn, then moves it as far as
/// the centre moves.
fn place(node: &mut Byml, centre: [f32; 3], spot: &Spot) -> Result<()> {
    let (at, rot) = (checks::TRANSLATE, checks::ROTATE);
    let map = node.as_mut_map()?;
    if let Some(pos) = map.get_mut(at) {
        let v = triple(pos, at)?;
        let [x, _, z] = moved([v[0].as_float()?, 0.0, v[2].as_float()?], centre, spot);
        (v[0], v[2]) = (Byml::Float(x), Byml::Float(z));
    }
    if spot.turn == 0.0 {
        return Ok(());
    }
    let Some(r) = map.get_mut(rot) else {
        return Ok(());
    };
    let r = triple(r, rot)?;
    // Rotate is X·Y·Z: a turn about the world's Y adds to Y while X is 0,
    // and comes off it while X is a half turn (X then flips Y).
    let rx = r[0].as_float()?;
    let turn = match rx.abs() {
        a if a < 0.05 => spot.turn,
        a if (a - std::f32::consts::PI).abs() < 0.05 => -spot.turn,
        _ => bail!("a copy tilts {rx} about X, so a turn about Y isn't one of its angles"),
    };
    r[1] = Byml::Float(r[1].as_float()? + turn);
    Ok(())
}

/// Puts `node` at [`LANDING`], facing its way.
fn land(node: &mut Byml, at: &str, rot: &str) -> Result<()> {
    let map = node.as_mut_map()?;
    let pos = triple(map.get_mut(at).with_context(|| format!("no {at}"))?, at)?;
    *pos = LANDING.0.map(Byml::Float);
    let r = triple(map.get_mut(rot).with_context(|| format!("no {rot}"))?, rot)?;
    *r = [0.0, LANDING.1, 0.0].map(Byml::Float);
    Ok(())
}

/// `at` turned about `centre` by the spot's turn, then moved as far as the
/// centre moves. Its height stays.
fn moved(at: [f32; 3], centre: [f32; 3], spot: &Spot) -> [f32; 3] {
    let (sin, cos) = spot.turn.sin_cos();
    let (dx, dz) = (at[0] - centre[0], at[2] - centre[2]);
    [
        spot.at[0] + dx * cos + dz * sin,
        at[1],
        spot.at[1] - dx * sin + dz * cos,
    ]
}

/// `v`, an X, Y, Z array kept under `key`.
fn triple<'a>(v: &'a mut Byml, key: &str) -> Result<&'a mut [Byml; 3]> {
    let v = v.as_mut_array()?;
    let len = v.len();
    <&mut [Byml; 3]>::try_from(v.as_mut_slice())
        .map_err(|_| anyhow::anyhow!("a {key} has {len} entries, not 3"))
}

/// Takes [`INSIDE`] out of `root` and moves [`MOVED`]. Whether any of
/// either was there.
fn make_room(root: &mut Byml) -> Result<bool> {
    let Some(list) = checks::actor_list(root)? else {
        return Ok(false);
    };
    let before = list.len();
    list.retain(|a| !checks::hash_of(a).is_some_and(|h| INSIDE.holds(h)));
    let mut changed = list.len() < before;
    for actor in list.iter_mut() {
        let Some(&(_, to)) = MOVED
            .iter()
            .find(|(h, _)| checks::hash_of(actor) == Some(*h))
        else {
            continue;
        };
        let at = (actor.as_mut_map()?.get_mut(checks::TRANSLATE))
            .context("a moved Octorok has no spot")?;
        let at = triple(at, checks::TRANSLATE)?;
        at[0] = Byml::Float(to[0]);
        at[2] = Byml::Float(to[1]);
        changed = true;
    }
    Ok(changed)
}

/// The actors a logic group names.
fn references(group: &Byml) -> Vec<u64> {
    (checks::references(group).iter())
        .filter_map(checks::reference)
        .collect()
}

fn gated(actor: &Byml) -> bool {
    actor.as_map().is_ok_and(|m| m.contains_key("Presence"))
}

/// Copies the child fountain's spot out of Jabu to the adult fountain's,
/// at [`LANDING`], in `root`, the arrival points by map.
pub fn arrival(root: &mut Byml, mode: AdultJabu) -> Result<()> {
    if mode == AdultJabu::Off {
        return Ok(());
    }
    let spot = field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY.get();
    let maps = root.as_mut_map()?;
    let child = map::ZORA_FOUNTAIN_CHILD.get();
    let mut pos = (maps.get(child).and_then(|m| m.look(spot)).cloned())
        .with_context(|| format!("no {spot} under {child}"))?;
    land(&mut pos, start_pos::TRANS, start_pos::ROT)?;
    let adult = map::ZORA_FOUNTAIN_ADULT.get();
    (maps.get_mut(adult).with_context(|| format!("no {adult}"))?)
        .as_mut_map()?
        .insert(spot.into(), pos);
    Ok(())
}

/// Strips the foliage where the arch stood, in each of the adult
/// fountain's foliage files.
pub fn strip_foliage(romfs: &Romfs, builder: &mut ModBuilder, mode: AdultJabu) -> Result<()> {
    if mode == AdultJabu::Off {
        return Ok(());
    }
    for rel in foliage_files(romfs)? {
        let (bytes, gone) =
            foliage::strip(&romfs.read(&rel)?, in_arch).with_context(|| rel.clone())?;
        if gone > 0 {
            builder.write(&rel, &bytes)?;
        }
    }
    Ok(())
}

fn in_arch(p: [f32; 3]) -> bool {
    (0..3).all(|a| ARCH.0[a] <= p[a] && p[a] <= ARCH.1[a])
}

/// The adult fountain's foliage files, one per kind (moss, turf, ...).
fn foliage_files(romfs: &Romfs) -> Result<Vec<String>> {
    let mut files = romfs.files(&format!("{FOLIAGE}/{}.", map::ZORA_FOUNTAIN_ADULT.get()))?;
    files.retain(|f| f.ends_with(".flnt.zs"));
    ensure!(!files.is_empty(), "no foliage in {FOLIAGE}");
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::BymlDoc;

    use super::*;
    use crate::dungeon::Dungeon;
    use crate::entrances::{Entrances, Table};
    use crate::game::Release;
    use crate::known::{MapName, actor};
    use crate::logic::World;
    use crate::rules::Ctx;
    use crate::settings::{
        At, Bombchus, Bridge, DoorOfTime, DungeonEntrances, NewGame, Setting, Words,
    };

    /// The adult fountain's map file holding `part` (`Static`, `Dynamic`).
    fn adult_file(romfs: &Romfs, part: &str) -> String {
        let name = format!("{}_{part}", map::ZORA_FOUNTAIN_ADULT.get());
        (checks::banc_files(romfs).unwrap().into_iter())
            .find(|rel| rel.contains(&name))
            .unwrap()
    }

    fn copied(romfs: &Romfs, rel: &str, mode: AdultJabu) -> (bool, Byml) {
        let mut root = checks::load_banc(romfs, rel).unwrap().root;
        (copy(romfs, rel, &mut root, mode).unwrap(), root)
    }

    fn hashes(root: &Byml) -> HashSet<u64> {
        checks::actors(root)
            .unwrap()
            .iter()
            .filter_map(checks::hash_of)
            .collect()
    }

    #[test]
    fn each_mode_copies_jabu_into_the_adult_fountain_or_not() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (fixed, dynamic) = (adult_file(&romfs, "Static"), adult_file(&romfs, "Dynamic"));
        assert!(!copied(&romfs, &fixed, AdultJabu::Off).0);
        let (changed, root) = copied(&romfs, &fixed, AdultJabu::Always);
        assert!(changed);
        let (_, dynamic_root) = copied(&romfs, &dynamic, AdultJabu::Always);
        let have: HashSet<u64> = &hashes(&root) | &hashes(&dynamic_root);
        assert!(
            PIECES.iter().all(|p| have.contains(&p.hash())),
            "every piece copied"
        );
        let groups = root.as_map().unwrap().get(field::AI_GROUPS.get()).unwrap();
        assert!(
            groups
                .as_array()
                .unwrap()
                .iter()
                .any(|g| references(g).contains(&Placement::ZFJabuDoor.hash()))
        );
        // Copying twice brings the same hashes again.
        let mut twice = root.clone();
        assert!(copy(&romfs, &fixed, &mut twice, AdultJabu::Always).is_err());
    }

    #[test]
    fn a_child_fountain_short_a_piece_stops_the_seed() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = placed::static_file(area::ZORA_FOUNTAIN, map::ZORA_FOUNTAIN_CHILD);
        let mut doc = checks::load_banc(&romfs, &rel).unwrap();
        let list = doc.root.as_mut_map().unwrap().get_mut("Actors").unwrap();
        let list = list.as_mut_array().unwrap();
        // Any piece but his own placement, which the copies turn about.
        let held =
            |a: &Byml| checks::hash_of(a).is_some_and(|h| h != JABU.hash() && PIECES.holds(h));
        let gone = list.iter().position(held).unwrap();
        list.remove(gone);
        let dir = scratch::dir("zootr-adult-jabu-short");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        builder.write(&rel, &doc.to_binary()).unwrap();
        builder.finish().unwrap();
        let short = romfs.layered(vec![dir.join("romfs")]);
        let adult = adult_file(&romfs, "Static");
        let mut root = checks::load_banc(&romfs, &adult).unwrap().root;
        let copied = copy(&short, &adult, &mut root, AdultJabu::Always);
        assert!(copied.is_err(), "a piece is missing: {copied:?}");
    }

    /// Derive finds the copied door and Link's arrival from the belly in
    /// the adult fountain where the seed's copies stand.
    #[test]
    fn the_copied_door_and_arrival_stand_where_the_copy_does() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let placed = placed(&romfs).unwrap();
        let door = crate::logic::adult_jabu_door().name.unwrap();
        let named: Vec<_> = (placed.iter())
            .filter(|p| p.label.as_deref() == Some(door.as_str()))
            .map(|p| p.name.as_str())
            .collect();
        assert!(
            named.contains(&crate::known::actor::START_POS.get()),
            "{named:?}"
        );
        assert!(named.len() > 1, "{named:?}");
        let mut copies = HashMap::new();
        for part in ["Static", "Dynamic"] {
            let (_, root) = copied(&romfs, &adult_file(&romfs, part), AdultJabu::Always);
            for a in checks::actors(&root).unwrap() {
                if let (Some(h), Some(at)) =
                    (checks::hash_of(a), checks::vec3(a, checks::TRANSLATE))
                {
                    copies.insert(h, at);
                }
            }
        }
        // The mouth's wall is another actor, fitted over his mouth.
        for p in placed.iter().filter(|p| p.hash != Some(WALL.hash())) {
            let copy = copies[&p.hash.unwrap()];
            let off = (0..3)
                .map(|i| (p.pose.at[i] - copy[i]).abs())
                .fold(0.0, f32::max);
            assert!(
                off < 0.01,
                "{} at {:?}, its copy at {copy:?}",
                p.name,
                p.pose.at
            );
        }
    }

    /// The wall over the copy's shut mouth is one that stops Link in any
    /// map, there until his mouth opens.
    #[test]
    fn the_mouths_wall_stands_until_it_opens() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (_, root) = copied(&romfs, &adult_file(&romfs, "Dynamic"), AdultJabu::Always);
        let wall = (checks::actors(&root).unwrap().iter())
            .find(|a| checks::hash_of(a) == Some(WALL.hash()))
            .unwrap();
        assert_eq!(
            checks::str_field(wall, checks::GYAML),
            Some(jabu_wall::LIVE.get())
        );
        let presence = wall.as_map().unwrap().get("Presence").unwrap();
        assert_eq!(
            checks::str_field(presence, field::FLAG_NAME),
            Some(flag::JAB_JAB_OPENED_MOUTH.get())
        );
    }

    /// 1.0.0 has no wall that stops Link in any map.
    #[test]
    fn the_first_build_keeps_the_mouths_own_wall() {
        let Some(romfs) = crate::game::dev_dump_of(Release::V100) else {
            return;
        };
        let (_, root) = copied(&romfs, &adult_file(&romfs, "Dynamic"), AdultJabu::Always);
        let wall = (checks::actors(&root).unwrap().iter())
            .find(|a| checks::hash_of(a) == Some(WALL.hash()))
            .unwrap();
        assert_eq!(
            checks::str_field(wall, checks::GYAML),
            Some(actor::LAND_ZORA_FOUNTAIN_AIRWALL_JABU_JABU_MOUTH_A_01.get())
        );
    }

    #[test]
    fn after_morpha_gates_each_copy_on_the_water_sage() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sage = flag::SAGE_OF_WATER_IS_COMPLETED_EXP.get();
        for part in ["Static", "Dynamic"] {
            let rel = adult_file(&romfs, part);
            let vanilla = hashes(&checks::load_banc(&romfs, &rel).unwrap().root);
            let (_, root) = copied(&romfs, &rel, AdultJabu::AfterMorpha);
            for actor in checks::actors(&root).unwrap() {
                if vanilla.contains(&checks::hash_of(actor).unwrap()) {
                    continue;
                }
                let presence = actor.as_map().unwrap().get("Presence").unwrap();
                let flag = checks::str_field(presence, field::FLAG_NAME).unwrap();
                // The mouth's wall waits on his mouth as well.
                let mouth = checks::hash_of(actor) == Some(WALL.hash());
                let want = if mouth { jabu_wall::SHUT } else { sage };
                assert_eq!(flag, want, "{rel}: {actor:?}");
            }
        }
    }

    #[test]
    fn the_adult_fountain_gets_the_arrival_from_jabus_belly_on_the_ice() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(start_pos::FILE).unwrap()).unwrap();
        let spot = field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY.get();
        let of = |root: &Byml, map: &MapName| {
            let maps = root.as_map().unwrap();
            maps.get(map.get())
                .unwrap()
                .as_map()
                .unwrap()
                .get(spot)
                .cloned()
        };
        assert!(of(&doc.root, map::ZORA_FOUNTAIN_ADULT).is_none());
        let child = of(&doc.root, map::ZORA_FOUNTAIN_CHILD);
        arrival(&mut doc.root, AdultJabu::Always).unwrap();
        let adult = of(&doc.root, map::ZORA_FOUNTAIN_ADULT).unwrap();
        assert_eq!(checks::vec3(&adult, "Trans").unwrap(), LANDING.0);
        assert_eq!(checks::vec3(&adult, "Rot").unwrap(), [0.0, LANDING.1, 0.0]);
        assert_eq!(of(&doc.root, map::ZORA_FOUNTAIN_CHILD), child);
    }

    #[test]
    fn what_stands_inside_jabu_goes_with_the_setting_on() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (mut kept, mut razed) = (HashSet::new(), HashSet::new());
        for part in ["Dynamic", "Static"] {
            let rel = adult_file(&romfs, part);
            kept.extend(hashes(&copied(&romfs, &rel, AdultJabu::Off).1));
            razed.extend(hashes(&copied(&romfs, &rel, AdultJabu::Always).1));
        }
        assert!(
            INSIDE.iter().all(|h| kept.contains(&h.hash())),
            "a hash in INSIDE isn't in the map"
        );
        assert!(!INSIDE.iter().any(|h| razed.contains(&h.hash())));
    }

    #[test]
    fn the_octoroks_jabu_would_swallow_move_to_open_water() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = adult_file(&romfs, "Dynamic");
        let spots = |root: &Byml| -> Vec<[f32; 3]> {
            let actors = checks::actors(root).unwrap();
            (MOVED.iter())
                .map(|(h, _)| {
                    let a = actors
                        .iter()
                        .find(|a| checks::hash_of(a) == Some(*h))
                        .unwrap();
                    checks::vec3(a, checks::TRANSLATE).unwrap()
                })
                .collect()
        };
        let before = spots(&copied(&romfs, &rel, AdultJabu::Off).1);
        let after = spots(&copied(&romfs, &rel, AdultJabu::Always).1);
        for ((was, now), (_, to)) in before.iter().zip(&after).zip(MOVED) {
            assert_eq!([now[0], now[2]], to);
            assert_eq!(now[1], was[1], "each keeps its height");
        }
    }

    #[test]
    fn the_foliage_where_the_arch_stood_goes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut gone = 0;
        for rel in foliage_files(&romfs).unwrap() {
            let (bytes, n) = foliage::strip(&romfs.read(&rel).unwrap(), in_arch).unwrap();
            gone += n;
            // A second pass finds nothing left standing in the box.
            assert_eq!(foliage::strip(&bytes, in_arch).unwrap().1, 0, "{rel}");
        }
        assert!(gone > 0, "the arch had foliage");
    }

    #[test]
    fn each_copy_turns_and_moves_with_jabu() {
        let centre = [10.0, 0.0, 0.0];
        // A quarter turn, Jabu moved to the origin.
        let spot = Spot {
            at: [0.0, 0.0],
            turn: std::f32::consts::FRAC_PI_2,
        };
        let node = |pos: [f32; 3], rot: [f32; 3]| {
            let (pos, rot) = (checks::triple(pos), checks::triple(rot));
            Byml::Map(
                [
                    (checks::TRANSLATE.into(), pos),
                    (checks::ROTATE.into(), rot),
                ]
                .into_iter()
                .collect(),
            )
        };
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        // His mouth 5 in front of him, facing -x (yaw -pi/2).
        let half = std::f32::consts::FRAC_PI_2;
        let mut mouth = node([5.0, 1.0, 0.0], [0.0, -half, 0.0]);
        place(&mut mouth, centre, &spot).unwrap();
        // Facing -x turned a quarter faces +z (yaw 0): 5 along +z.
        assert!(close(
            checks::vec3(&mouth, checks::TRANSLATE).unwrap(),
            [0.0, 1.0, 5.0]
        ));
        assert!(close(
            checks::vec3(&mouth, checks::ROTATE).unwrap(),
            [0.0, 0.0, 0.0]
        ));
        // An upside-down Euler turns its yaw the other way.
        let pi = std::f32::consts::PI;
        let mut flipped = node([10.0, 0.0, 0.0], [pi, 0.0, pi]);
        place(&mut flipped, centre, &spot).unwrap();
        assert!(close(
            checks::vec3(&flipped, checks::ROTATE).unwrap(),
            [pi, -half, pi]
        ));
        // A roll about Z rides along.
        let mut rolled = node([10.0, 0.0, 0.0], [0.0, -half, half]);
        place(&mut rolled, centre, &spot).unwrap();
        assert!(close(
            checks::vec3(&rolled, checks::ROTATE).unwrap(),
            [0.0, 0.0, half]
        ));
        // A tilt about X can't turn about Y.
        let mut leaning = node([0.0; 3], [0.3, 0.0, 0.0]);
        assert!(place(&mut leaning, centre, &spot).is_err());
    }

    #[test]
    fn a_short_spot_is_an_error() {
        let spot = Spot {
            at: [0.0, 0.0],
            turn: std::f32::consts::FRAC_PI_2,
        };
        let short = |key: &str| {
            let v = |n: usize| Byml::Array(vec![Byml::Float(0.0); n]);
            let (pos, rot) = if key == checks::TRANSLATE {
                (1, 3)
            } else {
                (3, 1)
            };
            Byml::Map(
                [
                    (checks::TRANSLATE.into(), v(pos)),
                    (checks::ROTATE.into(), v(rot)),
                ]
                .into_iter()
                .collect(),
            )
        };
        for key in [checks::TRANSLATE, checks::ROTATE] {
            let err = place(&mut short(key), [0.0; 3], &spot);
            assert!(err.is_err(), "{key}");
        }
    }

    /// Whether logic beats the seed `new_game` with every item the checks
    /// hold and the setting adds, as fill gets them: the rewards stay with
    /// their bosses.
    fn beaten(romfs: &Romfs, new_game: &NewGame, doors: &Entrances) -> bool {
        let checks = crate::holders::roster::dealt(romfs, new_game).unwrap();
        let book = crate::rules::Book::built_in().unwrap();
        let world = World::build(romfs, book, &Ctx::new(new_game, doors), &checks).unwrap();
        let added = crate::pool::added(new_game);
        let pool = (checks.iter().map(crate::keys::held)).chain(added.iter().map(|i| i.get()));
        let all = crate::logic::held::everything(&crate::logic::held::start(new_game), pool);
        world.beaten(&world.play(&all, &HashMap::new()).have)
    }

    /// Doors shuffled, Jabu-Jabu's mouth and the Door of Time
    /// open (so the Zora's Sapphire inside Jabu never holds adult back), and
    /// `adult_jabu`. The bridge is the game's own, and Bombchus have their
    /// default cap, for the Spirit trial.
    fn jabu_seed(adult_jabu: AdultJabu) -> NewGame {
        NewGame {
            dungeon_entrances: DungeonEntrances::On,
            adult_jabu,
            on: Words::of([
                At::On(Setting::JabuOpen),
                DoorOfTime::Open.at(),
                Bridge::Vanilla.at(),
                Bombchus::Free.at(),
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn the_water_temple_behind_jabu_jabus_door_needs_adult_jabu_jabu() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Jabu-Jabu stays child Link's, behind Dodongo's Cavern's door, so
        // his Barinade still gives the Song of Time its third stone.
        let water = || {
            Entrances::cycled(
                &Table::read(&romfs).unwrap(),
                &[
                    Dungeon::JabuJabu,
                    Dungeon::WaterTemple,
                    Dungeon::DodongosCavern,
                ],
            )
        };
        let vanilla = Entrances::default();
        assert!(beaten(&romfs, &jabu_seed(AdultJabu::Off), &vanilla));
        assert!(!beaten(&romfs, &jabu_seed(AdultJabu::Off), &water()));
        assert!(beaten(&romfs, &jabu_seed(AdultJabu::Always), &water()));
        // Morpha waits in the Water Temple, behind the door he'd open.
        assert!(!beaten(
            &romfs,
            &jabu_seed(AdultJabu::AfterMorpha),
            &water()
        ));
    }
}
