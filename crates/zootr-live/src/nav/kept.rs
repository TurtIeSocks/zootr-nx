//! What a warp builds of a map that stays the same from one warp to the
//! next: the game's GameData, and each level with its collision floors,
//! by map, Link's age and the flags its waters show by. Building a level
//! took 8 s (release) to 14 s (dev) a warp in Kakariko Village (Mac,
//! 2026-12-03), and the app warps there again and again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use ounce_formats::Romfs;

use super::Level;
use crate::dev::Dev;
use crate::gamedata::GameData;
use crate::live::Memory;
use crate::warp;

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

/// The GameData of the dump at a game path.
static GAMEDATA: Kept<PathBuf, GameData> = Kept::new(1);

/// The GameData of `romfs`, the dump at `game`.
pub fn gamedata(romfs: &Romfs, game: &Path) -> Result<Arc<GameData>> {
    GAMEDATA.get(game.into(), || GameData::load(romfs))
}

/// What a level with its floors is built from that a warp reads live.
#[derive(PartialEq)]
struct Key {
    game: PathBuf,
    map: String,
    child: bool,
    flags: BTreeMap<String, bool>,
}

/// A few maps' levels: a map and its neighbours, both ages.
static LEVELS: Kept<Key, Level> = Kept::new(4);

/// [`Level::read`] with its collision floors ([`Level::with_floors`]),
/// built once per map, age and waters.
pub fn floored<M: Memory>(dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Arc<Level>> {
    let state = dev.state()?;
    let placed = warp::placements_in(romfs, &state.map)?;
    let key = Key {
        game: game.into(),
        flags: super::water_flags(dev, romfs, game, &placed)?,
        map: state.map,
        child: state.child,
    };
    let (map, child, flags) = (key.map.clone(), key.child, key.flags.clone());
    LEVELS.get(key, || {
        Level::built(romfs, game, &map, child, &flags)?.with_floors(romfs, &[])
    })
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
}
