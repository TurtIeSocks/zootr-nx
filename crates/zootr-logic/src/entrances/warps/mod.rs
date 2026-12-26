//! Warp songs and owls (total entrance shuffle spec, stage 6): where each
//! warp song and each of Kaepora Gaebora's rides lands. Ship's Shuffle Warp
//! Songs and Shuffle Owl Drops, on the arrival points spawns roll from.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use anyhow::{Context, Result, ensure};

use super::{Shuffle, SpawnPins, SpawnPool, Spawns, Start, kebab};

use crate::known::{AreaName, FlowName, Name, actor, field};
use crate::rng::Rng;
use crate::world::Era;

/// One of Kaepora Gaebora's rides.
pub struct Owl {
    /// His flow, which the ride's map change is in.
    pub flow: &'static FlowName,
    /// The word its `[[ride]]` names it by, and its key in [`Warps::owls`].
    pub ride: &'static str,
    /// What the spoiler calls it.
    label: &'static str,
}

/// The summit's ride, then the lake's.
pub const OWLS: [Owl; 2] = [
    Owl {
        flow: actor::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL.flow(),
        ride: "summit",
        label: "Death Mountain owl",
    },
    Owl {
        flow: actor::NPC_KAEPORA_LAKE_HYLIA.flow(),
        ride: "lake",
        label: "Lake Hylia owl",
    },
];

/// One warp song.
pub struct Song {
    /// Its pad's spot, its key in [`Warps::songs`].
    pub pad: &'static Name,
    /// Its vanilla prompt's label in the warp songs' text.
    pub asks: &'static str,
    /// What the spoiler calls it.
    label: &'static str,
}

pub const SONGS: [Song; 6] = [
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
pub type Landing = Spawns;

/// Each rolled warp song, by its pad's spot (`ForestMinuet`), and each
/// rolled owl, by its ride's word. One left out lands where it always does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warps {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub songs: BTreeMap<String, Landing>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub owls: BTreeMap<String, Start>,
}

/// Where each rolled warp lands as an Archipelago world carries it, by
/// [`Start::public`]: a song by its pad's spot in kebab case, an owl by its
/// ride's word.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarpPins {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub songs: BTreeMap<String, SpawnPins>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub owls: BTreeMap<String, String>,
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
        shuffle: &Shuffle,
        spawns: Option<&Spawns>,
    ) -> Self {
        let mut taken: HashSet<AreaName> = (spawns.into_iter())
            .flat_map(|s| Era::BOTH.map(|e| s.of(e).area()))
            .collect();
        let mut out = Self::default();
        if shuffle.songs {
            let targets = song_targets(pool);
            for song in SONGS.map(|s| s.pad) {
                let Some(landing) = pick(pool, rng, &targets, &taken, |l| &l.child) else {
                    break;
                };
                taken.insert(landing.child.area());
                out.songs.insert(song.get().to_owned(), landing);
            }
        }
        if shuffle.owls {
            let targets = owl_targets(pool);
            for owl in OWLS {
                let Some(start) = pick(pool, rng, &targets, &taken, |s| s) else {
                    break;
                };
                taken.insert(start.area());
                out.owls.insert(owl.ride.to_owned(), start);
            }
        }
        out
    }

    /// Where each rolled warp lands, as an Archipelago seed carries it.
    pub fn pins(&self) -> WarpPins {
        WarpPins {
            songs: (self.songs.iter())
                .map(|(song, to)| (kebab(song), to.pins()))
                .collect(),
            owls: (self.owls.iter())
                .map(|(owl, to)| (owl.clone(), to.public()))
                .collect(),
        }
    }

    /// The landings `pins` names from `pool`, each a warp's that `shuffle`
    /// moves.
    pub fn pinned(pool: &SpawnPool, shuffle: &Shuffle, pins: &WarpPins) -> Result<Self> {
        ensure!(
            (shuffle.songs || pins.songs.is_empty()) && (shuffle.owls || pins.owls.is_empty()),
            "a warp that isn't shuffled is pinned"
        );
        let songs = pins.songs.iter().map(|(song, to)| {
            let known = SONGS.iter().find(|s| kebab(s.pad.get()) == *song);
            let known = known.with_context(|| format!("no warp song {song} to pin"))?;
            Ok((known.pad.get().to_owned(), pool.pinned(to)?))
        });
        let owls = pins.owls.iter().map(|(owl, to)| {
            let known = OWLS.iter().find(|o| o.ride == owl);
            known.with_context(|| format!("no owl {owl} to pin"))?;
            Ok((owl.clone(), pool.named(Era::Child, to)?))
        });
        Ok(Self {
            songs: songs.collect::<Result<_>>()?,
            owls: owls.collect::<Result<_>>()?,
        })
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
pub fn song_targets(pool: &SpawnPool) -> Vec<Landing> {
    let of = |era: Era| pool.starts().iter().filter(move |(e, _)| *e == era);
    of(Era::Child)
        .filter_map(|(_, child)| {
            let adult =
                of(Era::Adult).find(|(_, a)| a.spot == child.spot && a.area() == child.area());
            adult.map(|(_, adult)| Landing {
                child: child.clone(),
                adult: adult.clone(),
            })
        })
        .collect()
}

/// Each child arrival point but the Temple of Time's pad, as Ship keeps an
/// owl out of the temple: owls fly a child only.
pub fn owl_targets(pool: &SpawnPool) -> Vec<Start> {
    (pool.starts().iter())
        .filter(|(e, s)| *e == Era::Child && s.spot != field::LIGHT_PRELUDE.get())
        .map(|(_, s)| s.clone())
        .collect()
}

/// One of `targets` at random, its area not `taken`, as spawns roll.
fn pick<T: Clone>(
    pool: &SpawnPool,
    rng: &mut Rng,
    targets: &[T],
    taken: &HashSet<AreaName>,
    start: impl Fn(&T) -> &Start,
) -> Option<T> {
    let free = targets.iter().filter(|t| !taken.contains(&start(t).area()));
    pool.pick(rng, free, &start).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::fixture::pool;
    use crate::world::eras_of;

    /// A shuffle of the warps alone.
    fn warping(songs: bool, owls: bool) -> Shuffle {
        Shuffle {
            songs,
            owls,
            ..Shuffle::default()
        }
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
            let warps = Warps::roll(pool, rng, &warping(true, true), Some(&spawns));
            assert_eq!(warps.songs.len(), SONGS.len(), "seed {seed}");
            assert_eq!(warps.owls.len(), OWLS.len(), "seed {seed}");
            let mut areas: Vec<AreaName> = Era::BOTH.map(|e| spawns.of(e).area()).to_vec();
            for landing in warps.songs.values() {
                assert_eq!(landing.child.spot, landing.adult.spot, "seed {seed}");
                assert_eq!(landing.child.area(), landing.adult.area(), "seed {seed}");
                areas.push(landing.child.area());
            }
            for owl in warps.owls.values() {
                assert!(eras_of(&owl.map).contains(&Era::Child), "{owl:?}");
                assert_ne!(owl.spot, field::LIGHT_PRELUDE.get());
                areas.push(owl.area());
            }
            let distinct: HashSet<AreaName> = areas.iter().copied().collect();
            assert_eq!(distinct.len(), areas.len(), "seed {seed}: {areas:?}");
        }
    }

    #[test]
    fn pins_name_the_landings_they_came_from() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (pool, both) = (pool(&romfs), warping(true, true));
        let warps = Warps::roll(pool, &mut Rng::new(1), &both, None);
        let pins = warps.pins();
        assert_eq!(Warps::pinned(pool, &both, &pins).unwrap(), warps);
        let owls = warping(false, true);
        assert!(Warps::pinned(pool, &owls, &pins).is_err());
    }

    #[test]
    fn warps_left_off_roll_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let warps = Warps::roll(pool(&romfs), &mut Rng::new(1), &warping(false, false), None);
        assert!(warps.is_vanilla());
        let songs = Warps::roll(pool(&romfs), &mut Rng::new(1), &warping(true, false), None);
        assert!(songs.owls.is_empty() && songs.songs.len() == SONGS.len());
    }
}
