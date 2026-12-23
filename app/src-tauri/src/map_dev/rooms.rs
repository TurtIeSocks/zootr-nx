//! The map's Rooms layer (map rooms layer spec): a map's rooms and parts
//! outlined, the links between them, and the edits its cards write to the
//! checkout's logic files.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::outlines::{RoomOutlines, outlines};
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::checks::ItemCheck;
use zootr_logic::logic::added;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::edit::{self, CheckEdit, LinkAt};
use zootr_logic::rules::rooms::{Key, Room, Via, part_of, room_part};
use zootr_logic::rules::switches::Switches;
use zootr_logic::rules::waterfall::{LinkLine, links_of};
use zootr_services::config::Config;

use super::{DevLogics, checkout};
use crate::map::Maps;
use crate::{Res, blocking};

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
    /// Its place's folder, which a rule typed here is read in.
    place: String,
    /// Its place is hand-owned: the editor adds and deletes there.
    drawn: bool,
    /// Its checks' entries, in the order of `checks`.
    rules: Vec<DevCheckRule>,
    /// The switches set here.
    switches: Vec<DevSwitch>,
    /// The game's exits that leave from here.
    exits: Vec<DevExit>,
    /// Its outline drawn by hand, x and z: empty where its floor floods
    /// from its spot.
    outline: Vec<[f32; 2]>,
}

/// A check's entry, as its card edits it.
#[derive(Serialize, Type)]
pub(crate) struct DevCheckRule {
    hash: String,
    /// Its own rule, switches by name: empty where it takes its kind's.
    needs: String,
    why: String,
    guess: bool,
    /// Its kind's need, shown under an empty rule. None where its kind
    /// asks nothing, or the game isn't read.
    kind: Option<String>,
}

/// A switch, as its card edits it.
#[derive(Serialize, Type)]
pub(crate) struct DevSwitch {
    hash: u32,
    name: String,
    /// Its rule, switches by name.
    needs: String,
    why: String,
    guess: bool,
}

/// An exit, as its card moves it between zones.
#[derive(Serialize, Type)]
pub(crate) struct DevExit {
    hash: u32,
    name: String,
}

/// A map's parts and every room link between them.
#[derive(Serialize, Type)]
pub(crate) struct DevRooms {
    rooms: Vec<DevRoom>,
    links: Vec<LinkLine>,
}

/// What a map's outlines were worked out from: the dump and the logic's
/// version.
type Made = (PathBuf, u32);

/// Each map's outlines last worked out, and from what.
#[derive(Default)]
pub(crate) struct KeptOutlines {
    held: Mutex<HashMap<String, (Made, Arc<RoomOutlines>)>>,
}

impl KeptOutlines {
    /// Map `map`'s outlines, when the ones kept were `made` so.
    fn get(&self, map: &str, made: &Made) -> Option<Arc<RoomOutlines>> {
        let held = crate::lock_fresh(&self.held);
        let (had, kept) = held.get(map)?;
        (had == made).then(|| kept.clone())
    }

    /// Keeps map `map`'s outlines, dropping each made otherwise.
    fn keep(&self, map: String, made: Made, drawn: RoomOutlines) {
        let mut held = crate::lock_fresh(&self.held);
        held.retain(|_, (had, _)| *had == made);
        held.insert(map, (made, Arc::new(drawn)));
    }
}

/// Each part of `room`, with its checks and key rules from `book`, and
/// each check's kind need from `game`'s, where it's read.
fn parts_of(book: &Book, game: Option<&[ItemCheck]>, room: &Room) -> Vec<DevRoom> {
    let n = room.file.room;
    let names = room.file.part_names();
    let place = book.places.iter().find(|p| p.holds(&room.node));
    let switches = Switches::of(book, place);
    let kind = |hash: u64| {
        let item = game?.iter().find(|c| c.hash == hash)?;
        added::kind_need(book, item).map(|(word, _)| switches.show(&word))
    };
    (room.file.parts().into_iter())
        .map(|key| {
            let here = |part: Option<Key>| part_of(part) == key;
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
                    .filter(|c| here(c.part))
                    .map(|c| c.hash.to_string())
                    .collect(),
                keys,
                live: room.live,
                place: place.map(|p| p.folder.clone()).unwrap_or_default(),
                drawn: room.drawn,
                rules: (room.file.check.iter())
                    .filter(|c| here(c.part))
                    .map(|c| DevCheckRule {
                        hash: c.hash.to_string(),
                        needs: switches.show(&c.needs),
                        why: c.why.clone(),
                        guess: c.guess,
                        kind: kind(c.hash),
                    })
                    .collect(),
                switches: (room.file.flag.iter())
                    .filter(|f| here(f.part))
                    .map(|f| DevSwitch {
                        hash: f.hash,
                        name: f.name.clone(),
                        needs: switches.show(&f.needs),
                        why: f.why.clone(),
                        guess: f.guess,
                    })
                    .collect(),
                exits: (room.file.exit.iter())
                    .filter(|e| here(e.part))
                    .map(|e| DevExit {
                        hash: e.hash,
                        name: e.name.clone(),
                    })
                    .collect(),
                outline: (room.file.part.iter())
                    .find(|p| p.key == key)
                    .map(|p| p.outline.clone())
                    .unwrap_or_default(),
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
        let state = app.state::<DevLogics>();
        let (logic, _) = state.logic()?;
        // Without the dump, a check's card shows no kind need.
        let game = state.game().ok();
        let checks = game.as_deref().map(|g| g.checks.as_slice());
        let rooms = rooms_on(&logic.book, &map);
        Ok(DevRooms {
            rooms: (rooms.iter())
                .flat_map(|r| parts_of(&logic.book, checks, r))
                .collect(),
            links: shown(&logic.book, &rooms, links_of(&rooms)),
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
        let config = Config::load()?;
        let game = config.chosen_dump()?.to_owned();
        let made = (game.clone(), version);
        let kept = app.state::<KeptOutlines>();
        if let Some(had) = kept.get(&map, &made) {
            return Ok(had.as_ref().clone());
        }
        let floors = app.state::<Maps>().heights(&app, &map)?;
        let drawn = outlines(&config.romfs()?, &game, &map, &logic.book, floors.as_ref())?;
        kept.keep(map, made, drawn.clone());
        Ok(drawn)
    })
    .await
}

/// `links` with their rules' switches by name, each in its own place's.
fn shown(book: &Book, rooms: &[&Room], mut links: Vec<LinkLine>) -> Vec<LinkLine> {
    let mut by_place: HashMap<String, Switches> = HashMap::new();
    for l in &mut links {
        let place = (rooms.iter())
            .find(|r| r.leaf == l.leaf)
            .and_then(|r| book.places.iter().find(|p| p.holds(&r.node)));
        let Some(place) = place else { continue };
        let switches = (by_place.entry(place.folder.clone()))
            .or_insert_with(|| Switches::of(book, Some(place)));
        l.line.needs = switches.show(&l.line.needs);
    }
    links
}

/// A link as the front end names it: the part it leaves from, the part it
/// goes to, and its way, each as a room file writes it.
pub(super) fn link_key(from: &str, to_part: &str, via: &str) -> anyhow::Result<(Key, Key, Via)> {
    let via = via.parse()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outlines_are_worked_out_again_for_another_dump_or_logic() {
        let kept = KeptOutlines::default();
        let made = |dump: &str, version| (PathBuf::from(dump), version);
        kept.keep(
            "FakeMap".into(),
            made("/fake/a", 1),
            RoomOutlines::default(),
        );
        assert!(kept.get("FakeMap", &made("/fake/a", 1)).is_some());
        assert!(kept.get("FakeMap", &made("/fake/a", 2)).is_none());
        assert!(kept.get("FakeMap", &made("/fake/b", 1)).is_none());
    }
}
