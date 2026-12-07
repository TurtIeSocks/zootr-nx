//! Spawn shuffle (spawn shuffle spec): where each age starts. A new file
//! boots at its age's start, and Warp (N64) takes Link back to it. Ship's
//! Shuffle Overworld Spawns, on the arrival points logic knows: exits'
//! arrivals, warp song pads, owl landings and the vanilla starts, on the
//! overworld's maps.

use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use ounce_formats::Romfs;
use serde::{Deserialize, Serialize};

use super::{Kind, Table, folder};
use crate::known::{field, flag, map};
use crate::logic::WARP_SONGS;
use crate::names::Names;
use crate::rng::Rng;
use crate::rules::Book;
use crate::world::{self, Era, NO_START_POS, node_of};

/// Where one age starts: a map, its arrival point, and what the warp and
/// the spoiler call it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub map: String,
    pub spot: String,
    /// Lands as a warp song does, on a spot no exit uses. Else as through
    /// an exit.
    pub warp: bool,
    /// "Link's house", or the area's name.
    pub name: String,
}

impl Start {
    /// As `MAP/SPOT`, the way `--spawn` names one.
    pub fn spawn(&self) -> String {
        format!("{}/{}", self.map, self.spot)
    }

    /// Its map's area, either era's copy.
    fn area(&self) -> &str {
        folder(&self.map)
    }
}

/// Each age's start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spawns {
    pub child: Start,
    pub adult: Start,
}

/// The vanilla starts: Link's bed, and the Prelude of Light's arrival in
/// the Temple of Time, as Ship's adult start.
const VANILLA: [(&str, &crate::known::Name, &crate::known::Name); 2] = [
    (
        "Link's house",
        map::KOKIRI_FOREST_CHILD,
        field::RETURN_FROM_DREAM_WORLD,
    ),
    ("the Temple of Time", map::MARKET_ADULT, flag::LIGHT_PRELUDE),
];

impl Default for Spawns {
    fn default() -> Self {
        let [child, adult] = VANILLA.map(|(name, map, spot)| Start {
            map: map.to_string(),
            spot: spot.to_string(),
            warp: true,
            name: name.into(),
        });
        Self { child, adult }
    }
}

impl Spawns {
    pub fn of(&self, era: Era) -> &Start {
        match era {
            Era::Child => &self.child,
            Era::Adult => &self.adult,
        }
    }

    pub fn is_vanilla(&self) -> bool {
        *self == Self::default()
    }
}

/// The starts a spawn can roll, each with the age it serves.
pub struct Pool(Vec<(Era, Start)>);

impl Pool {
    /// Every arrival point on an overworld map that an exit lands at, a
    /// warp song or an owl lands at, or a vanilla start is, for each age
    /// whose map it is. Never a dungeon's, a boss's or a minigame's.
    pub fn read(romfs: &Romfs, table: &Table, book: &Book) -> Result<Self> {
        // Each age's overworld maps: where its copy of an overworld exit
        // leads. Ganon's Castle's grounds are adult's alone, though their
        // map has no era.
        let overworld: BTreeSet<(Era, &str)> = (table.of_kind(Kind::Overworld))
            .flat_map(|i| Era::BOTH.map(|era| Some((era, table.exit(i).map(era)?))))
            .flatten()
            .collect();
        let exits = world::exits(romfs)?;
        let mut arrivals: BTreeSet<(Era, &str, &str, bool)> = (exits.iter())
            .filter(|e| e.to_start != NO_START_POS)
            .map(|e| (e.era, e.to.as_str(), e.to_start.as_str(), false))
            .collect();
        let rides = (book.rides.iter()).map(|r| (r.to.as_str(), r.lands.as_str()));
        let rides: BTreeSet<_> = rides.collect();
        // The bed is no flow's map change: the opening wakes Link there.
        let vanilla = VANILLA.iter().map(|(_, m, s)| (m.get(), s.get()));
        let destinations = crate::spawn::destinations(romfs)?;
        let warps = (destinations.iter())
            .filter_map(|d| d.split_once('/'))
            .filter(|&(map, spot)| {
                let song = WARP_SONGS.iter().any(|s| s.get() == spot);
                song || rides.contains(&(map, crate::logic::regions::spelled(spot).as_str()))
            });
        for (map, spot) in vanilla.chain(warps) {
            for era in node_of(map).1 {
                arrivals.insert((era, map, spot, true));
            }
        }
        let names = Names::load(romfs, std::iter::empty())?;
        let lands = crate::logic::landings(book, &exits)?;
        let mut out: Vec<(Era, Start)> = Vec::new();
        for (era, map, spot, warp) in arrivals {
            // An exit's arrival that's also a warp's lands as through the exit.
            let taken = out
                .iter()
                .any(|(e, s)| *e == era && s.map == map && s.spot == spot);
            // A child exit can land on an adult map (the fortress): never a
            // start for the age whose map it isn't.
            let own = node_of(map).1.contains(&era);
            // Nor a spot its live area map doesn't have.
            if !overworld.contains(&(era, map)) || !own || taken || !lands(map, spot) {
                continue;
            }
            let start = Start {
                map: map.into(),
                spot: spot.into(),
                warp,
                name: String::new(),
            };
            let name = name_of(&start, &names);
            out.push((era, Start { name, ..start }));
        }
        Ok(Self(out))
    }

    /// Each age's start, at random: its own age's, in an area the other's
    /// isn't, as Ship keeps two one-way entrances out of one scene.
    pub fn roll(&self, rng: &mut Rng) -> Result<Spawns> {
        let pick = |era: Era, rng: &mut Rng, not: Option<&str>| {
            let of: Vec<&Start> = (self.0.iter())
                .filter(|(e, s)| *e == era && Some(s.area()) != not)
                .map(|(_, s)| s)
                .collect();
            ensure!(!of.is_empty(), "no {era} start to roll");
            Ok(of[rng.below(of.len() as u64) as usize].clone())
        };
        let child = pick(Era::Child, rng, None)?;
        let adult = pick(Era::Adult, rng, Some(child.area()))?;
        Ok(Spawns { child, adult })
    }

    #[cfg(test)]
    pub(crate) fn starts(&self) -> &[(Era, Start)] {
        &self.0
    }

    /// Each age's start with the longest names, the most the table holds.
    #[cfg(test)]
    pub(crate) fn longest(&self) -> Spawns {
        let of = |era: Era| {
            let starts = self.0.iter().filter(|(e, _)| *e == era);
            let longest = starts.max_by_key(|(_, s)| s.map.len() + s.spot.len());
            longest.expect("a start for each age").1.clone()
        };
        Spawns {
            child: of(Era::Child),
            adult: of(Era::Adult),
        }
    }
}

/// What the warp's prompt and the spoiler call `start`: a vanilla start
/// by its own name, wherever it stands in either era, else its area.
fn name_of(start: &Start, names: &Names) -> String {
    let vanilla =
        (VANILLA.iter()).find(|(_, m, s)| folder(m.get()) == start.area() && s.get() == start.spot);
    match vanilla {
        Some((name, ..)) => (*name).into(),
        None => names.area(start.area()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::DUNGEONS;

    fn pool(romfs: &Romfs) -> Pool {
        Pool::read(romfs, &Table::read(romfs).unwrap(), &Book::load().unwrap()).unwrap()
    }

    fn has_map(pool: &Pool, era: Era, map: &str) -> bool {
        pool.starts().iter().any(|(e, s)| *e == era && s.map == map)
    }

    #[test]
    fn the_vanilla_spawns_are_the_bed_and_the_temple() {
        let s = Spawns::default();
        assert!(s.is_vanilla());
        assert_eq!(s.of(Era::Child).map, map::KOKIRI_FOREST_CHILD.get());
        assert_eq!(s.of(Era::Adult).spot, flag::LIGHT_PRELUDE.get());
        assert_eq!(s.child.name, "Link's house");
        assert_eq!(s.adult.name, "the Temple of Time");
    }

    #[test]
    fn the_pool_holds_the_vanilla_starts_and_no_dungeon() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        let has = |era, s: &Start| pool.starts().iter().any(|(e, p)| *e == era && p == s);
        let vanilla = Spawns::default();
        assert!(has(Era::Child, &vanilla.child), "the bed");
        assert!(has(Era::Adult, &vanilla.adult), "the Temple");
        let grounds = map::GANON_CASTLE.get();
        assert!(
            !has_map(&pool, Era::Child, grounds),
            "child at Ganon's Castle"
        );
        assert!(
            has_map(&pool, Era::Adult, grounds),
            "adult at Ganon's Castle"
        );
        for (era, s) in pool.starts() {
            assert!(node_of(&s.map).1.contains(era), "{era} {}", s.spawn());
            assert!(!s.name.is_empty(), "{}", s.spawn());
            let dungeon = DUNGEONS
                .iter()
                .any(|d| d.node.get() == s.map || d.boss.is_some_and(|b| b.get() == s.map));
            assert!(!dungeon, "{}", s.spawn());
        }
        // Both eras have a choice wide enough to need rolling.
        for era in Era::BOTH {
            let n = pool.starts().iter().filter(|(e, _)| *e == era).count();
            assert!(n > 20, "{era}: {n}");
        }
    }

    #[test]
    fn a_roll_gives_each_age_its_own_era_in_two_areas() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        for seed in 0..200 {
            let spawns = pool.roll(&mut Rng::new(seed)).unwrap();
            assert_ne!(spawns.child.area(), spawns.adult.area(), "seed {seed}");
            for era in Era::BOTH {
                let s = spawns.of(era);
                assert!(pool.starts().contains(&(era, s.clone())), "{seed}");
            }
            assert_eq!(spawns, pool.roll(&mut Rng::new(seed)).unwrap());
        }
    }
}
