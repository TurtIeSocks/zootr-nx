//! `zootr probe pushables`: every block, statue and grave Link pushes or
//! pulls in a derived dungeon, with the answer anchors it moves to, beside
//! its room's links and checks (blocks and webs spec, revision 1).

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use crate::checks::{GYAML, actors, banc_files, hash_of, load_banc, room_of, str_field, vec3, xyz};
use crate::derive::rooms::Scope;
use crate::dungeon::Dungeon;
use crate::known::{Name, actor, field};
use crate::rules::Book;
use crate::rules::rooms::{folder, place_of};
use crate::warp::map_of;

/// The pack file every actor Link grabs to push or pull carries.
const GRAB_MOVE: &str = "GrabMoveActorParam";
/// A body to hold: a manager that shares the grab parameters has none.
const MODEL: &str = "Component/ModelInfo/";
/// The parameter table every enemy shares: a live Armos grabs like its
/// statue, but fights. (A hit sensor is no mark: the Fire Temple's
/// fire-lifted block takes hits too.)
const ENEMY: &Name = field::ENEMY_COMMON;

/// Pushables by the room their placement names, `None` for none.
type ByRoom = BTreeMap<Option<u32>, Vec<Pushable>>;

/// One pushable placement: its actor, hash, spot, and the anchors it
/// links to, each a hash and a spot.
#[derive(Debug)]
struct Pushable {
    actor: String,
    hash: u64,
    at: [f32; 3],
    anchors: Vec<(u64, [f32; 3])>,
}

/// Tab-separated rows for each derived dungeon (or the one `only` names, by
/// id), room by room: `push` rows (actor, hash, spot, anchors as
/// `hash@x,y,z`, and what its room's confirmed file records: `moved`,
/// `in-the-way` or `-`), then that room's `link` (to, via, needs), `check`
/// (hash, name, needs) and `flag` (hash, name, needs) rows. A pushable naming no room goes under
/// `-`.
pub fn pushables(romfs: &Romfs, only: Option<&str>) -> Result<()> {
    let book = Book::load()?;
    let files = banc_files(romfs)?;
    let mut grabbed: HashMap<String, bool> = HashMap::new();
    for &dungeon in (Dungeon::ALL.iter()).filter(|d| only.is_none_or(|id| d.word() == id)) {
        let dir = folder(dungeon.name().get());
        if !place_of(&book.places, dungeon.name().get()).is_some_and(|p| p.derived) {
            continue;
        }
        for (room, pushed) in &in_dungeon(romfs, &files, dungeon, &mut grabbed)? {
            let r = room.map_or("-".into(), |r| r.to_string());
            let file = (book.rooms.iter())
                .find(|f| f.folder == dir && Some(f.file.room) == *room)
                .map(|f| &f.file);
            for p in pushed {
                let anchors: Vec<String> = (p.anchors.iter())
                    .map(|(h, at)| format!("{h}@{}", xyz(*at)))
                    .collect();
                let anchors = if anchors.is_empty() {
                    "-".into()
                } else {
                    anchors.join(" ")
                };
                let entry = (file.iter().flat_map(|f| &f.pushable)).find(|e| e.hash == p.hash);
                let recorded = match entry.map(|e| e.moved) {
                    Some(true) => "moved",
                    Some(false) => "in-the-way",
                    None => "-",
                };
                println!(
                    "push\t{dir}\t{r}\t{}\t{}\t{}\t{anchors}\t{recorded}",
                    p.actor,
                    p.hash,
                    xyz(p.at)
                );
            }
            for l in file.map(|f| f.link.as_slice()).unwrap_or_default() {
                let via = l.via.word();
                println!("link\t{dir}\t{r}\t{}\t{via}\t{}", l.to, l.needs);
            }
            for c in file.map(|f| f.check.as_slice()).unwrap_or_default() {
                println!("check\t{dir}\t{r}\t{}\t{}\t{}", c.hash, c.name, c.needs);
            }
            for f in file.map(|f| f.flag.as_slice()).unwrap_or_default() {
                println!(
                    "flag\t{dir}\t{r}\t{:#010x}\t{}\t{}",
                    f.hash, f.name, f.needs
                );
            }
        }
    }
    Ok(())
}

/// The pushables placed in `dungeon`'s maps, by room, each once.
fn in_dungeon(
    romfs: &Romfs,
    files: &[String],
    dungeon: Dungeon,
    grabbed: &mut HashMap<String, bool>,
) -> Result<ByRoom> {
    let mut by_room = ByRoom::new();
    for (map, _) in &Scope::dungeon(romfs, dungeon)?.maps {
        for (room, p) in in_map(romfs, files, map, grabbed)? {
            if !(by_room.values().flatten()).any(|q| q.hash == p.hash) {
                by_room.entry(room).or_default().push(p);
            }
        }
    }
    Ok(by_room)
}

/// The pushables placed in `map`, each with the room it names. `grabbed`
/// caches, per actor, whether Link grabs it.
fn in_map(
    romfs: &Romfs,
    files: &[String],
    map: &str,
    grabbed: &mut HashMap<String, bool>,
) -> Result<Vec<(Option<u32>, Pushable)>> {
    let mut docs = vec![];
    for rel in files.iter().filter(|rel| map_of(rel) == map) {
        docs.push(load_banc(romfs, rel).with_context(|| rel.clone())?);
    }
    let mut all: Vec<&Byml> = vec![];
    for doc in &docs {
        all.extend(actors(&doc.root)?);
    }
    let anchors: HashMap<u64, [f32; 3]> = (all.iter())
        .filter(|a| str_field(a, GYAML) == Some(actor::OBJ_GIMMICK_ANSWER_POS_ANCHOR.get()))
        .filter_map(|a| Some((hash_of(a)?, vec3(a, "Translate")?)))
        .collect();
    let mut out = vec![];
    for a in all {
        let (Some(name), Some(hash)) = (str_field(a, GYAML), hash_of(a)) else {
            continue;
        };
        if !grabbed.contains_key(name) {
            grabbed.insert(name.to_owned(), grabs(romfs, name)?);
        }
        if !grabbed[name] {
            continue;
        }
        let links = (a.as_map()?.get("Links").map(Byml::as_array)).transpose()?;
        let dst = |l: &Byml| l.as_map().ok()?.get("Dst")?.as_int::<u64>().ok();
        let anchors = (links.unwrap_or_default().iter())
            .filter_map(dst)
            .filter_map(|h| Some((h, *anchors.get(&h)?)))
            .collect();
        let at = vec3(a, "Translate").unwrap_or_default();
        let actor = name.to_owned();
        out.push((
            room_of(a),
            Pushable {
                actor,
                hash,
                at,
                anchors,
            },
        ));
    }
    Ok(out)
}

/// Whether Link grabs `gyaml` to push or pull it: its pack carries
/// [`GRAB_MOVE`] and a [`MODEL`], and not the [`ENEMY`] table.
fn grabs(romfs: &Romfs, gyaml: &str) -> Result<bool> {
    if !romfs.root().join(ounce_romfs::pack_file(gyaml)).exists() {
        return Ok(false);
    }
    let pack = ounce_romfs::ActorPack::load(romfs, gyaml)?;
    let has = |part: &str| pack.files().iter().any(|f| f.contains(part));
    let enemy = format!("GameParameterTable/{}.", ENEMY.get());
    Ok(has(GRAB_MOVE) && has(MODEL) && !has(&enemy))
}

#[cfg(test)]
mod tests {
    use oot_api::Placement;

    use super::*;

    fn pushed(romfs: &Romfs, dungeon: Dungeon) -> ByRoom {
        let files = banc_files(romfs).unwrap();
        in_dungeon(romfs, &files, dungeon, &mut HashMap::new()).unwrap()
    }

    /// The Deku Tree's two blocks, each in its room with its one anchor:
    /// the basement's sits in the water below its ledge.
    #[test]
    fn the_deku_trees_blocks_and_their_anchors() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rooms = pushed(&romfs, Dungeon::DekuTree);
        let blocks: Vec<(Option<u32>, u64, Vec<u64>)> = (rooms.iter())
            .flat_map(|(r, ps)| {
                let anchors = |p: &Pushable| p.anchors.iter().map(|a| a.0).collect();
                ps.iter().map(move |p| (*r, p.hash, anchors(p)))
            })
            .collect();
        assert_eq!(
            blocks,
            [
                (
                    Some(4),
                    Placement::DekuTreeBasementBlock.hash(),
                    vec![Placement::DekuTreeBasementBlockSpot.hash()]
                ),
                (
                    Some(7),
                    Placement::DekuTreeTorchRoomBlock.hash(),
                    vec![Placement::DekuTreeTorchRoomBlockSpot.hash()]
                ),
            ]
        );
        let ledge = &rooms[&Some(4)][0];
        assert!(ledge.anchors[0].1[1] < ledge.at[1] - 2.0, "{ledge:?}");
    }

    /// A live Armos grabs like its statue but fights, and the Forest
    /// Temple's puzzle manager shares the blocks' grab with no body: the
    /// data leaves both out and keeps the statues and blocks.
    #[test]
    fn enemies_and_managers_are_no_pushables() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let fire = pushed(&romfs, Dungeon::FireTemple);
        let lifted = fire
            .values()
            .flatten()
            .any(|p| p.hash == Placement::FireTempleFireJetBlock);
        assert!(lifted, "the block the fire jet lifts: {fire:?}");
        for d in [
            Dungeon::DodongosCavern,
            Dungeon::ForestTemple,
            Dungeon::SpiritTemple,
        ] {
            let rooms = pushed(&romfs, d);
            let actors: Vec<&str> = (rooms.values().flatten())
                .map(|p| p.actor.as_str())
                .collect();
            assert!(!actors.is_empty(), "{d}");
            let fights_or_manages = |a: &&str| a.starts_with("Enemy") || a.ends_with("Manager");
            assert!(!actors.iter().any(fights_or_manages), "{d}: {actors:?}");
        }
    }
}
