//! How many small keys a dungeon check needs, room by room (EIE row 2).
//! Each dungeon's `place.toml` counts them in its `[keys]`, by the room its
//! placement names (`DefaultDungeonRoomIndex`), with keys dealt as copies.
//!
//! Each count is the worst order Link could spend keys in: a lock needs 1
//! plus every other lock he can open without passing it, since he may have
//! spent keys there first. A room needs the smallest count over the ways
//! in, taking the largest lock along each way. `keys` is every room the
//! dungeon doesn't list, `rooms` the rooms it does, and `checks` the
//! checks whose count isn't their room's.
//!
//! A dungeon with no `[keys]` asks for all its keys at every check, which
//! keeps them out of their own dungeon: debt the ledger counts.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::checks::ItemCheck;
use crate::keys;
use crate::names::pretty;
use crate::names::slug;
use crate::rules::rooms::tree::{AREAS, PLACE};
use crate::rules::vocab;

/// What this module reads of a `place.toml`.
#[derive(Deserialize)]
struct Place {
    keys: Option<Dungeon>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dungeon {
    /// Its map's pretty name as a slug, from [`keys::DUNGEONS`].
    #[serde(skip)]
    name: String,
    /// Every room it doesn't list.
    keys: u32,
    #[serde(default)]
    rooms: Vec<Room>,
    /// Checks whose count isn't their room's, by placement hash.
    #[serde(default)]
    checks: Vec<Check>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Room {
    room: u32,
    keys: u32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Check {
    hash: u64,
    keys: u32,
}

/// Each tabled dungeon, by its number in [`keys::DUNGEONS`].
static TABLED: LazyLock<Vec<(usize, Dungeon)>> =
    LazyLock::new(|| load(crate::rules::data::BUILT_IN).expect("the dungeons' [keys]"));

/// The table as loaded, for the logic snapshot, by dungeon number: where
/// a dungeon's counts are written means nothing.
#[cfg(test)]
pub(crate) fn snapshot() -> String {
    let mut tabled: Vec<&(usize, Dungeon)> = TABLED.iter().collect();
    tabled.sort_by_key(|(n, _)| *n);
    format!("{tabled:?}")
}

/// The `[keys]` of each place's `place.toml` in `tree`, the data tree.
fn load(tree: &[(&str, &str)]) -> Result<Vec<(usize, Dungeon)>> {
    let mut out: Vec<(usize, Dungeon)> = Vec::new();
    for (path, text) in tree {
        let Some(folder) =
            (path.strip_prefix(AREAS)).and_then(|p| p.strip_suffix(&format!("/{PLACE}")))
        else {
            continue;
        };
        let place: Place = toml::from_str(text).with_context(|| path.to_string())?;
        let Some(mut d) = place.keys else { continue };
        let n = vocab::node(folder)
            .ok()
            .and_then(|node| keys::dungeon_in(&node))
            .with_context(|| format!("{path}: no dungeon with keys is {folder}"))?;
        d.name = slug(&pretty(keys::dungeon(n).name.get()));
        ensure!(out.iter().all(|(m, _)| *m != n), "{} twice", d.name);
        let all = keys::copies_of(n);
        for (i, r) in d.rooms.iter().enumerate() {
            ensure!(
                r.keys <= all,
                "{} room {}: {} of {all} keys",
                d.name,
                r.room,
                r.keys
            );
            ensure!(
                d.rooms[..i].iter().all(|s| s.room != r.room),
                "{} room {} twice",
                d.name,
                r.room
            );
        }
        for (i, c) in d.checks.iter().enumerate() {
            ensure!(
                c.keys <= all,
                "{} check {}: {} of {all} keys",
                d.name,
                c.hash,
                c.keys
            );
            ensure!(
                d.checks[..i].iter().all(|o| o.hash != c.hash),
                "{} check {} twice",
                d.name,
                c.hash
            );
        }
        ensure!(d.keys <= all, "{}: {} of {all} keys", d.name, d.keys);
        out.push((n, d));
    }
    Ok(out)
}

/// `check`'s dungeon, by its number in [`keys::DUNGEONS`], and how many of
/// its small keys the check needs. `None` outside a dungeon with keys.
pub fn count(check: &ItemCheck) -> Option<(usize, u32)> {
    let n = keys::dungeon_in(&check.area)?;
    Some((n, need(n, check.room, Some(check.hash))))
}

/// How many of dungeon `n`'s small keys a check in `room` needs: its own
/// count if the table lists its `hash`, else its room's, and all of them
/// when the table leaves the dungeon or the room's number out.
fn need(n: usize, room: Option<u32>, hash: Option<u64>) -> u32 {
    let room = |d: &Dungeon| {
        let own = d.checks.iter().find(|c| Some(c.hash) == hash);
        if let Some(c) = own {
            return Some(c.keys);
        }
        let room = room?;
        let listed = d.rooms.iter().find(|r| r.room == room);
        Some(listed.map_or(d.keys, |r| r.keys))
    };
    let tabled = TABLED.iter().find(|(m, _)| *m == n);
    tabled
        .and_then(|(_, d)| room(d))
        .unwrap_or(keys::copies_of(n))
}

/// A dungeon's small keys, for a map.
#[derive(Serialize)]
pub struct RoomKeys {
    pub total: u32,
    /// Whether the table counts them by room. If not, every room needs
    /// them all.
    pub by_room: bool,
    /// What a check in each room needs, by room.
    pub rooms: BTreeMap<u32, u32>,
}

/// The small keys of the dungeon `area` and what each of `rooms` needs.
/// `None` outside a dungeon with keys.
pub fn rooms_of(area: &str, rooms: impl IntoIterator<Item = u32>) -> Option<RoomKeys> {
    let n = keys::dungeon_in(area)?;
    Some(RoomKeys {
        total: keys::copies_of(n),
        by_room: TABLED.iter().any(|(m, _)| *m == n),
        rooms: rooms
            .into_iter()
            .map(|r| (r, need(n, Some(r), None)))
            .collect(),
    })
}

/// Whether logic counts `check`'s keys by its room, rather than asking for
/// all its dungeon's keys.
pub fn by_room(check: &ItemCheck) -> bool {
    let Some(n) = keys::dungeon_in(&check.area) else {
        return false;
    };
    TABLED.iter().any(|(m, d)| {
        *m == n && (check.room.is_some() || d.checks.iter().any(|c| c.hash == check.hash))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{flag, flow};

    fn at(dungeon: &str, room: Option<u32>) -> ItemCheck {
        ItemCheck {
            file: format!("Banc/{dungeon}/{dungeon}_Dynamic.bcett.byml.zs"),
            area: dungeon.into(),
            room,
            ..crate::narrowing::tests::chest(1, "Fake_Item")
        }
    }

    #[test]
    fn the_table_names_dungeons_with_keys_and_counts_no_more_than_they_have() {
        needs_names!();
        assert!(!TABLED.is_empty());
        let bad = "[keys]\nkeys = 3\n";
        assert!(load(&[("areas/bottom-of-the-well/place.toml", bad)]).is_err());
        let unknown = "[keys]\nkeys = 0\n";
        assert!(load(&[("areas/fake-temple/place.toml", unknown)]).is_err());
        let ok = "name = \"x\"\n[keys]\nkeys = 0\n";
        assert_eq!(
            load(&[("areas/bottom-of-the-well/place.toml", ok)])
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn the_well_s_inner_rooms_need_both_keys_and_the_rest_none() {
        needs_names!();
        let well = flow::BOTTOM_OF_THE_WELL.get();
        assert_eq!(count(&at(well, Some(4))), Some((1, 2)));
        assert_eq!(count(&at(well, Some(5))), Some((1, 2)));
        assert_eq!(count(&at(well, Some(1))), Some((1, 0)));
        // A placement naming no room asks for them all.
        assert_eq!(count(&at(well, None)), Some((1, 2)));
        assert!(by_room(&at(well, Some(1))) && !by_room(&at(well, None)));
        assert_eq!(count(&at("FakeField", Some(1))), None);
    }

    #[test]
    fn a_map_gets_each_room_s_count_and_the_dungeon_s_total() {
        needs_names!();
        let well = rooms_of(flow::BOTTOM_OF_THE_WELL.get(), [1, 4]).unwrap();
        assert_eq!((well.total, well.by_room), (2, true));
        assert_eq!(well.rooms, BTreeMap::from([(1, 0), (4, 2)]));
        assert!(rooms_of("FakeField", [1]).is_none());
    }

    #[test]
    fn the_light_trial_past_its_lock_needs_ganon_s_castle_s_key() {
        needs_names!();
        let castle = flag::INSIDE_GANON_CASTLE.get();
        let n = keys::dungeon_in(castle).unwrap();
        for (room, need) in [(13, 0), (14, 1), (15, 1), (1, 0), (24, 0)] {
            assert_eq!(count(&at(castle, Some(room))), Some((n, need)), "{room}");
        }
    }

    #[test]
    fn tabled_dungeons_checks_name_their_rooms() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings =
            crate::settings::Settings::from([(crate::settings::POTS.into(), true.into())]);
        let new_game = crate::settings::NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let well = |c: &&ItemCheck| c.area == flow::BOTTOM_OF_THE_WELL.get();
        let by_hash = |hash| checks.iter().find(|c| c.hash == hash).unwrap();
        // Its key chest and a pot in the hall, and the purple rupee chest
        // past it: no key.
        for hash in [
            8397646530660039355,
            13474828754365101442,
            11718708984125260282,
        ] {
            assert_eq!(count(by_hash(hash)), Some((1, 0)), "{hash}");
        }
        // The west inner room's three pots, behind a lock.
        let inner: Vec<_> = (checks.iter().filter(well))
            .filter(|c| matches!(c.room, Some(4 | 5)))
            .collect();
        assert!(inner.len() >= 3, "{}", inner.len());
        assert!(inner.iter().all(|c| count(c) == Some((1, 2))));
        // The Light Trial's Lens chest stands before its lock.
        assert_eq!(count(by_hash(4733634471038136588)).map(|c| c.1), Some(0));
        let past: Vec<_> = (checks.iter())
            .filter(|c| c.area == flag::INSIDE_GANON_CASTLE.get())
            .filter(|c| matches!(c.room, Some(14 | 15)))
            .collect();
        assert!(!past.is_empty() && past.iter().all(|c| count(c).map(|c| c.1) == Some(1)));
        // Every check in a tabled dungeon names its room, but a boss's gift.
        let tabled = |c: &&ItemCheck| {
            keys::dungeon_in(&c.area).is_some_and(|n| TABLED.iter().any(|(m, _)| *m == n))
        };
        let roomless: Vec<_> = (checks.iter().filter(tabled))
            .filter(|c| !by_room(c) && !crate::gifts::is_gift(c))
            .map(|c| (&c.holder, c.hash, &c.item))
            .collect();
        assert!(roomless.is_empty(), "{roomless:?}");
        // Every check in the well names its room.
        let roomless: Vec<_> = (checks.iter().filter(well))
            .filter(|c| !by_room(c))
            .map(|c| (&c.holder, c.hash, &c.item))
            .collect();
        assert!(roomless.is_empty(), "{roomless:?}");
    }
}
