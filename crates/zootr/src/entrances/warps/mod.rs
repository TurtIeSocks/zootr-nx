//! Warp songs and owls (total entrance shuffle spec, stage 6): where each
//! warp song and each of Kaepora Gaebora's rides lands. Ship's Shuffle Warp
//! Songs and Shuffle Owl Drops, on the arrival points spawns roll from.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{SpawnPool, Spawns, Start};

use crate::known::{Name, field, flow};
use crate::rng::Rng;
use crate::world::Era;

/// One of Kaepora Gaebora's rides.
pub struct Owl {
    /// His flow, which the ride's map change is in.
    pub flow: &'static Name,
    /// The word its `[[ride]]` names it by, and its key in [`Warps::owls`].
    pub ride: &'static str,
    /// What the spoiler calls it.
    label: &'static str,
}

/// The summit's ride, then the lake's.
pub const OWLS: [Owl; 2] = [
    Owl {
        flow: flow::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL,
        ride: "summit",
        label: "Death Mountain owl",
    },
    Owl {
        flow: flow::NPC_KAEPORA_LAKE_HYLIA,
        ride: "lake",
        label: "Lake Hylia owl",
    },
];

/// One warp song.
pub(crate) struct Song {
    /// Its pad's spot, its key in [`Warps::songs`].
    pub(crate) pad: &'static Name,
    /// Its vanilla prompt's label in the warp songs' text.
    pub(crate) asks: &'static str,
    /// What the spoiler calls it.
    label: &'static str,
}

pub(crate) const SONGS: [Song; 6] = [
    song(field::FOREST_MINUET, "Talk_02", "Minuet of Forest"),
    song(field::FIRE_BOLERO, "Talk_03", "Bolero of Fire"),
    song(field::WATER_SERENADE, "Talk_04", "Serenade of Water"),
    song(field::SPIRIT_REQUIEM, "Talk_05", "Requiem of Spirit"),
    song(field::SHADOW_NOCTURNE, "Talk_06", "Nocturne of Shadow"),
    song(field::LIGHT_PRELUDE, "Talk_07", "Prelude of Light"),
];

const fn song(pad: &'static Name, asks: &'static str, label: &'static str) -> Song {
    Song { pad, asks, label }
}

/// Where one warp song lands, for each age. Both share the spot, which the
/// song's flow passes once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Landing {
    pub child: Start,
    pub adult: Start,
}

impl Landing {
    pub fn of(&self, era: Era) -> &Start {
        match era {
            Era::Child => &self.child,
            Era::Adult => &self.adult,
        }
    }
}

/// Each rolled warp song, by its pad's spot (`ForestMinuet`), and each
/// rolled owl, by its ride's word. One left out lands where it always does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warps {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub songs: BTreeMap<String, Landing>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub owls: BTreeMap<String, Start>,
}

impl Warps {
    pub fn is_vanilla(&self) -> bool {
        self.songs.is_empty() && self.owls.is_empty()
    }

    /// Roll each kind `songs` and `owls` turn on, from `pool`, each in an
    /// area no spawn of `spawns` (when they roll) nor another warp lands
    /// in, as Ship keeps two one-way entrances out of one area. A kind with
    /// no target left keeps its vanilla landing.
    pub fn roll(
        pool: &SpawnPool,
        rng: &mut Rng,
        (songs, owls): (bool, bool),
        spawns: Option<&Spawns>,
    ) -> Self {
        let mut taken: BTreeSet<String> = (spawns.into_iter())
            .flat_map(|s| Era::BOTH.map(|e| s.of(e).area().to_owned()))
            .collect();
        let mut out = Self::default();
        if songs {
            let targets = song_targets(pool);
            for song in SONGS.map(|s| s.pad) {
                let Some(landing) = pick(pool, rng, &targets, &taken, |l| &l.child) else {
                    break;
                };
                taken.insert(landing.child.area().to_owned());
                out.songs.insert(song.get().to_owned(), landing);
            }
        }
        if owls {
            let targets = owl_targets(pool);
            for owl in OWLS {
                let Some(start) = pick(pool, rng, &targets, &taken, |s| s) else {
                    break;
                };
                taken.insert(start.area().to_owned());
                out.owls.insert(owl.ride.to_owned(), start);
            }
        }
        out
    }

    /// The spoiler's rows: each rolled song, then each owl, with where it
    /// lands.
    pub fn rows(&self) -> impl Iterator<Item = (String, String)> + '_ {
        let songs = SONGS.iter().filter_map(|song| {
            let to = self.songs.get(song.pad.get())?;
            Some((song.label.to_owned(), to.child.name.clone()))
        });
        let owls = (OWLS.iter())
            .filter_map(|owl| Some((owl.label.to_owned(), self.owl(owl.ride)?.name.clone())));
        songs.chain(owls)
    }

    /// Where `song` (its pad's spot) lands for `era`, when it rolled.
    pub fn song(&self, song: &str, era: Era) -> Option<&Start> {
        self.songs.get(song).map(|l| l.of(era))
    }

    /// Where `owl` (its ride's word) lands, when it rolled.
    pub fn owl(&self, owl: &str) -> Option<&Start> {
        self.owls.get(owl)
    }
}

/// Each arrival point both ages' maps of one area hold under one spot, so
/// one `NextStartPos` serves both.
fn song_targets(pool: &SpawnPool) -> Vec<Landing> {
    let of = |era: Era| pool.starts().iter().filter(move |(e, _)| *e == era);
    of(Era::Child)
        .filter_map(|(_, child)| {
            let adult =
                of(Era::Adult).find(|(_, a)| a.area() == child.area() && a.spot == child.spot);
            adult.map(|(_, adult)| Landing {
                child: child.clone(),
                adult: adult.clone(),
            })
        })
        .collect()
}

/// Each child arrival point but the Temple of Time's pad, as Ship keeps an
/// owl out of the temple: owls fly a child only.
fn owl_targets(pool: &SpawnPool) -> Vec<Start> {
    (pool.starts().iter())
        .filter(|(e, s)| *e == Era::Child && s.spot != field::LIGHT_PRELUDE.get())
        .map(|(_, s)| s.clone())
        .collect()
}

/// One of `targets` at random, its area not `taken`: each region as likely
/// as another, then each target in it, as spawns roll.
fn pick<T: Clone>(
    pool: &SpawnPool,
    rng: &mut Rng,
    targets: &[T],
    taken: &BTreeSet<String>,
    start: impl Fn(&T) -> &Start,
) -> Option<T> {
    let mut by_region: BTreeMap<&str, Vec<&T>> = BTreeMap::new();
    for t in targets.iter().filter(|t| !taken.contains(start(t).area())) {
        by_region.entry(pool.region(start(t))).or_default().push(t);
    }
    let regions: Vec<Vec<&T>> = by_region.into_values().collect();
    if regions.is_empty() {
        return None;
    }
    let of = &regions[rng.below(regions.len() as u64) as usize];
    Some(of[rng.below(of.len() as u64) as usize].clone())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::entrances::Table;
    use crate::rules::Book;
    use crate::world::node_of;
    use ounce_romfs::Romfs;

    pub(crate) fn pool(romfs: &Romfs) -> SpawnPool {
        SpawnPool::read(romfs, &Table::read(romfs).unwrap(), &Book::load().unwrap()).unwrap()
    }

    #[test]
    fn each_song_and_owl_lands_in_an_area_of_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = pool(&romfs);
        for seed in 0..20 {
            let rng = &mut Rng::new(seed);
            let spawns = pool.roll(rng, &|_| true);
            let warps = Warps::roll(&pool, rng, (true, true), Some(&spawns));
            assert_eq!(warps.songs.len(), SONGS.len(), "seed {seed}");
            assert_eq!(warps.owls.len(), OWLS.len(), "seed {seed}");
            let mut areas: Vec<&str> = Era::BOTH.map(|e| spawns.of(e).area()).to_vec();
            for landing in warps.songs.values() {
                assert_eq!(landing.child.spot, landing.adult.spot, "seed {seed}");
                assert_eq!(landing.child.area(), landing.adult.area(), "seed {seed}");
                areas.push(landing.child.area());
            }
            for owl in warps.owls.values() {
                assert!(node_of(&owl.map).1.contains(&Era::Child), "{owl:?}");
                assert_ne!(owl.spot, field::LIGHT_PRELUDE.get());
                areas.push(owl.area());
            }
            let distinct: BTreeSet<&str> = areas.iter().copied().collect();
            assert_eq!(distinct.len(), areas.len(), "seed {seed}: {areas:?}");
        }
    }

    #[test]
    fn warps_left_off_roll_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let warps = Warps::roll(&pool(&romfs), &mut Rng::new(1), (false, false), None);
        assert!(warps.is_vanilla());
        let songs = Warps::roll(&pool(&romfs), &mut Rng::new(1), (true, false), None);
        assert!(songs.owls.is_empty() && songs.songs.len() == SONGS.len());
    }
}
