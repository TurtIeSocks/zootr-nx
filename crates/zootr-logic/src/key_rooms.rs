//! How many small keys a dungeon check needs, room by room, counted by
//! hand (EIE row 2). A dungeon's `place.toml` counts them in its `[keys]`,
//! by the room its placement names (`DefaultDungeonRoomIndex`).
//!
//! Only the Water Temple keeps one, and logic reads it only with the keys
//! in their own chests ([`keys::by_hand`]). Every other count is its
//! part's rule in its dungeon's `keys.derived.toml`, by the worst-order
//! calculator ([`crate::logic::worst`]).
//!
//! Each count is the worst order Link could spend keys in: a lock needs 1
//! plus every other lock he can open without passing it, since he may have
//! spent keys there first. A room needs the smallest count over the ways
//! in, taking the largest lock along each way. `keys` is every room the
//! dungeon doesn't list, `rooms` the rooms it does, and `checks` the
//! checks whose count isn't their room's.
//!
//! A check that reaches here in a dungeon with no `[keys]` asks for all
//! its keys.

use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::checks::ItemCheck;
use crate::dungeon::Dungeon;
use crate::keys;
use crate::logic::rooms_past_boss_door;
use crate::rules::rooms::tree::{AREAS, PLACE};
use crate::vocab;

/// What this module reads of a `place.toml`.
#[derive(Deserialize)]
struct Place {
    keys: Option<Counts>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Counts {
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

/// Each tabled dungeon's.
static TABLED: LazyLock<Vec<(Dungeon, Counts)>> =
    LazyLock::new(|| load(crate::rules::data::tree()).expect("the dungeons' [keys]"));

/// The `[keys]` of each place's `place.toml` in `tree`, the data tree.
fn load(tree: &[(&str, &str)]) -> Result<Vec<(Dungeon, Counts)>> {
    let mut out: Vec<(Dungeon, Counts)> = Vec::new();
    for (path, text) in tree {
        let Some(folder) =
            (path.strip_prefix(AREAS)).and_then(|p| p.strip_suffix(&format!("/{PLACE}")))
        else {
            continue;
        };
        let place: Place = toml::from_str(text).with_context(|| path.to_string())?;
        let Some(counts) = place.keys else { continue };
        let dungeon = vocab::node(folder)
            .ok()
            .and_then(|node| keys::dungeon_in(&node))
            .with_context(|| format!("{path}: no dungeon with keys is {folder}"))?;
        ensure!(out.iter().all(|(d, _)| *d != dungeon), "{dungeon} twice");
        let all = dungeon.keys();
        for (i, r) in counts.rooms.iter().enumerate() {
            let (room, keys) = (r.room, r.keys);
            ensure!(keys <= all, "{dungeon} room {room}: {keys} of {all} keys");
            ensure!(
                counts.rooms[..i].iter().all(|s| s.room != room),
                "{dungeon} room {room} twice"
            );
        }
        for (i, c) in counts.checks.iter().enumerate() {
            let (hash, keys) = (c.hash, c.keys);
            ensure!(keys <= all, "{dungeon} check {hash}: {keys} of {all} keys");
            ensure!(
                counts.checks[..i].iter().all(|o| o.hash != hash),
                "{dungeon} check {hash} twice"
            );
        }
        let keys = counts.keys;
        ensure!(keys <= all, "{dungeon}: {keys} of {all} keys");
        out.push((dungeon, counts));
    }
    Ok(out)
}

/// `check`'s dungeon and how many of its small keys the check needs. `None`
/// outside a dungeon with keys.
pub fn count(check: &ItemCheck) -> Option<(Dungeon, u32)> {
    let dungeon = keys::dungeon_in(&check.area)?;
    Some((dungeon, need(dungeon, check.room, Some(check.hash))))
}

/// How many of `dungeon`'s small keys its boss door asks: what the room past
/// it needs, or all of them with no such room in the table.
pub(crate) fn boss_door(dungeon: Dungeon) -> u32 {
    let past = rooms_past_boss_door(dungeon.name()).first();
    need(dungeon, past.map(|&room| room.into()), None)
}

/// `dungeon`'s table, if it has one.
fn tabled(dungeon: Dungeon) -> Option<&'static Counts> {
    TABLED.iter().find(|(d, _)| *d == dungeon).map(|(_, c)| c)
}

/// Whether `dungeon` has a table. If not, every room needs all its keys.
pub fn is_tabled(dungeon: Dungeon) -> bool {
    tabled(dungeon).is_some()
}

/// How many of `dungeon`'s small keys a check in `room` needs: its own
/// count if the table lists its `hash`, else its room's, and all of them
/// when the table leaves the dungeon or the room's number out.
fn need(dungeon: Dungeon, room: Option<u32>, hash: Option<u64>) -> u32 {
    let room = |d: &Counts| {
        let own = d.checks.iter().find(|c| Some(c.hash) == hash);
        if let Some(c) = own {
            return Some(c.keys);
        }
        let room = room?;
        let listed = d.rooms.iter().find(|r| r.room == room);
        Some(listed.map_or(d.keys, |r| r.keys))
    };
    tabled(dungeon).and_then(room).unwrap_or(dungeon.keys())
}

/// Whether its dungeon's table counts `check`'s keys by its room, rather
/// than asking for all its dungeon's keys.
pub fn by_room(check: &ItemCheck) -> bool {
    (keys::dungeon_in(&check.area).and_then(tabled))
        .is_some_and(|d| check.room.is_some() || d.checks.iter().any(|c| c.hash == check.hash))
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::known::{AreaName, ItemName, MapName, area};
    use crate::settings::Setting;

    fn at(dungeon: &MapName, room: Option<u32>) -> ItemCheck {
        let area = AreaName::of(dungeon);
        ItemCheck {
            file: crate::placed::dynamic_file(&area, dungeon),
            area,
            room,
            ..crate::checks::chest(1, &ItemName::of("Fake_Item"))
        }
    }

    #[test]
    fn the_table_names_dungeons_with_keys_and_counts_no_more_than_they_have() {
        needs_names!();
        // A table anywhere else would be one logic never reads.
        let tabled: Vec<Dungeon> = TABLED.iter().map(|(d, _)| *d).collect();
        assert_eq!(tabled, [Dungeon::WaterTemple]);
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
    fn the_water_temple_s_rooms_past_its_locks_need_keys_and_the_rest_none() {
        needs_names!();
        let water = Dungeon::WaterTemple;
        let of = |keys| Some((water, keys));
        assert_eq!(count(&at(water.name(), Some(4))), of(3));
        assert_eq!(count(&at(water.name(), Some(15))), of(4));
        assert_eq!(count(&at(water.name(), Some(3))), of(0));
        // A placement naming no room asks for them all.
        assert_eq!(count(&at(water.name(), None)), of(water.keys()));
        assert!(by_room(&at(water.name(), Some(3))) && !by_room(&at(water.name(), None)));
        assert_eq!(count(&at(&MapName::of("FakeField"), Some(1))), None);
    }

    #[test]
    fn a_dungeon_with_no_table_asks_for_all_its_keys_in_every_room() {
        needs_names!();
        let well = Dungeon::BottomOfTheWell;
        assert!(!is_tabled(well) && well.keys() > 0);
        for room in [Some(1), Some(4), None] {
            let check = at(well.name(), room);
            assert_eq!(count(&check), Some((well, well.keys())), "{room:?}");
            assert!(!by_room(&check), "{room:?}");
        }
    }

    #[test]
    fn the_water_temple_s_checks_name_their_rooms() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = crate::settings::Settings::from([(Setting::Pots, true.into())]);
        let new_game = crate::settings::NewGame::from_settings(&settings).unwrap();
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let water = |c: &&ItemCheck| c.area == area::WATER_TEMPLE.get();
        let keys = |check: Check| {
            let hash = check.hash();
            count(checks.iter().find(|c| c.hash == hash).unwrap()).map(|c| c.1)
        };
        // The compass room is behind no lock.
        assert_eq!(keys(Check::WaterTemple1FCompassChest), Some(0));
        // The third key's own chest asks 2, where its room asks 3, and the
        // pots on the lobby's 2F shelf ask 3, where the lobby asks none.
        assert_eq!(keys(Check::WaterTemple2FCrackedWallChest), Some(2));
        assert_eq!(keys(Check::WaterTemple2FLobbyPot1), Some(3));
        assert_eq!(keys(Check::WaterTemple2FLobbyPot2), Some(3));
        // The boss key's room is past the last lock.
        let past: Vec<_> = (checks.iter().filter(water))
            .filter(|c| c.room == Some(15))
            .collect();
        assert!(!past.is_empty() && past.iter().all(|c| count(c).map(|c| c.1) == Some(4)));
        // Every check there names its room, but a boss's gift.
        let roomless: Vec<_> = (checks.iter().filter(water))
            .filter(|c| !by_room(c) && crate::holders::gifts::of(c).is_none())
            .map(|c| (&c.holder, c.hash, &c.item))
            .collect();
        assert!(roomless.is_empty(), "{roomless:?}");
    }
}
