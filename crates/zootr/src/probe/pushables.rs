//! `zootr probe pushables`: every block, statue and grave Link pushes or
//! pulls in a LIVE dungeon, with the answer anchors it moves to, beside
//! its room's links and checks (blocks and webs spec, revision 1).

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use ounce_formats::{Byml, Romfs};

use crate::checks::{GYAML, actors, banc_files, hash_of, load_banc, room_of, str_field, vec3, xyz};
use crate::derive::rooms::Scope;
use crate::entrances::DUNGEONS;
use crate::known::actor;
use crate::rules::Book;
use crate::rules::rooms::{LIVE, folder};
use crate::warp::map_of;

/// The pack file every actor Link grabs to push or pull carries.
const GRAB_MOVE: &str = "GrabMoveActorParam";

/// One pushable placement: its actor, hash, spot, and the anchors it
/// links to, each a hash and a spot.
struct Pushable {
    actor: String,
    hash: u64,
    at: [f32; 3],
    anchors: Vec<(u64, [f32; 3])>,
}

/// Tab-separated rows for each LIVE dungeon (or the one `only` names, by
/// id), room by room: `push` rows (actor, hash, spot, anchors as
/// `hash@x,y,z`), then that room's `link` (to, via, needs) and `check`
/// (hash, name, needs) rows. A pushable naming no room goes under `-`.
pub fn pushables(romfs: &Romfs, only: Option<&str>) -> Result<()> {
    let book = Book::load()?;
    let files = banc_files(romfs)?;
    let mut grabbed: HashMap<String, bool> = HashMap::new();
    for dungeon in DUNGEONS.iter().filter(|d| only.is_none_or(|id| d.id == id)) {
        let dir = folder(dungeon.node.get());
        if !LIVE.contains(&dir.as_str()) {
            continue;
        }
        let scope = Scope::dungeon(romfs, dungeon)?;
        let mut by_room: BTreeMap<Option<u32>, Vec<Pushable>> = BTreeMap::new();
        for (map, _) in &scope.maps {
            let placed = in_map(romfs, &files, map, &mut grabbed)?;
            for (room, p) in placed {
                if !(by_room.values().flatten()).any(|q| q.hash == p.hash) {
                    by_room.entry(room).or_default().push(p);
                }
            }
        }
        for (room, pushed) in &by_room {
            let r = room.map_or("-".into(), |r| r.to_string());
            for p in pushed {
                let anchors: Vec<String> = (p.anchors.iter())
                    .map(|(h, at)| format!("{h}@{}", xyz(*at)))
                    .collect();
                let anchors = if anchors.is_empty() {
                    "-".into()
                } else {
                    anchors.join(" ")
                };
                println!(
                    "push\t{dir}\t{r}\t{}\t{}\t{}\t{anchors}",
                    p.actor,
                    p.hash,
                    xyz(p.at)
                );
            }
            let file = (book.rooms.iter())
                .find(|f| f.folder == dir && Some(f.file.room) == *room)
                .map(|f| &f.file);
            for l in file.map(|f| f.link.as_slice()).unwrap_or_default() {
                let via = l.via.word();
                println!("link\t{dir}\t{r}\t{}\t{via}\t{}", l.to, l.needs);
            }
            for c in file.map(|f| f.check.as_slice()).unwrap_or_default() {
                println!("check\t{dir}\t{r}\t{}\t{}\t{}", c.hash, c.name, c.needs);
            }
        }
    }
    Ok(())
}

/// The pushables placed in `map`, each with the room it names. `grabbed`
/// caches, per actor, whether its pack carries [`GRAB_MOVE`].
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

/// Whether `gyaml`'s pack carries [`GRAB_MOVE`]: Link grabs it to push
/// or pull.
fn grabs(romfs: &Romfs, gyaml: &str) -> Result<bool> {
    if !romfs.root().join(ounce_formats::pack_file(gyaml)).exists() {
        return Ok(false);
    }
    let pack = ounce_formats::ActorPack::load(romfs, gyaml)?;
    Ok(pack.files().iter().any(|f| f.contains(GRAB_MOVE)))
}
