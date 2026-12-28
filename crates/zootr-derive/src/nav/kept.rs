//! What a warp builds of a map that stays the same from one warp to the
//! next: each level with its collision floors, by map, Link's age and
//! the flags its waters show by. Building a level took 8 s (release) to
//! 14 s (dev) a warp in Kakariko Village (Mac, 2026-12-03), and the app
//! warps there again and again.
//!
//! The verdict after a warp (`zootr-live`'s `nav::here`) reads the same map's
//! level by the same live flags, so it asks for it here too, and judges the
//! level the warp just built instead of building its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use ounce_romfs::Romfs;

use super::Level;
use zootr_game::known::MapName;
use zootr_game::placed::Placement;

/// The last `size` values made, by key, the one used last at the end.
pub(crate) struct Kept<K, V> {
    size: usize,
    slots: Mutex<Vec<(K, Arc<V>)>>,
}

impl<K: PartialEq, V> Kept<K, V> {
    pub(crate) const fn new(size: usize) -> Self {
        Self {
            size,
            slots: Mutex::new(Vec::new()),
        }
    }

    /// The value kept for `key`, else `make`'s, kept. `make` runs unlocked:
    /// a warp elsewhere doesn't wait on it.
    pub(crate) fn get(&self, key: K, make: impl FnOnce() -> Result<V>) -> Result<Arc<V>> {
        if let Some(value) = self.used(&key) {
            return Ok(value);
        }
        let value = Arc::new(make()?);
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        slots.retain(|(k, _)| *k != key);
        slots.push((key, value.clone()));
        let over = slots.len().saturating_sub(self.size);
        slots.drain(..over);
        Ok(value)
    }

    fn used(&self, key: &K) -> Option<Arc<V>> {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let at = slots.iter().position(|(k, _)| k == key)?;
        let slot = slots.remove(at);
        let value = slot.1.clone();
        slots.push(slot);
        Some(value)
    }
}

/// What a level with its floors is built from that a warp reads live.
#[derive(Debug, PartialEq)]
struct Key {
    /// The romfs folder, which names its dump and release.
    romfs: PathBuf,
    map: MapName,
    child: bool,
    /// Only the waters' flags that are set: a map whose waters all read off
    /// is keyed as one with none, since [`Level::built`] gives them the same
    /// waters either way ([`floored_off`]).
    flags: BTreeMap<String, bool>,
}

impl Key {
    fn of(root: &Path, map: &MapName, child: bool, flags: BTreeMap<String, bool>) -> Self {
        Self {
            romfs: root.into(),
            map: *map,
            child,
            flags: flags.into_iter().filter(|(_, set)| *set).collect(),
        }
    }
}

/// A few maps' levels: a map and its neighbours, both ages.
static LEVELS: Kept<Key, Level> = Kept::new(4);

/// A few maps' placements, by the dump and the map: read from the map's
/// files, which never change while the dump stays.
static PLACED: Kept<(PathBuf, MapName), Vec<Placement>> = Kept::new(4);

/// The placements of `map` in the romfs folder `root`: `read` once, then kept.
pub fn placements(
    root: &Path,
    map: &MapName,
    read: impl FnOnce() -> Result<Vec<Placement>>,
) -> Result<Arc<Vec<Placement>>> {
    PLACED.get((root.into(), *map), read)
}

/// `map`'s level for Link a child or not with its collision floors
/// ([`Level::with_floors`]), its waters shown by `flags`: built once per
/// map, age and waters.
pub fn floored(
    romfs: &Romfs,
    map: &MapName,
    child: bool,
    flags: BTreeMap<String, bool>,
) -> Result<Arc<Level>> {
    let key = Key::of(romfs.root(), map, child, flags);
    let flags = key.flags.clone();
    LEVELS.get(key, || {
        Level::built(romfs, map, child, &flags)?.with_floors(romfs, &[])
    })
}

/// The last map's level, without its collision floors.
static BARE: Kept<(PathBuf, MapName), Level> = Kept::new(1);

/// [`Level::of`] `map`, kept while it's the last one asked for: the map's
/// drafts are cut again and again, each time from the same one.
pub fn bare(romfs: &Romfs, map: &MapName) -> Result<Arc<Level>> {
    BARE.get((romfs.root().into(), *map), || Level::of(romfs, map))
}

/// [`floored`] for `map` as a child or not, every water flag taken as not
/// set: what a probe reads with no game running.
pub fn floored_off(romfs: &Romfs, map: &MapName, child: bool) -> Result<Arc<Level>> {
    floored(romfs, map, child, BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_value_is_made_once_and_the_one_used_longest_ago_goes_first() {
        let kept: Kept<&str, u32> = Kept::new(2);
        let made = Cell::new(0);
        let get = |key| {
            *kept
                .get(key, || {
                    made.set(made.get() + 1);
                    Ok(made.get())
                })
                .unwrap()
        };
        assert_eq!(get("village"), 1);
        assert_eq!(get("field"), 2);
        assert_eq!(get("village"), 1);
        // The field was used longest ago, so the lake takes its place.
        assert_eq!(get("lake"), 3);
        assert_eq!(get("village"), 1);
        assert_eq!(get("field"), 4);
        assert_eq!(made.get(), 4);
    }

    #[test]
    fn a_value_that_fails_to_make_is_not_kept() {
        let kept: Kept<&str, u32> = Kept::new(2);
        assert!(kept.get("village", || anyhow::bail!("no dump")).is_err());
        assert_eq!(*kept.get("village", || Ok(7)).unwrap(), 7);
    }

    #[test]
    fn a_maps_placements_are_read_from_the_dump_once() {
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            Ok(vec![])
        };
        let root = Path::new("FakePlacements/romfs");
        let [village, field] = ["FakeVillage_Child", "FakeField_Child"].map(MapName::of);
        placements(root, &village, read).unwrap();
        placements(root, &village, read).unwrap();
        assert_eq!(reads.get(), 1, "the second call read nothing");
        placements(root, &field, read).unwrap();
        assert_eq!(reads.get(), 2, "another map is its own");
    }

    fn flags(named: &[(&str, bool)]) -> BTreeMap<String, bool> {
        named
            .iter()
            .map(|(name, set)| ((*name).to_owned(), *set))
            .collect()
    }

    #[test]
    fn a_key_keeps_only_the_water_flags_that_are_set() {
        let root = Path::new("Fake/romfs");
        let map = &MapName::of("FakeVillage_Child");
        let off = Key::of(root, map, true, flags(&[("FakeWaterFlag", false)]));
        assert_eq!(off, Key::of(root, map, true, flags(&[])));
        assert_ne!(
            off,
            Key::of(root, map, true, flags(&[("FakeWaterFlag", true)]))
        );
        assert_ne!(
            off,
            Key::of(root, &MapName::of("FakeVillage_Adult"), true, flags(&[]))
        );
        assert_ne!(
            off,
            Key::of(Path::new("Other/romfs"), map, true, flags(&[]))
        );
    }

    /// A warp whose waters all read off and the verdict after it ask for the
    /// same level; a warp with a water flag set asks for its own.
    #[test]
    fn the_verdict_after_a_warp_reuses_its_level_when_no_water_flag_is_set() {
        let kept: Kept<Key, u32> = Kept::new(4);
        let made = Cell::new(0);
        let get = |key: Key| {
            *kept
                .get(key, || {
                    made.set(made.get() + 1);
                    Ok(made.get())
                })
                .unwrap()
        };
        let (root, map) = (Path::new("Fake/romfs"), &MapName::of("FakeVillage_Child"));
        let warped = get(Key::of(
            root,
            map,
            true,
            flags(&[("FakeWaterFlag", false), ("FakeOtherFlag", false)]),
        ));
        assert_eq!(get(Key::of(root, map, true, flags(&[]))), warped);
        assert_eq!(made.get(), 1, "the verdict reuses the warp's level");
        get(Key::of(root, map, true, flags(&[("FakeWaterFlag", true)])));
        assert_eq!(made.get(), 2, "a set flag is its own level");
    }
}
