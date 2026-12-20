//! Grottos (total entrance spec, stage 5): a grotto's room lies under its
//! hole, in its own map. The hole's event warps Link to the hole entrance
//! anchor among those its actor links, and the bean leaf's event to the
//! linked hole exit anchor, both found by name. So a hole leads into
//! another grotto of its map by linking that one's anchors. Into another
//! map, the hole's event actor turns into a loading zone's door in place:
//! the hole's own logic still starts it.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::Byml;

use super::made;
use super::{Block, DOOR_ACTOR};
use crate::checks::{
    DYNAMIC, GYAML, actors, actors_mut, flat, hash_of, placement, str_field, triple, vec3,
};
use crate::known::{actor, field, scene};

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

/// The actors `actor` links to.
fn links(actor: &Byml) -> Vec<u64> {
    let Some(Ok(links)) = actor
        .as_map()
        .ok()
        .and_then(|m| m.get("Links"))
        .map(Byml::as_array)
    else {
        return Vec::new();
    };
    (links.iter())
        .filter_map(|l| l.as_map().ok()?.get("Dst")?.as_int::<u64>().ok())
        .collect()
}

/// The event an `EventRequestActor` starts.
fn requests(actor: &Byml) -> Option<&str> {
    if str_field(actor, GYAML) != Some(actor::EVENT_REQUEST_ACTOR.get()) {
        return None;
    }
    str_field(
        actor.as_map().ok()?.get(DYNAMIC)?,
        field::REQUEST_EVENT_NAME,
    )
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
            at: vec3(a, "Translate").context("an anchor with no place")?,
            turn: vec3(a, "Rotate").unwrap_or_default(),
        })
    };
    let exits: Vec<&Byml> = (all.iter())
        .filter(|a| {
            let event = requests(a);
            event == Some(scene::HIDING_HOLE_EXIT_01.get())
                || event == Some(scene::HIDING_HOLE_EXIT_02.get())
        })
        .collect();
    let leaf = actor::OBJ_PLANT_MAGIC_BEAN_LEAF_A_02.get();
    let mut out = Vec::new();
    for entry in all
        .iter()
        .filter(|a| requests(a) == Some(scene::HIDING_HOLE_ENTRY_01.get()))
    {
        let ins = links(entry);
        let into = anchor(&ins, field::HIDING_HOLE_HOLE_ENTRANCE.get())?;
        // The leaf's actor stands in the room under the hole. Not every
        // hole links the leaf.
        let near = |x: &&&Byml| vec3(x, "Translate").map_or(f32::MAX, |at| flat(at, into.at));
        let exit = *(exits.iter().min_by(|a, b| near(a).total_cmp(&near(b))))
            .filter(|x| near(x) < ROOM)
            .with_context(|| format!("no leaf under the hole at {:?}", into.at))?;
        let outs = links(exit);
        out.push(Grotto {
            entry: hash_of(entry).context("a hole with no hash")?,
            exit: hash_of(exit).context("a leaf with no hash")?,
            leaf: (outs.iter().copied())
                .find(|h| by_hash.get(h).and_then(|a| str_field(a, GYAML)) == Some(leaf)),
            into,
            out: anchor(&outs, field::HIDING_HOLE_HOLE_EXIT.get())?,
            out_go: anchor(&outs, field::HIDING_HOLE_HOLE_EXIT_GO.get())?,
            horse: named(&outs, field::HIDING_HOLE_HOSE_MOVE_POS.get()),
            mouth: vec3(entry, "Translate").context("a hole with no place")?,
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
    let links = (actor.as_mut_map()?.get_mut("Links")).context("an event actor with no links")?;
    for link in links.as_mut_array()? {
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
/// map, and `room`'s leaf lift him out of `hole`'s hole.
pub fn swap(root: &mut Byml, hole: &Grotto, room: &Grotto) -> Result<()> {
    let mut ins = vec![(hole.into.hash, room.into.hash)];
    if let (Some(from), Some(to)) = (hole.leaf, room.leaf) {
        ins.push((from, to));
    }
    relink(actor_mut(root, hole.entry)?, &ins)?;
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
    /// Where Link lands on `end`'s side, arriving from another map, and
    /// the turn he lands with: dropping in over the room's floor, or
    /// beside the hole, turned away from it.
    pub fn landing(&self, end: End) -> ([f32; 3], [f32; 3]) {
        match end {
            End::Leaf => (self.into.at, self.into.turn),
            End::Hole => {
                let [x, _, z] = self.mouth;
                let at = self.out_go.at;
                (
                    [at[0], at[1], at[2]],
                    [0.0, (at[0] - x).atan2(at[2] - z), 0.0],
                )
            }
        }
    }
}

/// The pieces a grotto's door adds, by their place in its run of hashes.
#[derive(Clone, Copy)]
enum Piece {
    Go,
    Horse,
    Landing,
}

/// Turns `grotto`'s `end` event actor in `root` into a door leading as
/// `block` says, named `name`, its hashes a run from `hash`. Its pose,
/// hash and links stay, so the hole's or leaf's logic still starts it.
/// Adds the arrival point of that name on its side.
pub fn make_door(
    root: &mut Byml,
    grotto: &Grotto,
    end: End,
    name: &str,
    block: &Block,
    hash: u64,
) -> Result<()> {
    let (at, turn) = grotto.landing(end);
    let own = match end {
        End::Hole => grotto.entry,
        End::Leaf => grotto.exit,
    };
    let door = actor_mut(root, own)?.as_mut_map()?;
    door.insert(GYAML.into(), DOOR_ACTOR.get().into());
    door.insert("Name".into(), name.into());
    let mut dynamic: Vec<(&str, Byml)> = (super::BLOCK.iter().map(|k| k.get()))
        .zip(block.clone())
        .filter_map(|(k, v)| Some((k, v?)))
        .collect();
    dynamic.push((
        field::FIRST_EVENT_NAME.get(),
        scene::SY_BANC_CHANGE_GO.get().into(),
    ));
    door.insert(DYNAMIC.into(), Byml::from_iter(dynamic));
    let reference = field::REFERENCE.get();
    let link = |to: Piece| {
        Byml::from_iter([
            ("Dst", Byml::U64(hash + to as u64)),
            (GYAML, reference.into()),
            ("Name", reference.into()),
            ("Src", Byml::U64(own)),
        ])
    };
    let links = (door.get_mut("Links")).context("an event actor with no links")?;
    links
        .as_mut_array()?
        .extend([link(Piece::Go), link(Piece::Horse)]);
    let mouth = grotto.mouth;
    let anchor = field::DESTINATION_ANCHOR.get();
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
        placement(
            actor::START_POS.get(),
            hash + Piece::Landing as u64,
            triple(at),
            triple(turn),
            named(name),
        ),
    ];
    let list = root.as_mut_map()?.get_mut("Actors").context("no Actors")?;
    list.as_mut_array()?.extend(placed);
    Ok(())
}

/// Adds `grotto`'s `end` arrival point, named `name`, to `map`'s in the
/// arrival points by map.
pub fn arrival(root: &mut Byml, map: &str, grotto: &Grotto, end: End, name: &str) -> Result<()> {
    let (at, turn) = grotto.landing(end);
    made::arrive(root, map, name, triple(at), triple(turn))
}

/// The grotto of `grottos` nearest `mouth`, within 3 m.
pub fn at(grottos: &[Grotto], mouth: [f32; 3]) -> Result<&Grotto> {
    let near = (grottos.iter()).min_by(|a, b| {
        crate::checks::dist(a.mouth, mouth).total_cmp(&crate::checks::dist(b.mouth, mouth))
    });
    let g = near.context("no grotto")?;
    ensure!(
        crate::checks::dist(g.mouth, mouth) < 3.0,
        "no grotto at {mouth:?}"
    );
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::load_banc;
    use crate::known::map;

    fn kakariko() -> String {
        let child = map::KAKARIKO_VILLAGE_CHILD;
        format!("Banc/KakarikoVillage/{child}_Static.bcett.byml.zs")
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
        }
    }

    #[test]
    fn every_hole_in_the_game_pairs_with_its_leaf() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (mut holes, mut paired) = (0, 0);
        for file in crate::checks::banc_files(&romfs).unwrap() {
            if !file.contains("_Static") {
                continue;
            }
            let doc = load_banc(&romfs, &file).unwrap();
            let entry = scene::HIDING_HOLE_ENTRY_01.get();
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
        swap(&mut doc.root, a, b).unwrap();
        let all = actors(&doc.root).unwrap();
        let linked = |hash| links(all.iter().find(|a| hash_of(a) == Some(hash)).unwrap());
        assert!(linked(a.entry).contains(&b.into.hash));
        assert!(!linked(a.entry).contains(&a.into.hash));
        let out = linked(b.exit);
        assert!(out.contains(&a.out.hash) && out.contains(&a.out_go.hash));
        // The other way stays.
        assert!(linked(b.entry).contains(&b.into.hash));
        assert!(linked(a.exit).contains(&a.out.hash));
    }
}
