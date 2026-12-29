//! The map's Rooms layer (map rooms layer spec): a map's rooms and parts
//! outlined, the links between them, and the edits its cards write to the
//! checkout's logic files.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::outlines::{RoomOutlines, outlines};
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::checks::ItemCheck;
use zootr_game::known::MapName;
use zootr_game::world::exits;
use zootr_logic::logic::added;
use zootr_logic::rules::chips::Chip;
use zootr_logic::rules::rooms::draw::{self, stays};
use zootr_logic::rules::rooms::edit::{self, CheckEdit};
use zootr_logic::rules::rooms::{Key, Part, Room, part_of, room_part, spot};
use zootr_logic::rules::switches::Switches;
use zootr_logic::rules::waterfall::{LinkLine, links_of};
use zootr_logic::rules::{Book, parse, tricks};
use zootr_logic::shape::{Heights, Rings, a_point_in};
use zootr_services::config::Config;

use super::DevLogics;
use super::draw::{DevLinkAt, given};
use super::undo::saved;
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
    /// The checks that lie in it, by hash.
    checks: Vec<String>,
    /// What its key rules need, each with the age it holds at, if one.
    keys: Vec<String>,
    /// Its place's derived files drive logic.
    live: bool,
    /// Its place's folder, which a rule typed here is read in.
    place: String,
    /// Its place is hand-owned: the editor adds and deletes there.
    drawn: bool,
    /// The entries of its checks, and of those Link fetches from it.
    rules: Vec<DevCheckRule>,
    /// The switches set here.
    switches: Vec<DevSwitch>,
    /// The game's exits that leave from here.
    exits: Vec<DevExit>,
    /// Its outline drawn by hand, a ring round each stretch and each hole,
    /// by corners, x and z: empty where its floor floods from its spot.
    outline: Rings,
    /// How high each corner of its outline is, in m, ring by ring: its own
    /// spot's height for all of a zone drawn before they were kept.
    heights: Heights,
    /// They were kept with it. A zone drawn on the 2D map has its spot's.
    measured: bool,
    /// The dungeon floor its outline is drawn on.
    floor: Option<String>,
    /// Where its name goes, x and z: inside its outline, none without one.
    label: Option<[f32; 2]>,
    /// How high its own spot is, in m, which says which floor it means:
    /// none without one.
    height: Option<f32>,
    /// It stands for a place of its own, which a clear of the map keeps.
    stays: bool,
    /// Whether the other age's map has this zone too, one change for both:
    /// none where one map does for both, or it's no zone drawn.
    both_ages: Option<bool>,
}

/// A check's entry, as its card edits it.
#[derive(Serialize, Type)]
pub(crate) struct DevCheckRule {
    hash: String,
    /// Its own rule, switches by name: empty where it takes its kind's.
    needs: String,
    why: String,
    guess: bool,
    /// Link stands here and brings it to him: it lies in another zone.
    fetched: bool,
    /// Its kind's need, shown under an empty rule. None where its kind
    /// asks nothing, or the game isn't read.
    kind: Option<String>,
    /// Every flag its rule names.
    names: Vec<Chip>,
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
    /// Every flag its rule names.
    names: Vec<Chip>,
}

/// An exit, as its card moves it between zones.
#[derive(Serialize, Type)]
pub(crate) struct DevExit {
    hash: u32,
    name: String,
    /// The map it leads to, none where the game isn't read.
    to: Option<String>,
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
    held: Mutex<HashMap<MapName, (Made, Arc<RoomOutlines>)>>,
    /// Held while a map's are worked out.
    working: Mutex<()>,
}

impl KeptOutlines {
    /// Map `map`'s outlines `made` so: the ones kept, or `work`'s. Asked for
    /// again meanwhile, as a map first opened does, they wait for the first
    /// answer: worked out twice at once, each takes twice as long.
    fn read(
        &self,
        map: &MapName,
        made: Made,
        work: impl FnOnce() -> anyhow::Result<RoomOutlines>,
    ) -> anyhow::Result<Arc<RoomOutlines>> {
        if let Some(had) = self.get(map, &made) {
            return Ok(had);
        }
        let _working = crate::lock_fresh(&self.working);
        if let Some(had) = self.get(map, &made) {
            return Ok(had);
        }
        Ok(self.keep(*map, made, work()?))
    }

    /// Map `map`'s outlines, when the ones kept were `made` so.
    fn get(&self, map: &MapName, made: &Made) -> Option<Arc<RoomOutlines>> {
        let held = crate::lock_fresh(&self.held);
        let (had, kept) = held.get(map)?;
        (had == made).then(|| kept.clone())
    }

    /// Keeps map `map`'s outlines, dropping each made otherwise.
    fn keep(&self, map: MapName, made: Made, drawn: RoomOutlines) -> Arc<RoomOutlines> {
        let drawn = Arc::new(drawn);
        let mut held = crate::lock_fresh(&self.held);
        held.retain(|_, (had, _)| *had == made);
        held.insert(map, (made, drawn.clone()));
        drawn
    }
}

/// Each part of `room`, with its checks and key rules from `book`, and
/// each check's kind need from `game`'s, where it's read. `out` has the map
/// each exit leads to.
fn parts_of(
    book: &Book,
    game: Option<&[ItemCheck]>,
    out: &HashMap<u32, MapName>,
    room: &Room,
) -> Vec<DevRoom> {
    let n = room.file.room;
    let names = room.file.part_names();
    let place = book.places.iter().find(|p| p.holds(&room.node));
    let switches = Switches::of(book, place);
    let names_in = |needs: &str| {
        let rule = parse(needs).ok()?;
        Some(Chip::named(&rule, |_| true))
    };
    let kind = |hash: u64| {
        let item = game?.iter().find(|c| c.hash == hash)?;
        added::kind_need(book, item).map(|(word, _)| switches.show(&word))
    };
    (room.file.parts().into_iter())
        .map(|key| {
            let here = |part: Option<Key>| part_of(part) == key;
            let zone = room.file.part.iter().find(|p| p.key == key);
            let spot = room_part(n, key);
            let keys = (book.places.iter())
                .flat_map(|p| &p.keys)
                .filter(|k| k.part == spot)
                .map(|k| (k.era, tricks::unscoped(&k.needs)))
                .map(|(era, needs)| match era {
                    Some(era) => format!("{era:?}: {needs}").to_lowercase(),
                    None => needs,
                })
                .collect();
            DevRoom {
                room: n,
                part: key.to_string(),
                leaf: room.leaf.clone(),
                name: room.file.name.clone(),
                part_name: names.get(&key).map(|s| (*s).to_owned()),
                checks: (room.file.check.iter())
                    .filter(|c| here(c.part) && !c.fetched)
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
                        fetched: c.fetched,
                        kind: kind(c.hash),
                        names: names_in(&c.needs).unwrap_or_default(),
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
                        names: names_in(&f.needs).unwrap_or_default(),
                    })
                    .collect(),
                exits: (room.file.exit.iter())
                    .filter(|e| here(e.part))
                    .map(|e| DevExit {
                        hash: e.hash,
                        name: e.name.clone(),
                        to: out.get(&e.hash).map(|to| to.to_string()),
                    })
                    .collect(),
                outline: zone.map(|p| p.outline.clone()).unwrap_or_default(),
                heights: zone.map(Part::corner_heights).unwrap_or_default(),
                measured: zone.is_some_and(|z| !z.heights.is_empty()),
                floor: zone.and_then(|p| p.floor.clone()),
                label: zone.and_then(|p| a_point_in(&p.outline)),
                height: zone.map(|p| p.at.0[1]),
                stays: stays(room, key),
                both_ages: zone
                    .filter(|p| !p.outline.is_empty())
                    .and_then(|_| draw::zone_both_ages(book, room, key)),
            }
        })
        .collect()
}

/// The map each exit of `map` leads to, by its spot's key.
fn ways_out(romfs: &Romfs, map: &MapName) -> anyhow::Result<HashMap<u32, MapName>> {
    Ok((exits(romfs)?.iter())
        .filter(|e| e.from == *map)
        .map(|e| (spot(&e.to, &e.to_start), e.to))
        .collect())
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
        let name = MapName::of(&map);
        let rooms = rooms_on(&logic.book, &name);
        let out = match Config::load()?.romfs() {
            Ok(romfs) => ways_out(&romfs, &name)?,
            Err(_) => HashMap::new(),
        };
        Ok(DevRooms {
            rooms: (rooms.iter())
                .flat_map(|r| parts_of(&logic.book, checks, &out, r))
                .collect(),
            links: links_of(&logic.book, &rooms),
        })
    })
    .await
}

/// Map `map`'s parts outlined, with its doors and where its switches stand,
/// for the logic dev mode reads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_map_outlines(app: AppHandle, map: String) -> Res<RoomOutlines> {
    blocking(move || Ok(outlined(&app, &MapName::of(&map))?.as_ref().clone())).await
}

/// Map `map`'s outlines, worked out once for each version of the logic.
fn outlined(app: &AppHandle, map: &MapName) -> anyhow::Result<Arc<RoomOutlines>> {
    let (logic, version) = app.state::<DevLogics>().logic()?;
    let config = Config::load()?;
    let made = (config.chosen_dump()?.to_owned(), version);
    app.state::<KeptOutlines>().read(map, made, || {
        let floors = app.state::<Maps>().heights(app, map)?;
        outlines(&config.romfs()?, map, &logic.book, floors.as_ref())
    })
}

/// Sets the need of the link `from` the room at `leaf` to room `to`'s
/// part `to_part` by `via`: in its entry of yours, or a new one over the
/// derived link.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_link(
    app: AppHandle,
    leaf: String,
    from: String,
    to: u32,
    to_part: String,
    via: String,
    needs: String,
) -> Res<()> {
    blocking(move || {
        let at = DevLinkAt {
            leaf,
            from,
            to,
            to_part,
            via,
        };
        let at = at.at()?;
        saved(&app, "link change", |dir| {
            edit::set_link(dir, &at, needs.trim())
        })
        .map(drop)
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
    app: AppHandle,
    checks: Vec<CheckAt>,
    needs: Option<String>,
    why: Option<String>,
    part: Option<String>,
) -> Res<()> {
    blocking(move || {
        let checks = (checks.into_iter())
            .map(|c| Ok((c.leaf, crate::check_hash(&c.hash)?)))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let edit = CheckEdit {
            needs: given(needs),
            why: given(why),
            part: given(part).map(|p| p.parse()).transpose()?,
        };
        saved(&app, "check changes", |dir| {
            edit::set_checks(dir, &checks, &edit)
        })
        .map(drop)
    })
    .await
}

/// Names part `part` of the room at `leaf` in words, in an entry of yours,
/// and its match on the other age's map.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_part_name(
    app: AppHandle,
    leaf: String,
    part: String,
    name: String,
) -> Res<()> {
    blocking(move || {
        let part = part.parse()?;
        saved(&app, "name", |dir| {
            for z in draw::zones_of(dir, &leaf, part)? {
                edit::set_part_name(dir, &z.leaf, z.key, &name)?;
            }
            Ok(())
        })
        .map(drop)
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    /// A part's keys show with no place to their words, and its checks'
    /// rules, which the card saves, as their files write them.
    #[test]
    fn keys_drop_the_place_a_checks_rule_writes() {
        zootr_game::needs_names!();
        let book = Book::built_in().unwrap();
        let scoped = |needs: &str| tricks::unscoped(needs) != needs;
        let kept = (book.places.iter()).flat_map(|p| &p.keys);
        assert!(kept.into_iter().any(|k| scoped(&k.needs)));
        let parts: Vec<DevRoom> = (book.rooms.iter())
            .flat_map(|r| parts_of(book, None, &HashMap::new(), r))
            .collect();
        assert!(!parts.iter().flat_map(|p| &p.keys).any(|k| scoped(k)));
        assert!((parts.iter().flat_map(|p| &p.rules)).any(|r| scoped(&r.needs)));
    }

    #[test]
    fn outlines_are_worked_out_once_for_each_dump_and_logic() {
        let kept = KeptOutlines::default();
        let fake = MapName::of("FakeMap");
        let worked = AtomicUsize::new(0);
        let read = |dump: &str, version| {
            let work = || {
                worked.fetch_add(1, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(20));
                Ok(RoomOutlines::default())
            };
            kept.read(&fake, (PathBuf::from(dump), version), work)
                .unwrap();
            worked.load(Ordering::Relaxed)
        };
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| read("/fake/a", 1));
            }
        });
        assert_eq!(read("/fake/a", 1), 1);
        assert_eq!(read("/fake/a", 2), 2);
        assert_eq!(read("/fake/b", 2), 3);
    }
}
