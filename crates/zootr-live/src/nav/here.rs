//! Where Link is, read from the running game: the level of the map he's in,
//! what he holds, and whether he stands in bounds (`zootr dev where`). What
//! judges them works offline ([`zootr_derive::nav::bounds`], [`zootr_derive::nav::kept`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::moved;
use crate::dev::timing::timed;
use crate::dev::{Dev, State, evidence};
use crate::live::Memory;
use zootr_derive::nav::bounds::{Reader, Verdict, Where};
use zootr_derive::nav::{Level, kept, kinds, route};
use zootr_game::placed;
use zootr_game::placed::Placement;
use zootr_logic::rules::Have;

/// How far Link moves between two reads [`TICK`] apart once he's still,
/// in m.
const STILL: f32 = 0.05;
const TICK: Duration = Duration::from_millis(100);
/// How long a warp's fall or float may take before he's read anyway.
pub(crate) const SETTLE: Duration = Duration::from_secs(3);

/// The map the running game is in, its waters by the game's flags: the
/// Water Temple's levels.
pub fn level<M: Memory>(dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Level> {
    let state = dev.state()?;
    let placed = placed::placements_in(romfs, &state.map)?;
    let flags = water_flags(dev, &placed);
    Level::built(romfs, game, &state.map, state.child, &flags)
}

/// Each flag a water of `placed` shows by, and whether the running game
/// has it set: all of them in one read of the game. Read one by one, each
/// flag not met before cost its own look through every table the game
/// keeps its values in.
fn water_flags<M: Memory>(dev: &Dev<M>, placed: &[Placement]) -> BTreeMap<String, bool> {
    let flags: BTreeSet<&str> = (placed.iter())
        .filter(|p| kinds::water(&p.name))
        .filter_map(|p| Some(p.presence.as_ref()?.flag.as_str()))
        .collect();
    if flags.is_empty() {
        return BTreeMap::new();
    }
    let flags: Vec<&str> = flags.into_iter().collect();
    let hashes: Result<Vec<u32>> = flags.iter().map(|f| crate::live::hash(f)).collect();
    live_set(
        &flags,
        hashes.and_then(|h| crate::live::flags(dev.game(), dev.global(), &h)),
    )
}

/// Whether each of `flags` is set, by a live `read` of them in their
/// order. A failed read counts them all as not set, with a warning, so
/// the waters still build.
fn live_set(flags: &[&str], read: Result<Vec<bool>>) -> BTreeMap<String, bool> {
    let read = read
        .inspect_err(|e| log::warn!("reading the waters' flags, taken as not set: {e:#}"))
        .unwrap_or_default();
    let set = |i: usize| read.get(i) == Some(&true);
    (flags.iter().enumerate())
        .map(|(i, flag)| ((*flag).to_owned(), set(i)))
        .collect()
}

/// [`level`] with its collision floors ([`Level::with_floors`]),
/// built once per map, age and waters.
pub fn floored<M: Memory>(dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Arc<Level>> {
    floored_in(dev, &dev.state()?, romfs, game)
}

/// [`floored`], for the map and age in `state`, read before.
pub fn floored_in<M: Memory>(
    dev: &Dev<M>,
    state: &State,
    romfs: &Romfs,
    game: &Path,
) -> Result<Arc<Level>> {
    let read = || placed::placements_in(romfs, &state.map);
    let placed = timed("placements", || kept::placements(game, &state.map, read))?;
    let flags = timed("water flags", || water_flags(dev, &placed));
    kept::floored(romfs, game, &state.map, state.child, flags)
}

/// The level a walk from Link goes over, to where `goal` says it ends there:
/// [`level`], else [`floored`] when only its collision floors join the
/// two, else [`level`] again, for its own reason. Of 98 walks the navmesh
/// had no route for, the floors had one for 31 (the player runs of December
/// 2026).
pub fn routed<M: Memory>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    goal: impl Fn(&Level) -> Result<[f32; 3]>,
) -> Result<Arc<Level>> {
    let link = dev.link()?;
    joining(
        Arc::new(level(dev, romfs, game)?),
        || floored(dev, romfs, game),
        |level| Ok(route::plan(&level.graph(), link, goal(level)?).is_ok()),
    )
}

/// `plain` when it `joins` the two ends of a walk or nothing does, else
/// `floored`, built only then: Kakariko Village's took 8 s.
fn joining(
    plain: Arc<Level>,
    floored: impl FnOnce() -> Result<Arc<Level>>,
    joins: impl Fn(&Level) -> Result<bool>,
) -> Result<Arc<Level>> {
    if joins(&plain)? {
        return Ok(plain);
    }
    let floored = floored()?;
    Ok(match joins(&floored)? {
        true => floored,
        false => plain,
    })
}

/// What Link holds in the running game, as logic counts items: each actor
/// of the inventory grid whose held value is set, and the tiers below it.
/// Every item is read in one request.
fn held<M: Memory>(dev: &Dev<M>, reader: &Reader) -> Result<Have> {
    let key = zootr_game::gamedata::held_key(reader.gamedata())?;
    let items = zootr_ids::grid::held();
    let keys: Vec<_> = items.iter().map(|h| key(h.actor.get())).collect();
    let held = crate::live::nonzero(dev.game(), dev.global(), &keys)?;
    let mut have = Have::default();
    for (h, on) in items.into_iter().zip(held) {
        if on && !h.ammo {
            have.add(h.actor.get());
            zootr_ids::grid::below(h.actor)
                .iter()
                .for_each(|a| have.add(a.get()));
        }
    }
    Ok(have)
}

/// `dev where`: the verdict on where Link stands in the running game.
pub fn read<M: Memory>(dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Where> {
    judged(dev, &Reader::new(romfs.clone(), game)?)
}

/// [`read`], with what `reader` read before.
pub fn judged<M: Memory>(dev: &Dev<M>, reader: &Reader) -> Result<Where> {
    let at = settled(dev)?;
    judged_at(dev, reader, &dev.state()?, at)
}

/// The verdict on Link at `at` holding what he holds now, in the map and at
/// the age `state` says. Its
/// waters are the ones the game's flags show now: the pool in Zora's Domain
/// is there only with one set.
pub fn judged_at<M: Memory>(
    dev: &Dev<M>,
    reader: &Reader,
    state: &State,
    at: [f32; 3],
) -> Result<Where> {
    let have = timed("held", || held(dev, reader))?;
    let (romfs, game) = reader.files();
    let level = floored_in(dev, state, romfs, game)?;
    let judged = reader.judged(&level, &have, at)?;
    // Only then: it reads every live actor and the map's files.
    if !matches!(judged.verdict, Verdict::OutOfBounds(_)) {
        return Ok(judged);
    }
    let (mut now, absent) = evidence::now(dev, romfs, &state.map, level.placed.clone())?;
    now.retain(|p| p.hash.is_some_and(|h| !absent.contains(&h)));
    moved::on_moved(romfs, judged, &level.placed, now, at)
}

/// Where Link stands once he's still: a warp sets him down over the
/// floor or the water and he falls or floats from there, so the spot
/// asked for isn't where he ends. Two reads [`TICK`] apart within
/// [`STILL`] of each other, or the last read after [`SETTLE`].
pub fn settled<M: Memory>(dev: &Dev<M>) -> Result<[f32; 3]> {
    let start = Instant::now();
    let mut at = dev.link()?;
    loop {
        std::thread::sleep(TICK);
        let now = dev.link()?;
        if dist(at, now) <= STILL || start.elapsed() >= SETTLE {
            return Ok(now);
        }
        at = now;
    }
}

/// A command's answer, with the verdict on where Link stands after it
/// when that isn't in bounds, or the command asked for it.
#[derive(Serialize)]
pub struct Followed<T> {
    #[serde(flatten)]
    pub report: T,
    #[serde(rename = "where", skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
}

impl<T: fmt::Display> fmt::Display for Followed<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.report)?;
        match &self.verdict {
            Some(verdict) => write!(f, "\n{verdict}"),
            None => Ok(()),
        }
    }
}

/// `report` with the verdict after it when that isn't in bounds, or
/// `always`. A failed read is said, not an error: the command already ran.
pub fn after<M: Memory, T>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    report: T,
    always: bool,
) -> Followed<T> {
    let verdict = timed("where", || match read(dev, romfs, game) {
        Ok(w) if w.verdict.is_in() && !always => None,
        Ok(w) => Some(w.verdict),
        Err(e) => Some(unread(&e)),
    });
    Followed { report, verdict }
}

/// The verdict when where Link stands couldn't be read: said, not an
/// error, after a command that already ran.
pub fn unread(e: &anyhow::Error) -> Verdict {
    Verdict::Unknown(format!("where: {e:#}"))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_failed_live_read_counts_as_not_set() {
        let flags = ["FakeFlag", "FakeOtherFlag"];
        let set = |read| live_set(&flags, read).into_values().collect::<Vec<bool>>();
        assert_eq!(set(Ok(vec![true, false])), [true, false]);
        assert_eq!(set(Ok(vec![false, true])), [false, true]);
        assert_eq!(set(Err(anyhow::anyhow!("no game"))), [false, false]);
    }

    #[test]
    fn a_walk_goes_over_the_collision_floors_only_where_they_alone_join_it() {
        use zootr_derive::nav::fixture::{mesh, quad};
        let level = |map| {
            Arc::new(Level::new(
                map,
                mesh(&[quad(0.0, 0.0, 1.0, 1.0, 0.0)]),
                vec![],
            ))
        };
        // The map walked over, and whether its floors were built.
        let walked = |plain: bool, floors: bool| {
            let mut built = false;
            let floored = || {
                built = true;
                Ok(level("FakeFloored"))
            };
            let joins = |l: &Level| {
                Ok(if l.map == "FakeFloored" {
                    floors
                } else {
                    plain
                })
            };
            let map = joining(level("FakePlain"), floored, joins)
                .unwrap()
                .map
                .clone();
            (map, built)
        };
        assert_eq!(walked(true, true), ("FakePlain".to_owned(), false));
        assert_eq!(walked(false, true), ("FakeFloored".to_owned(), true));
        assert_eq!(walked(false, false), ("FakePlain".to_owned(), true));
    }

    fn gone() -> crate::nav::went::Gone {
        use crate::nav::went::{Done, Gone, Reason, Went};
        Gone {
            went: Went {
                result: Done::GaveUp,
                reason: Some(Reason::NoRoute),
                secs: 3.1,
                legs: 2,
                left: Some(4.5),
            },
            breach: None,
            used: None,
            climb: false,
        }
    }

    fn moved() -> crate::nav::shove::Moved {
        use crate::nav::shove::{Contact, Moved};
        Moved {
            hour: 3,
            secs: 1.5,
            expected: 4.0,
            moved: 0.1,
            contact: Contact::Free,
            link: [1.0, 2.0, 3.0],
            on_mesh: true,
            there: None,
        }
    }

    const GONE_TEXT: &str = "gave up (no route), 3.1 s, 2 legs, 4.5 m left";
    const MOVED_TEXT: &str =
        "3:00 for 1.5 s: free, moved 0.1 of 4.0 m, now at 1.0,2.0,3.0, on the mesh";
    /// Each answer's JSON as the old route printed it with a verdict:
    /// parsed back, so with sorted keys.
    const GONE_OLD: &str =
        r#"{"left":4.5,"legs":2,"reason":"no route","result":"gave up","secs":3.1,"where":WHERE}"#;
    const MOVED_OLD: &str = r#"{"expected":4.0,"hour":3,"link":[1.0,2.0,3.0],"moved":0.1,"on_mesh":true,"secs":1.5,"there":null,"verdict":"free","where":WHERE}"#;

    fn followed<T>(report: T, verdict: Option<Verdict>) -> Followed<T> {
        Followed { report, verdict }
    }

    /// `report` after each verdict, as text and as JSON, and the JSON the
    /// old route printed, with its `WHERE` filled in.
    fn check<T: Serialize + fmt::Display>(
        make: impl Fn() -> T,
        text: &str,
        old: &str,
        json: [&str; 3],
    ) {
        let verdicts = [
            (Verdict::InBounds, "in bounds", r#"{"verdict":"in_bounds"}"#),
            (
                Verdict::OutOfBounds("in the abyss".into()),
                "out of bounds (in the abyss)",
                r#"{"verdict":"out_of_bounds","why":"in the abyss"}"#,
            ),
            (
                Verdict::Unknown("where: no game".into()),
                "unknown (where: no game)",
                r#"{"verdict":"unknown","why":"where: no game"}"#,
            ),
        ];
        for ((verdict, line, tag), json) in verdicts.into_iter().zip(json) {
            let answer = followed(make(), Some(verdict));
            assert_eq!(answer.to_string(), format!("{text}\n{line}"));
            let printed = serde_json::to_string(&answer).unwrap();
            assert_eq!(printed, json);
            let old: serde_json::Value = serde_json::from_str(&old.replace("WHERE", tag)).unwrap();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&printed).unwrap(),
                old
            );
        }
        // With no verdict to show, the answer alone, byte for byte.
        let alone = followed(make(), None);
        assert_eq!(alone.to_string(), text);
        assert_eq!(
            serde_json::to_string(&alone).unwrap(),
            serde_json::to_string(&make()).unwrap()
        );
    }

    #[test]
    fn a_walk_and_a_push_take_the_verdict_after_them_in_text_and_json() {
        check(
            gone,
            GONE_TEXT,
            GONE_OLD,
            [
                r#"{"result":"gave up","reason":"no route","secs":3.1,"legs":2,"left":4.5,"where":{"verdict":"in_bounds"}}"#,
                r#"{"result":"gave up","reason":"no route","secs":3.1,"legs":2,"left":4.5,"where":{"verdict":"out_of_bounds","why":"in the abyss"}}"#,
                r#"{"result":"gave up","reason":"no route","secs":3.1,"legs":2,"left":4.5,"where":{"verdict":"unknown","why":"where: no game"}}"#,
            ],
        );
        check(
            moved,
            MOVED_TEXT,
            MOVED_OLD,
            [
                r#"{"hour":3,"secs":1.5,"expected":4.0,"moved":0.1,"verdict":"free","link":[1.0,2.0,3.0],"on_mesh":true,"there":null,"where":{"verdict":"in_bounds"}}"#,
                r#"{"hour":3,"secs":1.5,"expected":4.0,"moved":0.1,"verdict":"free","link":[1.0,2.0,3.0],"on_mesh":true,"there":null,"where":{"verdict":"out_of_bounds","why":"in the abyss"}}"#,
                r#"{"hour":3,"secs":1.5,"expected":4.0,"moved":0.1,"verdict":"free","link":[1.0,2.0,3.0],"on_mesh":true,"there":null,"where":{"verdict":"unknown","why":"where: no game"}}"#,
            ],
        );
    }

    /// The maps a first warp is timed in, each with Link a child or not:
    /// overworld and dungeons, both ages.
    fn timed_maps() -> Vec<(&'static str, bool)> {
        use zootr_game::known::map;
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
        use zootr_derive::nav::bounds::Sight;

        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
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
                .map(|(p, body)| stand::choose(&sight, p, p.pose.at, *body, None))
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
