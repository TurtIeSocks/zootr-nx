//! The map's Rooms layer (map rooms layer spec): a map's rooms and parts
//! outlined, the links between them, and the edits its cards write to the
//! checkout's logic files.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use serde::de::IntoDeserializer;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::rules::rooms::edit::{self, CheckEdit, LinkAt};
use zootr::rules::rooms::{Key, Room, Via, part_of, room_part};
use zootr::rules::waterfall::{LinkLine, links_of};
use zootr_live::map::outlines::{RoomOutlines, outlines};
use zootr_live::nav::bounds::rooms_on;

use super::{DevLogics, checkout};
use crate::map::Maps;
use crate::{Res, blocking, romfs};

/// One part of a room on a map, as the layer's card shows it.
#[derive(Serialize, Type)]
pub(crate) struct DevRoom {
    room: u32,
    /// Its key, `a` for the room's main part.
    part: String,
    /// Its leaf's folder under the data root, which its edits write in.
    leaf: String,
    /// The room's name: a dungeon room's, or its map's.
    name: String,
    /// The part's own name in words, where one of yours gives it.
    part_name: Option<String>,
    /// Its checks, by hash.
    checks: Vec<String>,
    /// What its key rules need, each with the age it holds at, if one.
    keys: Vec<String>,
    /// Its place's derived files drive logic.
    live: bool,
}

/// A map's parts and every room link between them.
#[derive(Serialize, Type)]
pub(crate) struct DevRooms {
    rooms: Vec<DevRoom>,
    links: Vec<LinkLine>,
}

/// Each map's outlines last worked out, for the logic's version then.
#[derive(Default)]
pub(crate) struct KeptOutlines {
    held: Mutex<HashMap<String, (u32, Arc<RoomOutlines>)>>,
}

/// Each part of `room`, with its checks and key rules from `book`.
fn parts_of(book: &zootr::rules::Book, room: &Room) -> Vec<DevRoom> {
    let n = room.file.room;
    let names = room.file.part_names();
    (room.file.parts().into_iter())
        .map(|key| {
            let spot = room_part(n, key);
            let keys = (book.places.iter())
                .flat_map(|p| &p.keys)
                .filter(|k| k.part == spot)
                .map(|k| match k.era {
                    Some(era) => format!("{era:?}: {}", k.needs).to_lowercase(),
                    None => k.needs.clone(),
                })
                .collect();
            DevRoom {
                room: n,
                part: key.to_string(),
                leaf: room.leaf.clone(),
                name: room.file.name.clone(),
                part_name: names.get(&key).map(|s| (*s).to_owned()),
                checks: (room.file.check.iter())
                    .filter(|c| part_of(c.part) == key)
                    .map(|c| c.hash.to_string())
                    .collect(),
                keys,
                live: room.live,
            }
        })
        .collect()
}

/// Map `map`'s rooms' parts and the links between them, from the logic
/// dev mode reads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_map_rooms(app: AppHandle, map: String) -> Res<DevRooms> {
    blocking(move || {
        let (logic, _) = app.state::<DevLogics>().logic()?;
        let rooms = rooms_on(&logic.book, &map);
        Ok(DevRooms {
            rooms: (rooms.iter())
                .flat_map(|r| parts_of(&logic.book, r))
                .collect(),
            links: links_of(&rooms),
        })
    })
    .await
}

/// Map `map`'s parts outlined, and its small-key doors, for the logic dev
/// mode reads: worked out once for each version of it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_map_outlines(app: AppHandle, map: String) -> Res<RoomOutlines> {
    blocking(move || {
        let (logic, version) = app.state::<DevLogics>().logic()?;
        let kept = app.state::<KeptOutlines>();
        if let Some((v, had)) = kept.held.lock().unwrap().get(&map)
            && *v == version
        {
            return Ok(had.as_ref().clone());
        }
        let config = Config::load()?;
        let game = config.game.clone().context("Set the game dump first")?;
        let floors = app.state::<Maps>().heights(&app, &map)?;
        let drawn = outlines(&romfs(&config)?, &game, &map, &logic.book, floors.as_ref())?;
        let mut held = kept.held.lock().unwrap();
        held.retain(|_, (v, _)| *v == version);
        held.insert(map, (version, Arc::new(drawn.clone())));
        Ok(drawn)
    })
    .await
}

/// A link as the front end names it: the part it leaves from, the part it
/// goes to, and its way, each as a room file writes it.
pub(super) fn link_key(from: &str, to_part: &str, via: &str) -> anyhow::Result<(Key, Key, Via)> {
    let via = Via::deserialize(via.into_deserializer())
        .map_err(|e: serde::de::value::Error| anyhow::anyhow!("{e}"))?;
    Ok((from.parse()?, to_part.parse()?, via))
}

/// Sets the need of the link `from` the room at `leaf` to room `to`'s
/// part `to_part` by `via`: in its entry of yours, or a new one over the
/// derived link.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_link(
    leaf: String,
    from: String,
    to: u32,
    to_part: String,
    via: String,
    needs: String,
) -> Res<()> {
    blocking(move || {
        let (from, to_part, via) = link_key(&from, &to_part, &via)?;
        let at = LinkAt {
            leaf: &leaf,
            from,
            to,
            to_part,
            via,
        };
        edit::set_link(&checkout()?, &at, needs.trim()).map(drop)
    })
    .await
}

/// A check the Selection card changes: its room's leaf and its hash.
#[derive(Deserialize, Type)]
pub(crate) struct CheckAt {
    leaf: String,
    hash: String,
}

/// Writes one change to every check of `checks`: each of `needs`, `why`
/// and `part` given is set, all or nothing.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_checks(
    checks: Vec<CheckAt>,
    needs: Option<String>,
    why: Option<String>,
    part: Option<String>,
) -> Res<()> {
    blocking(move || {
        let checks = (checks.into_iter())
            .map(|c| {
                let hash = c
                    .hash
                    .parse()
                    .with_context(|| format!("{} isn't a check", c.hash))?;
                Ok((c.leaf, hash))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let given = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let edit = CheckEdit {
            needs: given(needs),
            why: given(why),
            part: given(part).map(|p| p.parse()).transpose()?,
        };
        edit::set_checks(&checkout()?, &checks, &edit).map(drop)
    })
    .await
}

/// Names part `part` of the room at `leaf` in words, in an entry of yours.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_part_name(leaf: String, part: String, name: String) -> Res<()> {
    blocking(move || {
        let part = part.parse()?;
        edit::set_part_name(&checkout()?, &leaf, part, &name).map(drop)
    })
    .await
}
