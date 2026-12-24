//! The doors' placements. A door the game never shuts is of a kind that
//! can't be locked, so it becomes a copy of its kind built like the shops'
//! doors, with their refusal. One no level logic runs gets a group of its
//! own, which only a map's static half can hold: a door in the other half
//! moves there.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use anyhow::{Context, Result, ensure};
use oot_api::{Holds, Placement};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::front;
use super::lines;
use super::logic::{POTION_BACK_GRAPH, own_graph};
use crate::actors;
use crate::actors::{PARENT, Tables, actor_path, work};
use crate::buildings::{ADDED, Building, building_of};
use crate::checks::copy_hash;
use crate::checks::{self, DYNAMIC, GYAML, ROTATE, TRANSLATE, hash_of, str_field};
use crate::known::{ActorName, Name, actor, field};
use crate::placed::{Pose, is_dynamic, is_static, twin};
use crate::rsdb::Tags;
use crate::shape::{self, rotation};

/// The adult's door to Dampe's hut, the graveyard's own kind.
pub(super) const GRAVE: Placement = Placement::GraveyardDampesHutAdultDoor;

/// The child's door at the back of Kakariko's potion shop.
pub(super) const POTION_BACK: Placement = Placement::KakPotionShopBackChildDoor;

/// The doors given a graph of their own: those the game wired nothing to,
/// and the adult's at Talon's, whose graph asks questions only the child's
/// map answers. Unanswered they let him in, but not beside a key's.
const OWN: [Placement; 10] = [
    Placement::MarketGuardHouseAdultDoor,
    Placement::KakImpasHouseChildDoor,
    Placement::KakImpasHouseBurnedDoor,
    Placement::KakImpasHouseAdultDoor,
    GRAVE,
    Placement::LLRStablesChildDoor,
    Placement::LLRStablesAdultDoor,
    Placement::LHLabChildDoor,
    Placement::LHLabAdultDoor,
    Placement::LLRTalonsHouseAdultDoor,
];

/// Whether the door placed as `hash` is given a graph of its own: one of
/// [`OWN`], or one we hang.
pub(super) fn alone(hash: u64) -> bool {
    OWN.holds(hash) || ADDED.contains(&hash)
}

/// The group of the child's door at the back of Kakariko's potion shop.
const BACK_GROUP: u64 = 9453754480408278967;

/// Each kind of door that can't be locked, and a lockable door hinged on
/// the same side.
const KINDS: [(&ActorName, &ActorName); 10] = [
    (actor::OBJ_DOOR_PODS_ROOM, RIGHT),
    (actor::OBJ_DOOR_A_02, RIGHT),
    (actor::OBJ_DOOR_NPC_HOUSE_A, RIGHT),
    (actor::OBJ_DOOR_NPC_HOUSE_B, RIGHT),
    (actor::OBJ_KAKARIKO_DOOR_A_01, RIGHT),
    (actor::OBJ_KAKARIKO_DOOR_A_02, LEFT),
    (actor::OBJ_KAKARIKO_DOOR_A_07, LEFT),
    (actor::OBJ_KAKARIKO_DOOR_A_08, LEFT),
    (actor::OBJ_LON_LON_DOOR_A_03, LEFT),
    (actor::OBJ_LAKE_HRL_DOOR_A_01, RIGHT),
];

/// The anchors of a door that refuses Link, and where each stands from the
/// door's hinge, as the shops' do.
const ANCHORS: [(&Name, [f32; 3]); 2] = [
    (field::KNOCK_DOOR_POS, [-0.713, 0.0, 0.29]),
    (field::LOOK_AT_DOOR, [-0.713, 1.915, 0.051]),
];

const RIGHT: &ActorName = actor::OBJ_KAKARIKO_DOOR_A_03;
const LEFT: &ActorName = actor::OBJ_LON_LON_DOOR_A_01;

/// What every copy's param is sized like: the left door, whose five parts
/// of its own are as many as any copy has. Sized by bytes like the right
/// door's one part, the Market's crashed the Mac at load (`main+0x668f50`).
const ROOMY: &ActorName = LEFT;

/// The lockable copy of the door kind `kind`.
fn lockable(kind: &str) -> String {
    format!("Obj_Rando_Locked{}", kind.trim_start_matches("Obj"))
}

/// Writes the lockable copy of each kind of door that can't be locked.
pub(super) fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    tags: &mut Tags,
) -> Result<()> {
    let roomy = ActorPack::load(romfs, ROOMY.get())?;
    let roomy = actors::raw(&roomy, &actor_path(ROOMY.get()))?.len();
    for (kind, like) in KINDS {
        let (kind, like) = (kind.get(), like.get());
        let name = lockable(kind);
        let (plain, lender) = (ActorPack::load(romfs, kind)?, ActorPack::load(romfs, like)?);
        let own = actor_path(kind);
        let mut param = BymlDoc::parse(&actors::raw(&plain, &own)?)?;
        take_lock(param.root.as_mut_map()?, &lender)
            .with_context(|| format!("making {kind} lockable"))?;
        let param = param.to_binary();
        let mut pack = plain.writer();
        let held = plain.files();
        for path in lender.files().into_iter().filter(|f| !held.contains(f)) {
            let data = actors::raw(&lender, &path)?;
            pack.add_file(path, data);
        }
        let (path, theirs) = (actor_path(&name), actor_path(ROOMY.get()));
        builder.add_entry(&path, &theirs, roomy, param.len().max(roomy))?;
        pack.add_file(path, param);
        let file = ounce_romfs::pack_file;
        builder.add(&file(&name), &pack.to_binary(), &file(like))?;
        tables.copy(&name, kind)?;
        tables.take(&name, like, &[field::S_LINK_USER_NAME.get()])?;
        tags.copy(&name, kind)?;
    }
    Ok(())
}

/// The plain door's `param` built on the lockable doors' base, asking on the
/// side `lender` does.
fn take_lock(param: &mut BymlMap, lender: &ActorPack) -> Result<()> {
    let base = actor_path(actor::OBJ_BASE_RESTRICTED_DOOR_A_02.get());
    param.insert(PARENT.into(), Byml::String(work(&base).into()));
    let asks: &str = field::ATTENTION_SENDER_REF;
    let sender = actors::path_of(lender, asks)?;
    let parts = (param.get_mut(actors::COMPONENTS))
        .context("a door with no parts")?
        .as_mut_map()?;
    // Its own takes the place of the base's, which holds the lock.
    let memory: &str = field::BLACKBOARD_REF;
    parts.remove(memory);
    parts.insert(asks.into(), actors::reference(&sender));
    Ok(())
}

/// Locks each building door in `root`, the map `rel`. Returns whether it
/// changed.
pub(super) fn place(romfs: &Romfs, rel: &str, root: &mut Byml) -> Result<bool> {
    let mut changed = false;
    let mut alone = Vec::new();
    if is_dynamic(rel) {
        changed |= leave(root)?;
    }
    // The half that holds the map's groups.
    if is_static(rel) {
        front::hang(root)?;
        let other = twin(rel);
        if romfs.has(&other) {
            let doc = checks::load_banc(romfs, &other)?;
            let moved: Vec<Byml> = (checks::actors(&doc.root)?.iter())
                .filter(|a| alone_door(a).is_some())
                .cloned()
                .collect();
            if !moved.is_empty() {
                list(root, "Actors")?.extend(moved);
            }
        }
        alone.extend((checks::actors(root)?.iter()).filter_map(alone_door));
    }
    for door in checks::actors_mut(root)? {
        let Some(building) = hash_of(door).and_then(building_of) else {
            continue;
        };
        lock(door, building)?;
        changed = true;
    }
    for (hash, building) in alone {
        let groups = list(root, field::AI_GROUPS.get())?;
        groups.retain(|g| !runs_only(g, hash));
        groups.push(group(hash, building));
    }
    if changed {
        back(root).with_context(|| rel.to_owned())?;
        anchor(romfs, root)?;
    }
    Ok(changed)
}

/// Gives each building door in `root` the anchors a shop's links to, if it
/// has none: where the refusal's camera looks from, and what Link looks at.
/// Without them the camera shows the sky.
fn anchor(romfs: &Romfs, root: &mut Byml) -> Result<()> {
    let actors = list(root, "Actors")?;
    let knocks: Vec<u64> = (actors.iter())
        .filter(|a| str_field(a, "Name") == Some(field::KNOCK_DOOR_POS))
        .filter_map(hash_of)
        .collect();
    let mut anchors = Vec::new();
    // Each kind's side, found once: it loads an actor pack.
    let mut sides = HashMap::new();
    for door in actors.iter_mut() {
        let Some(hash) = hash_of(door).filter(|h| building_of(*h).is_some()) else {
            continue;
        };
        let pose = Pose {
            at: checks::vec3(door, TRANSLATE).context("a door that stands nowhere")?,
            rotate: checks::vec3(door, ROTATE).unwrap_or_default(),
            scale: [1.0; 3],
        };
        let kind = str_field(door, GYAML)
            .context("a door of no kind")?
            .to_owned();
        if checks::linked(door).any(|h| knocks.contains(&h)) {
            continue;
        }
        let side = match sides.entry(kind) {
            Entry::Occupied(found) => *found.get(),
            Entry::Vacant(new) => {
                let side = outside(romfs, new.key())?;
                *new.insert(side)
            }
        };
        let out = rotation(pose.rotate).map(|row| side * row[2]);
        // Each anchor faces the door.
        let yaw = (-out[0]).atan2(-out[2]);
        let links = list(door, "Links")?;
        for (k, (name, [x, y, z])) in ANCHORS.iter().enumerate() {
            let own = copy_hash(hash, 2 + k);
            links.push(link(hash, own));
            anchors.push(stood(
                name,
                own,
                shape::place([*x, *y, side * z], &pose),
                yaw,
            ));
        }
    }
    actors.extend(anchors);
    Ok(())
}

/// Which way along a door's Z its outside lies. A left-hinged kind is built
/// the other way round.
fn outside(romfs: &Romfs, kind: &str) -> Result<f32> {
    let lent = (KINDS.iter()).find(|(k, _)| lockable(k) == kind);
    let like = lent.map_or(kind, |(_, like)| like.get());
    let pack = ActorPack::load(romfs, like)?;
    // A shop's door takes its part from its base, which is right-hinged.
    let sender = actors::path_of(&pack, field::ATTENTION_SENDER_REF);
    let left = sender.is_ok_and(|path| path.contains("LeftSideDoor"));
    Ok(if left { -1.0 } else { 1.0 })
}

/// Placement `from`'s link to `to`.
pub(super) fn link(from: u64, to: u64) -> Byml {
    let kind = || Byml::String("Reference".into());
    Byml::Map(BymlMap::from_iter([
        ("Dst".into(), Byml::U64(to)),
        ("Gyaml".into(), kind()),
        ("Name".into(), kind()),
        ("Src".into(), Byml::U64(from)),
    ]))
}

/// The anchor `name` placed as `hash` at `at`, turned by `yaw`.
fn stood(name: &Name, hash: u64, at: [f32; 3], yaw: f32) -> Byml {
    let text = |s: &str| Byml::String(s.into());
    let floats = |v: [f32; 3]| Byml::Array(v.map(Byml::Float).to_vec());
    let own = Byml::Map(BymlMap::from_iter([("ID".into(), Byml::U64(hash))]));
    let placement = BymlMap::from_iter([("Placement".into(), own)]);
    Byml::Map(BymlMap::from_iter([
        (GYAML.into(), text(actor::DESTINATION_ANCHOR)),
        ("Hash".into(), Byml::U64(hash)),
        ("Name".into(), text(name)),
        ("Phive".into(), Byml::Map(placement)),
        (ROTATE.into(), floats([0.0, yaw, 0.0])),
        (TRANSLATE.into(), floats(at)),
    ]))
}

/// The door `actor` is and its building, if it gets a graph of its own.
fn alone_door(actor: &Byml) -> Option<(u64, &'static Building)> {
    let hash = hash_of(actor).filter(|h| alone(*h))?;
    Some((hash, building_of(hash)?))
}

/// Takes the doors that move to the map's other half out of `root`.
fn leave(root: &mut Byml) -> Result<bool> {
    let actors = list(root, "Actors")?;
    let had = actors.len();
    actors.retain(|a| alone_door(a).is_none());
    Ok(actors.len() < had)
}

/// `root`'s list `key`, made if it has none.
pub(super) fn list<'a>(root: &'a mut Byml, key: &str) -> Result<&'a mut Vec<Byml>> {
    let list = (root.as_mut_map()?.entry(key.into())).or_insert_with(|| Byml::Array(Vec::new()));
    Ok(list.as_mut_array()?)
}

/// Makes the placement `door` lockable, saying `building`'s line where it
/// has no refusal of its own.
fn lock(door: &mut Byml, building: &Building) -> Result<()> {
    let kind = str_field(door, GYAML).context("a door of no kind")?;
    let copy = (KINDS.iter().any(|(k, _)| *k == kind)).then(|| lockable(kind));
    let asks: &str = field::CHECK_EVENT_NAME;
    let own = (door.as_map()?.get(DYNAMIC))
        .and_then(|d| d.as_map().ok())
        .is_some_and(|d| d.contains_key(asks));
    let map = door.as_mut_map()?;
    if let Some(copy) = copy {
        map.insert(GYAML.into(), Byml::String(copy.into()));
    }
    if !own {
        map.insert("Name".into(), Byml::String(lines::label(building).into()));
    }
    Ok(())
}

/// Whether `group` runs the placement `hash` and nothing else.
fn runs_only(group: &Byml, hash: u64) -> bool {
    matches!(checks::references(group), [one] if checks::reference(one) == Some(hash))
}

/// A group running the graph `building`'s lone doors have, over `door`.
fn group(door: u64, building: &Building) -> Byml {
    let graph = own_graph(building);
    let hash = copy_hash(door, 1);
    let called = format!("{graph}_{:04x}", hash as u16);
    let mut group = runs(&graph);
    group.insert("Hash".into(), Byml::U64(hash));
    group.insert("InstanceName".into(), Byml::String(called.into()));
    let door = referring(&graph, door);
    group.insert("References".into(), Byml::Array(vec![door]));
    Byml::Map(group)
}

/// A group's fields that say it runs `graph`.
fn runs(graph: &str) -> BymlMap {
    let module = format!("Logic/Module/{graph}/{graph}.logic.module.ain");
    BymlMap::from_iter([("Logic".into(), Byml::String(module.into()))])
}

/// A group's entry that gives placement `hash` to its graph's node `name`.
fn referring(name: &str, hash: u64) -> Byml {
    let text = || Byml::String(name.into());
    Byml::Map(BymlMap::from_iter([
        ("Id".into(), text()),
        ("Path".into(), text()),
        ("Reference".into(), Byml::U64(hash)),
    ]))
}

/// Points the group of the potion shop's back door at the graph of its own,
/// which holds the door itself where the game's calls one it shares. The
/// map with the door must have the group.
fn back(root: &mut Byml) -> Result<()> {
    let door = Some(POTION_BACK.hash());
    let holds = checks::actors(root)?.iter().any(|a| hash_of(a) == door);
    let groups = list(root, field::AI_GROUPS.get())?;
    let Some(group) = (groups.iter_mut()).find(|g| hash_of(g) == Some(BACK_GROUP)) else {
        ensure!(!holds, "no back door group");
        return Ok(());
    };
    let group = group.as_mut_map()?;
    group.extend(runs(POTION_BACK_GRAPH));
    let parts = (group.get_mut("References"))
        .context("the back door's group holds nothing")?
        .as_mut_array()?;
    let area: &str = field::FALL_LIFTED_CUCCO_AREA_870E;
    parts.retain(|r| str_field(r, "Id") == Some(area));
    parts.push(referring(POTION_BACK_GRAPH, POTION_BACK.hash()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::vec3::dist;
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::buildings::BUILDINGS;
    use crate::game::dev_dump;

    /// Every door lands in one map half, of a kind that can be locked, with
    /// a line to say, and each lone one has a group in that map.
    #[test]
    fn every_door_is_placed_once_and_can_be_locked() {
        let Some(romfs) = dev_dump() else { return };
        let mut maps: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        for rel in checks::banc_files(&romfs).unwrap() {
            let mut root = checks::load_banc(&romfs, &rel).unwrap().root;
            let before = checks::actors(&root).unwrap().len();
            if !place(&romfs, &rel, &mut root).unwrap() {
                assert_eq!(checks::actors(&root).unwrap().len(), before);
                continue;
            }
            let groups = list(&mut root, field::AI_GROUPS.get()).unwrap().clone();
            let hashes: BTreeSet<u64> = groups.iter().filter_map(hash_of).collect();
            assert_eq!(
                hashes.len(),
                groups.len(),
                "{rel} has two groups of one hash"
            );
            let held = |door: u64| {
                (groups.iter())
                    .flat_map(checks::references)
                    .filter(|r| checks::reference(r) == Some(door))
                    .count()
            };
            for door in checks::actors(&root).unwrap() {
                let hash = hash_of(door).unwrap();
                let Some(building) = building_of(hash) else {
                    continue;
                };
                maps.entry(hash).or_default().push(rel.clone());
                let knocks = checks::linked(door)
                    .filter_map(|to| {
                        checks::actors(&root)
                            .unwrap()
                            .iter()
                            .find(|a| hash_of(a) == Some(to))
                    })
                    .filter(|a| str_field(a, "Name") == Some(field::KNOCK_DOOR_POS))
                    .map(|a| {
                        dist(
                            checks::vec3(a, TRANSLATE).unwrap(),
                            checks::vec3(door, TRANSLATE).unwrap(),
                        )
                    });
                let knocks: Vec<f32> = knocks.collect();
                assert!(
                    matches!(knocks[..], [d] if d < 1.2),
                    "{rel}: {hash} {knocks:?}"
                );
                let kind = str_field(door, GYAML).unwrap();
                assert!(KINDS.iter().all(|(k, _)| *k != kind), "{rel}: {kind}");
                if alone(hash) {
                    assert!(is_static(&rel), "{rel} can't hold {hash}'s group");
                }
                assert_eq!(held(hash), 1, "{rel}: {hash} in its groups");
                let asks: &str = field::CHECK_EVENT_NAME;
                let own = (door.as_map().unwrap().get(DYNAMIC))
                    .is_some_and(|d| d.as_map().unwrap().contains_key(asks));
                if !own {
                    assert_eq!(str_field(door, "Name"), Some(&*lines::label(building)));
                }
            }
        }
        for door in BUILDINGS.iter().flat_map(|b| b.opens()) {
            let found = maps.get(&door).map_or(0, Vec::len);
            assert!(found > 0, "{door} is in no map");
            let set: BTreeSet<_> = maps[&door].iter().collect();
            assert_eq!(set.len(), found, "{door} is twice in a map");
        }
    }

    #[test]
    fn each_lockable_kind_keeps_its_looks_and_takes_the_lock() {
        let Some(romfs) = dev_dump() else { return };
        for (kind, like) in KINDS {
            let load = |n: &Name| ActorPack::load(&romfs, n.get()).unwrap();
            let (plain, lender) = (load(kind), load(like));
            let own = actors::raw(&plain, &actor_path(kind.get())).unwrap();
            let before = BymlDoc::parse(&own).unwrap().root;
            let mut param = before.clone();
            take_lock(param.as_mut_map().unwrap(), &lender).unwrap();
            let param = param.as_map().unwrap();
            let looks = |p: &BymlMap| actors::component(p, actors::MODEL);
            assert_eq!(looks(param), looks(before.as_map().unwrap()), "{kind}");
            assert!(looks(param).is_some(), "{kind}");
            let files: BTreeSet<String> =
                (plain.files().into_iter()).chain(lender.files()).collect();
            let base = param.get(PARENT).unwrap().as_string().unwrap().to_string();
            let mut named = vec![base];
            let parts = actors::components(param).unwrap();
            let roomy = load(ROOMY);
            let roomy = actors::raw(&roomy, &actor_path(ROOMY.get())).unwrap();
            let roomy = BymlDoc::parse(&roomy).unwrap().root;
            let room = actors::components(roomy.as_map().unwrap()).unwrap().len();
            assert!(
                parts.len() <= room,
                "{kind} has more parts than its size allows"
            );
            named.extend(parts.values().map(|v| v.as_string().unwrap().to_string()));
            for path in named {
                let path = ounce_romfs::pack_path(&path);
                // The lab's door reads one the game keeps outside packs.
                let outside = path.starts_with("ActorSystem/");
                assert!(outside || files.contains(&path), "{kind} lacks {path}");
            }
        }
    }

    /// Without its group the potion shop's back door was never pointed at
    /// its graph, and nothing said so.
    #[test]
    fn the_back_doors_map_without_its_group_is_refused() {
        needs_names!();
        let actors = |list| Byml::Map(BymlMap::from_iter([("Actors".into(), Byml::Array(list))]));
        let own = ("Hash".into(), Byml::U64(POTION_BACK.hash()));
        let door = Byml::Map(BymlMap::from_iter([own]));
        assert!(back(&mut actors(vec![])).is_ok());
        assert!(back(&mut actors(vec![door])).is_err());
    }

    /// The doors the game gave anchors have them on the side we'd put ours.
    #[test]
    fn the_shops_anchors_stand_outside_by_our_rule() {
        let Some(romfs) = dev_dump() else { return };
        let mut seen = 0;
        for rel in checks::banc_files(&romfs).unwrap() {
            let root = checks::load_banc(&romfs, &rel).unwrap().root;
            let actors = checks::actors(&root).unwrap();
            for door in actors {
                if hash_of(door).and_then(building_of).is_none() {
                    continue;
                }
                let to: Vec<u64> = checks::linked(door).collect();
                let knock = actors.iter().find(|a| {
                    str_field(a, "Name") == Some(field::KNOCK_DOOR_POS)
                        && hash_of(a).is_some_and(|h| to.contains(&h))
                });
                let Some(knock) = knock else { continue };
                let at = |a| checks::vec3(a, TRANSLATE).unwrap();
                let turn = rotation(checks::vec3(door, ROTATE).unwrap_or_default());
                let z: f32 = (0..3)
                    .map(|i| (at(knock)[i] - at(door)[i]) * turn[i][2])
                    .sum();
                let kind = str_field(door, GYAML).unwrap();
                assert!(
                    z * outside(&romfs, kind).unwrap() > 0.2,
                    "{rel}: {kind} {z}"
                );
                seen += 1;
            }
        }
        assert!(seen > 10, "{seen}");
    }
}
