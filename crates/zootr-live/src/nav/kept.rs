//! What a warp builds of a map that stays the same from one warp to the
//! next: each level with its collision floors, by map, Link's age and
//! the flags its waters show by. Building a level took 8 s (release) to
//! 14 s (dev) a warp in Kakariko Village (Mac, 2026-12-03), and the app
//! warps there again and again.
//!
//! The verdict after a warp ([`super::bounds::read`]) reads the same map's
//! level, so it asks for it here too: a map whose water flags all read off
//! is keyed as one with no flag at all ([`floored_off`]), and the verdict
//! judges the level the warp just built instead of building its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use ounce_formats::Romfs;

use super::Level;
use crate::dev::Dev;
use crate::dev::timing::timed;
use crate::live::Memory;
use crate::warp::{self, Placement};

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
    game: PathBuf,
    map: String,
    child: bool,
    /// Only the waters' flags that are set: a map whose waters all read off
    /// is keyed as one with none, since [`Level::built`] gives them the same
    /// waters either way ([`floored_off`]).
    flags: BTreeMap<String, bool>,
}

impl Key {
    fn of(game: &Path, map: &str, child: bool, flags: BTreeMap<String, bool>) -> Self {
        Self {
            game: game.into(),
            map: map.to_owned(),
            child,
            flags: flags.into_iter().filter(|(_, set)| *set).collect(),
        }
    }
}

/// A few maps' levels: a map and its neighbours, both ages.
static LEVELS: Kept<Key, Level> = Kept::new(4);

/// A few maps' placements, by the dump and the map: read from the map's
/// files, which never change while the dump stays.
static PLACED: Kept<(PathBuf, String), Vec<Placement>> = Kept::new(4);

/// The placements of `map` in `game`'s dump: `read` once, then kept.
fn placements(
    game: &Path,
    map: &str,
    read: impl FnOnce() -> Result<Vec<Placement>>,
) -> Result<Arc<Vec<Placement>>> {
    PLACED.get((game.into(), map.to_owned()), read)
}

/// [`Level::read`] with its collision floors ([`Level::with_floors`]),
/// built once per map, age and waters.
pub fn floored<M: Memory>(dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Arc<Level>> {
    let state = dev.state()?;
    let read = || warp::placements_in(romfs, &state.map);
    let placed = timed("placements", || placements(game, &state.map, read))?;
    let flags = timed("water flags", || super::water_flags(dev, &placed));
    let key = Key::of(game, &state.map, state.child, flags);
    let (map, child, flags) = (key.map.clone(), key.child, key.flags.clone());
    LEVELS.get(key, || {
        Level::built(romfs, game, &map, child, &flags)?.with_floors(romfs, &[])
    })
}

/// [`floored`] for `map` as a child or not, every water flag taken as not
/// set: the level a verdict reads, kept under the same key a warp beside a
/// check used when none of that map's water flags was set. So the verdict
/// after a warp judges the level the warp just built, instead of building
/// it again.
pub fn floored_off(romfs: &Romfs, game: &Path, map: &str, child: bool) -> Result<Arc<Level>> {
    LEVELS.get(Key::of(game, map, child, BTreeMap::new()), || {
        Level::built(romfs, game, map, child, &BTreeMap::new())?.with_floors(romfs, &[])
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

    #[test]
    fn a_maps_placements_are_read_from_the_dump_once() {
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            Ok(vec![])
        };
        let game = Path::new("FakePlacements.dump");
        placements(game, "FakeVillage_Child", read).unwrap();
        placements(game, "FakeVillage_Child", read).unwrap();
        assert_eq!(reads.get(), 1, "the second call read nothing");
        placements(game, "FakeField_Child", read).unwrap();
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
        let game = Path::new("Fake.dump");
        let map = "FakeVillage_Child";
        let off = Key::of(game, map, true, flags(&[("FakeWaterFlag", false)]));
        assert_eq!(off, Key::of(game, map, true, flags(&[])));
        assert_ne!(
            off,
            Key::of(game, map, true, flags(&[("FakeWaterFlag", true)]))
        );
        assert_ne!(off, Key::of(game, "FakeVillage_Adult", true, flags(&[])));
        assert_ne!(off, Key::of(Path::new("Other.dump"), map, true, flags(&[])));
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
        let (game, map) = (Path::new("Fake.dump"), "FakeVillage_Child");
        let warped = get(Key::of(
            game,
            map,
            true,
            flags(&[("FakeWaterFlag", false), ("FakeOtherFlag", false)]),
        ));
        assert_eq!(get(Key::of(game, map, true, flags(&[]))), warped);
        assert_eq!(made.get(), 1, "the verdict reuses the warp's level");
        get(Key::of(game, map, true, flags(&[("FakeWaterFlag", true)])));
        assert_eq!(made.get(), 2, "a set flag is its own level");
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
    /// with no game: how long each phase takes, and how long a second graph
    /// of the same level takes once the level has kept what the first worked
    /// out. With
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
        let folder = std::env::var_os("ZOOTR_WARP_DIGEST").map(PathBuf::from);
        let mut sums = [0; 6];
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
            let start = Instant::now();
            let kept = level.graph();
            let again = ms(start);
            std::hint::black_box(&kept);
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
                 graph again {again} ms, choose {chose} ms for {}, {} faces from {:?}, \
                 {} wall triangles",
                things.len(),
                level.mesh.faces.len(),
                level.floors,
                (level.walls.solid.iter().chain(&level.walls.air))
                    .map(|w| w.triangles.len())
                    .sum::<usize>(),
            );
            for (sum, took) in sums.iter_mut().zip([read, floors, seen, again, chose, 1]) {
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
        let [read, floors, seen, again, chose, maps] = sums;
        println!(
            "{maps} maps: read {read} ms, floors {floors} ms, sight {seen} ms, \
             graph again {again} ms, choose {chose} ms"
        );
    }
}
