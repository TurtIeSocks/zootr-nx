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

    /// The maps a first warp is timed in, each with Link a child or not:
    /// overworld and dungeons, both ages.
    fn timed_maps() -> Vec<(&'static str, bool)> {
        use crate::known::map;
        let named = std::env::var("ZOOTR_WARP_MAPS").unwrap_or_default();
        let all: Vec<(&str, bool)> = vec![
            (map::KAKARIKO_VILLAGE_CHILD.get(), true),
            (map::KAKARIKO_VILLAGE_ADULT.get(), false),
            (map::KOKIRI_FOREST_CHILD.get(), true),
            (map::HYRULE_FIELD_CHILD.get(), true),
            (map::HYRULE_FIELD_ADULT.get(), false),
            (map::MARKET_CHILD.get(), true),
            (map::ZORA_DOMAIN_CHILD.get(), true),
            (map::DEATH_MOUNTAIN_TRAIL_ADULT.get(), false),
            (map::GERUDO_VALLEY_ADULT.get(), false),
            (map::INSIDE_THE_DEKU_TREE.get(), true),
            (map::DODONGO_CAVERN.get(), true),
            (map::FOREST_TEMPLE.get(), false),
            (map::WATER_TEMPLE.get(), false),
            (map::SPIRIT_TEMPLE.get(), true),
            (map::SPIRIT_TEMPLE.get(), false),
            (map::GANON_CASTLE.get(), false),
        ];
        let wanted = |m: &str| named.is_empty() || named.split(',').any(|n| m.contains(n));
        all.into_iter().filter(|(m, _)| wanted(m)).collect()
    }

    /// What a warp beside a thing builds the first time it lands in a map,
    /// with no game: how long each phase takes, and with
    /// `ZOOTR_WARP_DIGEST` naming a folder, the level, and the spot `auto`
    /// picks by each thing placed there, written to a file per map to
    /// compare two builds by. `ZOOTR_WARP_MAPS` keeps the maps whose names
    /// hold one of its comma-separated words.
    #[test]
    #[ignore = "a timing run, by hand"]
    fn a_first_warp_builds_each_map_timed() {
        use std::fmt::Write;
        use std::hash::{DefaultHasher, Hash, Hasher};
        use std::time::Instant;

        use crate::dev::{body, stand};
        use crate::nav::bounds::Sight;

        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let ms = |from: Instant| from.elapsed().as_millis();
        let start = Instant::now();
        GameData::load(&romfs).unwrap();
        println!("gamedata {} ms", ms(start));
        let folder = std::env::var_os("ZOOTR_WARP_DIGEST").map(PathBuf::from);
        let mut sums = [0; 5];
        for (map, child) in timed_maps() {
            let start = Instant::now();
            let level = Level::built(&romfs, game, map, child, &BTreeMap::new()).unwrap();
            let read = ms(start);
            let start = Instant::now();
            let level = level.with_floors(&romfs, &[]).unwrap();
            let floors = ms(start);
            let start = Instant::now();
            let sight = Sight::physical(&romfs, &level).unwrap();
            let seen = ms(start);
            let things: Vec<_> = (level.placed.iter())
                .filter(|p| p.hash.is_some())
                .map(|p| (p, body::body(&romfs, &p.name, p.pose.scale).unwrap_or(None)))
                .collect();
            let start = Instant::now();
            let chosen: Vec<_> = (things.iter())
                .map(|(p, body)| stand::choose(&sight, p, p.pose.at, *body))
                .collect();
            let chose = ms(start);
            let age = if child { "child" } else { "adult" };
            println!(
                "{map} {age}: read {read} ms, floors {floors} ms, sight {seen} ms, \
                 choose {chose} ms for {}, {} faces from {:?}, {} wall triangles",
                things.len(),
                level.mesh.faces.len(),
                level.floors,
                (level.walls.solid.iter().chain(&level.walls.air))
                    .map(|w| w.triangles.len())
                    .sum::<usize>(),
            );
            for (sum, took) in sums.iter_mut().zip([read, floors, seen, chose, 1]) {
                *sum += took;
            }
            let Some(folder) = &folder else {
                continue;
            };
            let mut hasher = DefaultHasher::new();
            let mesh = &level.mesh;
            for v in &mesh.vertices {
                v.map(f32::to_bits).hash(&mut hasher);
            }
            for f in &mesh.faces {
                (f.start_edge, f.edges).hash(&mut hasher);
            }
            for e in &mesh.edges {
                (e.a, e.b, e.across).hash(&mut hasher);
            }
            (level.floors, &level.terrain).hash(&mut hasher);
            let mut text = format!(
                "level {:016x}: {} vertices, {} faces, {} edges, floors from {:?}, {} on terrain\n",
                hasher.finish(),
                mesh.vertices.len(),
                mesh.faces.len(),
                mesh.edges.len(),
                level.floors,
                level.terrain.iter().filter(|t| **t).count(),
            );
            let graph = sight.graph();
            let arcs: usize = graph.arcs.iter().map(Vec::len).sum();
            writeln!(text, "graph: {arcs} arcs").unwrap();
            for ((p, _), chosen) in things.iter().zip(&chosen) {
                writeln!(text, "{} {:?}: {chosen:?}", p.name, p.hash).unwrap();
            }
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join(format!("{map}-{age}.txt")), text).unwrap();
        }
        let [read, floors, seen, chose, maps] = sums;
        println!(
            "{maps} maps: read {read} ms, floors {floors} ms, sight {seen} ms, choose {chose} ms"
        );
    }
}
