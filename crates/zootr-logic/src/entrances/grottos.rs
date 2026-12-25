//! Grottos (total entrance spec, stage 5): a grotto's room lies under its
//! hole, in its own map. The hole's event warps Link to the hole entrance
//! anchor among those its actor links, and the bean leaf's event to the
//! linked hole exit anchor, both found by name. So a hole leads into
//! another grotto of its map by linking that one's anchors. Into another
//! map, the hole's event actor turns into a loading zone's door in place:
//! the hole's own logic still starts it.
//!
//! With the setting on, each grotto both ages visit trades: its hole
//! (the way into its room) and its leaf (the way out) are two exits of
//! the table. Four grottos only one age visits stay put, since the other
//! age's map has no room to land in.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::{dist, flat};
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;

use super::table::{folder, shared_area};
use super::{Block, DOOR_ACTOR, Entrances, Kind, Role, Table};
use super::{made, reveal};
use crate::checks::{
    DYNAMIC, GYAML, ROTATE, TRANSLATE, actor_list, actors, actors_mut, hash_of, linked, load_banc,
    placement, str_field, triple, vec3,
};
use crate::known::{AreaName, MapName, actor, field, flow};
use crate::placed::{is_dynamic, is_static, static_file, twin};
use crate::world::node_of;

/// A grotto both ages visit, found in each of its area's maps by where
/// its hole's event actor stands.
pub struct Site {
    /// As `--door` and the spoiler name it.
    pub id: &'static str,
    pub label: &'static str,
    /// Its map, as the child's names it.
    pub map: &'static MapName,
    /// Where its hole's event actor stands in the child's map.
    pub mouth: [f32; 3],
}

const fn site(
    id: &'static str,
    label: &'static str,
    map: &'static MapName,
    mouth: [f32; 3],
) -> Site {
    Site {
        id,
        label,
        map,
        mouth,
    }
}

/// Every grotto both ages visit. Left out: Hyrule Castle's and Lon Lon
/// Ranch's (in Hyrule Field) only the child's maps hold, and Gerudo
/// Fortress's and Dampe's grave only the adult's do.
#[rustfmt::skip]
pub const GROTTOS: [Site; 33] = {
    use crate::known::map::{
        DEATH_MOUNTAIN_CRATER_CHILD, DEATH_MOUNTAIN_TRAIL_CHILD, DESERT_COLOSSUS_CHILD,
        GERUDO_VALLEY_CHILD, GORON_CITY_CHILD, GRAVEYARD_CHILD, HYRULE_FIELD_CHILD,
        KAKARIKO_VILLAGE_CHILD, KOKIRI_FOREST_CHILD, LOST_WOOD_CHILD,
        SACRED_FOREST_MEADOW_CHILD, ZORA_DOMAIN_CHILD, ZORA_RIVER_CHILD,
    };
    const HF: &MapName = HYRULE_FIELD_CHILD;
    [
        site("storms-grotto", "Kokiri Forest Storms Grotto", KOKIRI_FOREST_CHILD, [-50.6, 122.4, -60.5]),
        site("near-shortcuts-grotto", "Lost Woods Near Shortcuts Grotto", LOST_WOOD_CHILD, [25.1, 100.9, -28.3]),
        site("deku-theater", "Lost Woods Deku Theater", LOST_WOOD_CHILD, [5.2, 100.2, -45.1]),
        site("scrubs-grotto", "Lost Woods Scrubs Grotto", LOST_WOOD_CHILD, [19.8, 100.9, -73.0]),
        site("wolfos-grotto", "Sacred Forest Meadow Wolfos Grotto", SACRED_FOREST_MEADOW_CHILD, [1.6, 100.8, 54.9]),
        site("fairy-grotto", "Sacred Forest Meadow Fairy Grotto", SACRED_FOREST_MEADOW_CHILD, [-1.8, 100.9, 0.6]),
        site("storms-grotto", "Sacred Forest Meadow Storms Grotto", SACRED_FOREST_MEADOW_CHILD, [0.6, 115.2, -82.8]),
        site("drawbridge-grotto", "Hyrule Field Drawbridge Grotto", HF, [43.3, 148.2, 27.6]),
        site("tektite-grotto", "Hyrule Field Tektite Grotto", HF, [-94.3, 146.4, 17.5]),
        site("fairy-grotto", "Hyrule Field Fairy Grotto", HF, [-13.6, 149.5, 165.8]),
        site("storms-grotto", "Hyrule Field Storms Grotto", HF, [165.4, 155.4, 36.3]),
        site("cow-grotto", "Hyrule Field Cow Grotto", HF, [-254.9, 141.0, 139.7]),
        site("near-lake-grotto", "Hyrule Field Near Lake Grotto", HF, [-157.7, 144.2, 335.2]),
        site("marsh-grotto", "Hyrule Field Marsh Grotto", HF, [35.7, 144.6, 343.4]),
        site("near-zora-river-grotto", "Hyrule Field Near Zora's River Grotto", HF, [177.3, 156.2, 193.6]),
        site("lake-hylia-grotto", "Hyrule Field Lake Hylia Grotto", HF, [-203.5, 137.7, 458.4]),
        site("skulltula-house-grotto", "Kakariko Skulltula House Grotto", KAKARIKO_VILLAGE_CHILD, [-21.1, 102.9, 63.5]),
        site("open-grotto", "Kakariko Open Grotto", KAKARIKO_VILLAGE_CHILD, [-25.4, 100.8, 14.7]),
        site("shield-grave", "Graveyard Shield Grave", GRAVEYARD_CHILD, [20.1, 103.8, 8.8]),
        site("heart-piece-grave", "Graveyard Heart Piece Grave", GRAVEYARD_CHILD, [20.0, 103.9, 20.8]),
        site("royal-familys-tomb", "Graveyard Royal Family's Tomb", GRAVEYARD_CHILD, [6.4, 102.3, 4.4]),
        site("dodongo-grotto", "Death Mountain Trail Dodongo Grotto", DEATH_MOUNTAIN_TRAIL_CHILD, [0.3, 121.0, -28.1]),
        site("cow-grotto", "Death Mountain Trail Cow Grotto", DEATH_MOUNTAIN_TRAIL_CHILD, [-11.0, 141.0, -8.2]),
        site("upper-grotto", "Death Mountain Crater Upper Grotto", DEATH_MOUNTAIN_CRATER_CHILD, [-14.7, 125.9, 52.8]),
        site("near-goron-city-grotto", "Death Mountain Crater Near Goron City Grotto", DEATH_MOUNTAIN_CRATER_CHILD, [-48.9, 118.1, 1.7]),
        site("grotto", "Goron City Grotto", GORON_CITY_CHILD, [-39.8, 113.5, 27.9]),
        site("open-grotto", "Zora's River Open Grotto", ZORA_RIVER_CHILD, [-18.1, 116.1, 16.2]),
        site("storms-grotto", "Zora's River Storms Grotto", ZORA_RIVER_CHILD, [-80.8, 100.0, -16.4]),
        site("fairy-grotto", "Zora's River Fairy Grotto", ZORA_RIVER_CHILD, [2.8, 115.1, -14.9]),
        site("storms-grotto", "Zora's Domain Storms Grotto", ZORA_DOMAIN_CHILD, [14.5, 101.1, -19.4]),
        site("octorok-grotto", "Gerudo Valley Octorok Grotto", GERUDO_VALLEY_CHILD, [13.8, 6.4, 35.1]),
        site("storms-grotto", "Gerudo Valley Storms Grotto", GERUDO_VALLEY_CHILD, [-47.9, 101.2, -29.7]),
        site("grotto", "Desert Colossus Grotto", DESERT_COLOSSUS_CHILD, [-115.7, 94.8, -24.0]),
    ]
};

/// Each way through a grotto: into grotto `i`'s room (its hole), and out
/// (its leaf).
pub fn ways() -> impl Iterator<Item = Role<usize>> {
    (0..GROTTOS.len()).flat_map(|i| [Role::Into(i), Role::OutOf(i)])
}

/// The area of `way`'s maps.
pub fn area_of(way: Role<usize>) -> AreaName {
    shared_area(GROTTOS[way.room()].map)
}

/// The name of `way`'s door once it is one, which is also the arrival
/// point beside it: the hole's beside the hole, the leaf's in the room.
pub fn name(way: Role<usize>) -> String {
    match way {
        Role::Into(i) => format!("Rando_Grotto_{i}_Out"),
        Role::OutOf(i) => format!("Rando_Grotto_{i}_In"),
    }
}

/// The name of the door `way` becomes, which the table's exit bears.
/// Not [`name`]: a map change starts its arrival from the actor bearing
/// the arrival point's name, and a grotto door's map change names no
/// starter ([`super::grotto_door`]), so none bears one.
pub fn door_name(way: Role<usize>) -> String {
    format!("{}_Door", name(way))
}

/// Which of a grotto's event actors `way` is.
fn end(way: Role<usize>) -> End {
    match way {
        Role::Into(_) => End::Hole,
        Role::OutOf(_) => End::Leaf,
    }
}

/// The first of the run of hashes `way`'s door and arrival take.
fn hash(way: Role<usize>) -> u64 {
    const BASE: u64 = 0x5a6f_6f74_7262_2000;
    BASE + way.room() as u64 * 16 + end(way) as u64 * 8
}

/// Where `way` leads with no map change, as `entrances` has it: a hole (or
/// leaf) to its own map's holes (or leaves), itself or another. `None` for
/// one that becomes a door. The exit it takes, and that exit's way.
pub fn within(
    table: &Table,
    entrances: &Entrances,
    way: Role<usize>,
) -> Result<Option<(usize, Role<usize>)>> {
    let exit = table.exit(table.grotto(way).context("a grotto not in the table")?);
    let target = table.index(entrances.target(&exit.id));
    let target = target.context("a target not in the table")?;
    Ok(match table.exit(target).kind {
        Kind::Grotto(to) if end(to) == end(way) && area_of(to) == area_of(way) => {
            Some((target, to))
        }
        _ => None,
    })
}

/// Moves each grotto in Banc `rel`'s static map, `root`, as `entrances`
/// has it. A hole (or leaf) taking another of its map's holes (or leaves)
/// links that one's anchors, and either way one staying in its map whose
/// target sets one of `flags` gets a mark where Link lands
/// ([`super::grotto_seen`]). Any other target makes it a door, which the
/// door rewrite then points. Whether `rel` holds any.
pub fn place(
    rel: &str,
    root: &mut Byml,
    table: &Table,
    entrances: &Entrances,
    flags: &[String],
) -> Result<bool> {
    let (node, _) = node_of(rel);
    let area = shared_area(&node);
    let here: Vec<usize> = (0..GROTTOS.len())
        .filter(|&i| is_static(rel) && area_of(Role::Into(i)) == area)
        .collect();
    if here.is_empty() {
        return Ok(false);
    }
    // Every anchor as the game placed it: a move reads the other grotto's.
    let vanilla = grottos(root)?;
    let found = |i: usize| at(&vanilla, GROTTOS[i].mouth).context(rel.to_owned());
    for way in here.iter().flat_map(|&i| [Role::Into(i), Role::OutOf(i)]) {
        let g = found(way.room())?;
        let Some((target, to)) = within(table, entrances, way)? else {
            let exit = table.exit(table.grotto(way).context("a grotto not in the table")?);
            let block = exit.block(exit.copy_in(&node));
            make_door(root, g, end(way), &exit.name, block, hash(way))?;
            continue;
        };
        let other = found(to.room())?;
        match way {
            _ if to == way => {}
            Role::Into(_) => drop_into(root, g, other)?,
            Role::OutOf(_) => lift_out(root, g, other)?,
        }
        let flag = reveal::flag_of(table, target);
        if flags.contains(&flag) {
            mark(root, g.event(end(way)), other, to, &flag)?;
        }
    }
    Ok(true)
}

/// Adds each grotto's two arrival points to Banc `rel`'s dynamic map,
/// `root`, where its static map in `romfs` places the grotto, as a map's
/// own arrival points stand. Whether `rel` holds any.
pub fn land_in(romfs: &Romfs, rel: &str, root: &mut Byml) -> Result<bool> {
    let area = shared_area(&node_of(rel).0);
    let here: Vec<usize> = (0..GROTTOS.len())
        .filter(|&i| is_dynamic(rel) && area_of(Role::Into(i)) == area)
        .collect();
    if here.is_empty() {
        return Ok(false);
    }
    let fixed = twin(rel);
    let vanilla = grottos(&load_banc(romfs, &fixed)?.root)?;
    for i in here {
        let g = at(&vanilla, GROTTOS[i].mouth).context(fixed.clone())?;
        for way in [Role::Into(i), Role::OutOf(i)] {
            land(root, g, end(way), &name(way), hash(way))?;
        }
    }
    Ok(true)
}

/// Adds each grotto's two arrival points to `root`, the arrival points by
/// map, under each of its area's maps, where its child map in `romfs`
/// places them.
pub fn arrivals(romfs: &Romfs, root: &mut Byml) -> Result<()> {
    let maps: Vec<MapName> = root.as_map()?.keys().map(|k| MapName::of(k)).collect();
    let mut done = Vec::new();
    for child in GROTTOS.iter().map(|s| s.map) {
        if done.contains(&child) {
            continue;
        }
        done.push(child);
        let here = shared_area(child);
        let doc = load_banc(romfs, &static_file(&here, child))?;
        let found = grottos(&doc.root)?;
        for way in ways().filter(|&w| area_of(w) == here) {
            let g = at(&found, GROTTOS[way.room()].mouth)?;
            let (spot, turn) = g.landing(end(way));
            for map in maps.iter().filter(|m| here == *folder(m)) {
                made::arrive(root, map, &name(way), triple(spot), triple(turn))?;
            }
        }
    }
    Ok(())
}

/// One grotto: its hole's event actor, its leaf's, and the anchors they
/// warp Link to.
#[derive(Clone, Debug, PartialEq)]
pub struct Grotto {
    /// The hole's event actor, at the mouth.
    pub entry: u64,
    /// The bean leaf's event actor, in the room.
    pub exit: u64,
    /// The bean leaf, which plays as Link lands and leaves.
    leaf: Option<u64>,
    /// Where the hole drops Link into the room, over its floor.
    into: Anchor,
    /// Where the leaf lifts Link out, over the hole.
    out: Anchor,
    /// Where he steps off to once out, beside the hole.
    out_go: Anchor,
    /// Where his horse waits.
    horse: Option<u64>,
    /// Where he stands again after a fall in the room: its floor, beside
    /// the leaf.
    restart: [f32; 3],
    /// The entry actor's place.
    pub mouth: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Anchor {
    hash: u64,
    at: [f32; 3],
    turn: [f32; 3],
}

/// How far from over the room the leaf's event actor stands, at most, in
/// m: 4.5 in Kokiri Forest's grotto, and grottos stand 20 m apart and more.
const ROOM: f32 = 12.0;

/// The event an `EventRequestActor` starts.
fn requests(actor: &Byml) -> Option<&str> {
    if str_field(actor, GYAML) != Some(actor::EVENT_REQUEST_ACTOR.get()) {
        return None;
    }
    str_field(actor.look(DYNAMIC)?, field::REQUEST_EVENT_NAME)
}

/// Every grotto in the static map `root`, in its actors' order.
pub fn grottos(root: &Byml) -> Result<Vec<Grotto>> {
    let all = actors(root)?;
    let by_hash: HashMap<u64, &Byml> = (all.iter())
        .filter_map(|a| Some((hash_of(a)?, a)))
        .collect();
    let named = |hashes: &[u64], name: &str| {
        hashes
            .iter()
            .copied()
            .find(|h| by_hash.get(h).and_then(|a| str_field(a, "Name")) == Some(name))
    };
    let anchor = |hashes: &[u64], name: &str| -> Result<Anchor> {
        let hash = named(hashes, name).with_context(|| format!("no {name}"))?;
        let a = by_hash[&hash];
        Ok(Anchor {
            hash,
            at: vec3(a, TRANSLATE).context("an anchor with no place")?,
            turn: vec3(a, ROTATE).unwrap_or_default(),
        })
    };
    let exits: Vec<&Byml> = (all.iter())
        .filter(|a| {
            let event = requests(a);
            event == Some(flow::HIDING_HOLE_EXIT_01.get())
                || event == Some(flow::HIDING_HOLE_EXIT_02.get())
        })
        .collect();
    let leaf = actor::OBJ_PLANT_MAGIC_BEAN_LEAF_A_02.get();
    let restarts: Vec<[f32; 3]> = (all.iter())
        .filter(|a| str_field(a, "Name") == Some(field::SWAP_RESTART_POS_ANCHOR.get()))
        .filter_map(|a| vec3(a, TRANSLATE))
        .collect();
    let mut out = Vec::new();
    for entry in all
        .iter()
        .filter(|a| requests(a) == Some(flow::HIDING_HOLE_ENTRY_01.get()))
    {
        let ins: Vec<u64> = linked(entry).collect();
        let into = anchor(&ins, field::HIDING_HOLE_HOLE_ENTRANCE.get())?;
        // The leaf's actor stands in the room under the hole. Not every
        // hole links the leaf.
        let near = |x: &&&Byml| vec3(x, TRANSLATE).map_or(f32::MAX, |at| flat(at, into.at));
        let exit = *(exits.iter().min_by(|a, b| near(a).total_cmp(&near(b))))
            .filter(|x| near(x) < ROOM)
            .with_context(|| format!("no leaf under the hole at {:?}", into.at))?;
        let outs: Vec<u64> = linked(exit).collect();
        let restart = (restarts.iter().copied())
            .min_by(|a, b| dist(*a, into.at).total_cmp(&dist(*b, into.at)))
            .filter(|at| dist(*at, into.at) < ROOM)
            .with_context(|| format!("no restart point under the hole at {:?}", into.at))?;
        out.push(Grotto {
            entry: hash_of(entry).context("a hole with no hash")?,
            exit: hash_of(exit).context("a leaf with no hash")?,
            leaf: (outs.iter().copied())
                .find(|h| by_hash.get(h).and_then(|a| str_field(a, GYAML)) == Some(leaf)),
            into,
            out: anchor(&outs, field::HIDING_HOLE_HOLE_EXIT.get())?,
            out_go: anchor(&outs, field::HIDING_HOLE_HOLE_EXIT_GO.get())?,
            horse: named(&outs, field::HIDING_HOLE_HOSE_MOVE_POS.get()),
            restart,
            mouth: vec3(entry, TRANSLATE).context("a hole with no place")?,
        });
    }
    Ok(out)
}

/// The actor `hash` names in `root`.
fn actor_mut(root: &mut Byml, hash: u64) -> Result<&mut Byml> {
    (actors_mut(root)?.iter_mut())
        .find(|a| hash_of(a) == Some(hash))
        .with_context(|| format!("no actor {hash}"))
}

/// Points `actor`'s links at each pair's second instead of its first.
fn relink(actor: &mut Byml, moves: &[(u64, u64)]) -> Result<()> {
    for link in links_mut(actor)? {
        let link = link.as_mut_map()?;
        let Some(dst) = link.get("Dst").and_then(|d| d.as_int::<u64>().ok()) else {
            continue;
        };
        if let Some(&(_, to)) = moves.iter().find(|(from, _)| *from == dst) {
            link.insert("Dst".into(), Byml::U64(to));
        }
    }
    Ok(())
}

/// Makes `hole`'s hole drop Link into `room`'s room, a grotto of the same
/// map.
fn drop_into(root: &mut Byml, hole: &Grotto, room: &Grotto) -> Result<()> {
    let mut ins = vec![(hole.into.hash, room.into.hash)];
    if let (Some(from), Some(to)) = (hole.leaf, room.leaf) {
        ins.push((from, to));
    }
    relink(actor_mut(root, hole.entry)?, &ins)
}

/// Makes `room`'s leaf lift Link out of `hole`'s hole, a grotto of the
/// same map.
fn lift_out(root: &mut Byml, room: &Grotto, hole: &Grotto) -> Result<()> {
    let mut outs = vec![
        (room.out.hash, hole.out.hash),
        (room.out_go.hash, hole.out_go.hash),
    ];
    if let (Some(from), Some(to)) = (room.horse, hole.horse) {
        outs.push((from, to));
    }
    relink(actor_mut(root, room.exit)?, &outs)
}

/// Which way out of a grotto a made way is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// The hole: down into a room.
    Hole,
    /// The leaf: up out of the room.
    Leaf,
}

impl Grotto {
    /// The event actor on `end`'s side.
    fn event(&self, end: End) -> u64 {
        match end {
            End::Hole => self.entry,
            End::Leaf => self.exit,
        }
    }

    /// Where Link lands on `end`'s side, arriving from another map, and
    /// the turn he lands with, away from what he came by: on the room's
    /// floor beside the leaf (over it, the leaf would lift him straight
    /// out), or beside the hole.
    pub fn landing(&self, end: End) -> ([f32; 3], [f32; 3]) {
        let (at, from) = match end {
            End::Leaf => (self.restart, self.into.at),
            End::Hole => (self.out_go.at, self.mouth),
        };
        let away = (at[0] - from[0]).atan2(at[2] - from[2]);
        (at, [0.0, away, 0.0])
    }
}

/// The pieces a grotto's door adds, by their place in its run of hashes.
#[derive(Clone, Copy)]
enum Piece {
    Go,
    Horse,
    Landing,
    Mark,
}

/// Adds `grotto`'s arrival point on its `end` side to `root`, named `name`,
/// its hash `hash`'s landing piece.
fn land(root: &mut Byml, grotto: &Grotto, end: End, name: &str, hash: u64) -> Result<()> {
    let (at, turn) = grotto.landing(end);
    let named = vec![("Name", Byml::from(name))];
    let start = placement(
        actor::START_POS.get(),
        hash + Piece::Landing as u64,
        triple(at),
        triple(turn),
        named,
    );
    actor_list(root)?.context("no Actors")?.push(start);
    Ok(())
}

/// A link from the event actor `own` to the placement `dst`. An event finds
/// an anchor by name only among those its actor links.
fn refer(own: u64, dst: u64) -> Byml {
    let reference = field::REFERENCE.get();
    Byml::from_iter([
        ("Dst", Byml::U64(dst)),
        (GYAML, reference.into()),
        ("Name", reference.into()),
        ("Src", Byml::U64(own)),
    ])
}

/// The links of `actor`, an event actor.
fn links_mut(actor: &mut Byml) -> Result<&mut Vec<Byml>> {
    let links = (actor.as_mut_map()?.get_mut("Links")).context("an event actor with no links")?;
    Ok(links.as_mut_array()?)
}

/// Adds an anchor named `name` to `root` where `to`, a way through `grotto`,
/// warps Link with no map change, for the event actor `own` that does.
fn mark(root: &mut Byml, own: u64, grotto: &Grotto, to: Role<usize>, name: &str) -> Result<()> {
    let hash = hash(to) + Piece::Mark as u64;
    links_mut(actor_mut(root, own)?)?.push(refer(own, hash));
    let spot = match end(to) {
        End::Hole => grotto.into,
        End::Leaf => grotto.out,
    };
    let anchor = placement(
        actor::DESTINATION_ANCHOR.get(),
        hash,
        triple(spot.at),
        triple(spot.turn),
        vec![("Name", Byml::from(name))],
    );
    actor_list(root)?.context("no Actors")?.push(anchor);
    Ok(())
}

/// Turns `grotto`'s `end` event actor in `root` into a door leading as
/// `block` says, named `name`, its hashes a run from `hash`. Its pose,
/// hash and links stay, so the hole's or leaf's logic still starts it.
fn make_door(
    root: &mut Byml,
    grotto: &Grotto,
    end: End,
    name: &str,
    block: &Block,
    hash: u64,
) -> Result<()> {
    let (_, turn) = grotto.landing(end);
    let own = grotto.event(end);
    let pieces = [Piece::Go, Piece::Horse].map(|p| refer(own, hash + p as u64));
    links_mut(actor_mut(root, own)?)?.extend(pieces);
    let door = actor_mut(root, own)?.as_mut_map()?;
    door.insert(GYAML.into(), DOOR_ACTOR.get().into());
    door.insert("Name".into(), name.into());
    let mut dynamic: Vec<(&str, Byml)> = (super::BLOCK.iter().map(|k| k.get()))
        .zip(block.clone())
        .filter_map(|(k, v)| Some((k, v?)))
        .collect();
    dynamic.push((
        field::FIRST_EVENT_NAME.get(),
        super::grotto_door::EVENT.into(),
    ));
    door.insert(DYNAMIC.into(), Byml::from_iter(dynamic));
    let mouth = grotto.mouth;
    let anchor = actor::DESTINATION_ANCHOR.get();
    let named = |n: &str| vec![("Name", Byml::from(n))];
    let placed = [
        placement(
            anchor,
            hash + Piece::Go as u64,
            triple(mouth),
            triple(turn),
            named(field::FIELD_DUNGEON_ENTRANCE_GO.get()),
        ),
        placement(
            anchor,
            hash + Piece::Horse as u64,
            triple(grotto.out_go.at),
            triple(turn),
            named(field::HORSE_POS.get()),
        ),
    ];
    actor_list(root)?.context("no Actors")?.extend(placed);
    Ok(())
}

/// The grotto of `grottos` nearest `mouth`, within 3 m.
pub fn at(grottos: &[Grotto], mouth: [f32; 3]) -> Result<&Grotto> {
    let near =
        (grottos.iter()).min_by(|a, b| dist(a.mouth, mouth).total_cmp(&dist(b.mouth, mouth)));
    let g = near.context("no grotto")?;
    ensure!(dist(g.mouth, mouth) < 3.0, "no grotto at {mouth:?}");
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::Shuffle;
    use crate::known::{Name, area, map};
    use crate::rng::Rng;

    fn kakariko() -> String {
        static_file(area::KAKARIKO_VILLAGE, map::KAKARIKO_VILLAGE_CHILD)
    }

    #[test]
    fn each_map_with_holes_pairs_every_hole_with_its_leaf() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let doc = load_banc(&romfs, &kakariko()).unwrap();
        let found = grottos(&doc.root).unwrap();
        assert_eq!(found.len(), 2, "{found:?}");
        for g in &found {
            // The room lies under its hole.
            assert!(g.into.at[1] < g.mouth[1] - 5.0, "{g:?}");
            assert!(g.out.at[1] > g.into.at[1], "{g:?}");
            // Its restart point is on the room's floor, off the leaf.
            assert!(g.restart[1] < g.into.at[1], "{g:?}");
            assert!(flat(g.restart, g.into.at) > 1.0, "{g:?}");
        }
    }

    #[test]
    fn every_hole_in_the_game_pairs_with_its_leaf() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (mut holes, mut paired) = (0, 0);
        for file in crate::checks::banc_files(&romfs).unwrap() {
            if !is_static(&file) {
                continue;
            }
            let doc = load_banc(&romfs, &file).unwrap();
            let entry = flow::HIDING_HOLE_ENTRY_01.get();
            let all = actors(&doc.root).unwrap();
            holes += all.iter().filter(|a| requests(a) == Some(entry)).count();
            paired += grottos(&doc.root).unwrap().len();
        }
        assert_eq!(paired, holes);
        assert!(holes > 60, "{holes}");
    }

    #[test]
    fn a_swapped_hole_drops_into_the_other_room_and_its_leaf_lifts_out_of_the_hole() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = load_banc(&romfs, &kakariko()).unwrap();
        let found = grottos(&doc.root).unwrap();
        let (a, b) = (&found[0], &found[1]);
        drop_into(&mut doc.root, a, b).unwrap();
        lift_out(&mut doc.root, b, a).unwrap();
        let all = actors(&doc.root).unwrap();
        let from = |hash| -> Vec<u64> {
            linked(all.iter().find(|a| hash_of(a) == Some(hash)).unwrap()).collect()
        };
        assert!(from(a.entry).contains(&b.into.hash));
        assert!(!from(a.entry).contains(&a.into.hash));
        let out = from(b.exit);
        assert!(out.contains(&a.out.hash) && out.contains(&a.out_go.hash));
        // The other way stays.
        assert!(from(b.entry).contains(&b.into.hash));
        assert!(from(a.exit).contains(&a.out.hash));
    }

    #[test]
    fn each_grotto_stands_in_every_map_of_its_folder_beside_a_dynamic_one_and_no_other_shares_its_place()
     {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut seen = vec![0; GROTTOS.len()];
        for file in crate::checks::banc_files(&romfs).unwrap() {
            let (node, _) = node_of(&file);
            if !is_static(&file) {
                continue;
            }
            let doc = load_banc(&romfs, &file).unwrap();
            let landed = twin(&file);
            let found = grottos(&doc.root).unwrap();
            for (i, site) in GROTTOS.iter().enumerate() {
                if shared_area(site.map) == shared_area(&node) {
                    at(&found, site.mouth).unwrap_or_else(|e| panic!("{} {file}: {e}", site.id));
                    // Its arrival points stand in the dynamic map.
                    load_banc(&romfs, &landed).unwrap_or_else(|e| panic!("{landed}: {e}"));
                    seen[i] += 1;
                }
            }
        }
        // A child map and an adult one at least.
        assert!(seen.iter().all(|&n| n >= 2), "{seen:?}");
        let mut ids: Vec<_> = (GROTTOS.iter())
            .map(|s| (shared_area(s.map), s.id))
            .collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), GROTTOS.len());
    }

    /// Kakariko's grottos once its open grotto's hole drops into the other
    /// one's room and that room's leaf leads to Zora's River's open grotto.
    #[test]
    fn a_pinned_hole_relinks_in_its_own_map_and_a_leaf_into_another_becomes_a_door() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let shuffle = Shuffle {
            grottos: true,
            decoupled: true,
            ..Default::default()
        };
        let pins = [
            "kakariko-village>open-grotto=kakariko-village>skulltula-house-grotto",
            "skulltula-house-grotto>kakariko-village=open-grotto>zora-river",
        ]
        .map(String::from);
        let e = Entrances::roll(&table, shuffle, &pins, &mut Rng::new(0)).unwrap();
        let file = kakariko();
        let mut doc = load_banc(&romfs, &file).unwrap();
        let vanilla = grottos(&doc.root).unwrap();
        let [open, house] = [17, 16].map(|i| at(&vanilla, GROTTOS[i].mouth).unwrap().clone());
        assert!(place(&file, &mut doc.root, &table, &e, &[]).unwrap());
        crate::entrances::rewrite(&file, &mut doc.root, &e, &table).unwrap();
        let all = actors(&doc.root).unwrap();
        let actor = |hash| all.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
        assert!(linked(actor(open.entry)).any(|h| h == house.into.hash));
        // The house grotto's leaf is a door to Zora's River, beside its
        // open grotto's hole.
        let leaf = actor(house.exit);
        assert_eq!(str_field(leaf, GYAML), Some(DOOR_ACTOR.get()));
        let door = door_name(Role::OutOf(16));
        assert_eq!(str_field(leaf, "Name"), Some(door.as_str()));
        let dynamic = leaf.as_map().unwrap().get(DYNAMIC).unwrap();
        let to = |key: &Name| str_field(dynamic, key).map(str::to_owned);
        assert_eq!(
            to(field::NEXT_BANC_PARAM_NAME_CHILD).as_deref(),
            Some(map::ZORA_RIVER_CHILD.get())
        );
        assert_eq!(to(field::NEXT_START_POS_NAME), Some(name(Role::Into(26))));
        // No arrival point in the static map: each grotto's two stand in
        // the dynamic one.
        let starts = |all: &[Byml]| {
            (all.iter())
                .filter(|a| str_field(a, GYAML) == Some(actor::START_POS.get()))
                .filter(|a| str_field(a, "Name").is_some_and(|n| n.starts_with("Rando_Grotto")))
                .count()
        };
        assert_eq!(starts(all), 0);
        // The door's map change names no starter, and no actor bears an
        // arrival's name.
        assert_eq!(
            to(field::FIRST_EVENT_NAME).as_deref(),
            Some(crate::entrances::grotto_door::EVENT)
        );
        for i in [17, 16] {
            for way in [Role::Into(i), Role::OutOf(i)] {
                assert!(
                    !all.iter()
                        .any(|a| str_field(a, "Name") == Some(name(way).as_str()))
                );
            }
        }
        let file = twin(&file);
        let mut doc = load_banc(&romfs, &file).unwrap();
        assert!(land_in(&romfs, &file, &mut doc.root).unwrap());
        let landed = actors(&doc.root).unwrap();
        assert_eq!(starts(landed), 2 * 2);
        // The room's arrival stands off the leaf, which would lift Link
        // straight back out.
        let spot = (landed.iter())
            .find(|a| str_field(a, "Name") == Some(name(Role::OutOf(16)).as_str()))
            .unwrap();
        assert!(flat(vec3(spot, TRANSLATE).unwrap(), house.into.at) > 1.0);
    }
}
