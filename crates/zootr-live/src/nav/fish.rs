//! `dev fish`: land one pond fish, for fishsanity's live checks. Casts
//! from the shore at it, waits out the bite, strikes, reels, and says
//! which fish was landed: whichever bit, not only the one asked for.

use std::fmt;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::act;
use crate::checks::flat;
use crate::dev::Dev;
use crate::known::{actor, flag};
use crate::live::{self, Memory};
use crate::play::Input;

/// How long a fishing call casts, unless told otherwise.
pub const BUDGET: Duration = Duration::from_secs(600);

/// The pond's cast spots, the same at either age. The west one froze the
/// world twice (`research/fishing.md`), so it's left out.
const SHORE: [[f32; 3]; 5] = [
    [-56.0, 137.0, 505.0],
    [-75.0, 137.0, 486.0],
    [-75.0, 137.0, 529.0],
    [-66.0, 137.0, 527.0],
    [-86.0, 137.0, 527.0],
];
/// How far out a cast is best begun from: a far cast goes about 15 m.
const CAST_FROM: f32 = 12.0;
/// How long a fish stays on the lure before the strike. Fast fishing holds
/// a bite 600 frames, and a strike while it only nudges the lure misses.
const BITE: Duration = Duration::from_secs(2);
/// One reel: holding ZR draws a hooked fish in.
const REEL_MS: u64 = 5000;
/// How long one cast is worked before the next.
const CAST: Duration = Duration::from_secs(40);
/// How long a hooked fish is reeled before it counts as lost.
const FIGHT: Duration = Duration::from_secs(90);
/// How long an event may run while A is pressed through it.
const EVENT: Duration = Duration::from_secs(60);

/// What came of fishing.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Fished {
    /// A fish was landed: the one asked for, or another that bit first.
    /// `hash` is None for a fish landed again (its plain copy), which
    /// only the catch's size shows.
    Landed {
        hash: Option<u64>,
        target: bool,
        casts: u32,
    },
    /// No live fish has that placement on this map.
    NoFish,
    /// Fish came to the lure but none was hooked.
    NoBite { casts: u32 },
    /// A fish was hooked, then lost.
    Escaped { casts: u32 },
    /// An event that A doesn't move on.
    Event,
}

impl fmt::Display for Fished {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Fished::Landed {
                hash: Some(h),
                target: true,
                casts,
            } => {
                write!(f, "landed {h} after {casts} casts")
            }
            Fished::Landed {
                hash: Some(h),
                casts,
                ..
            } => {
                write!(f, "landed {h}, not the one asked for, after {casts} casts")
            }
            Fished::Landed {
                hash: None, casts, ..
            } => {
                write!(f, "landed a fish already landed, after {casts} casts")
            }
            Fished::NoFish => write!(f, "no fish: no live fish has that placement here"),
            Fished::NoBite { casts } => write!(f, "no bite in {casts} casts"),
            Fished::Escaped { casts } => write!(f, "escaped: hooked, then lost, in {casts} casts"),
            Fished::Event => write!(f, "event: one that A doesn't move on"),
        }
    }
}

/// Where a pond fish is, and the lure.
struct Water {
    fish: Option<[f32; 3]>,
    lure: Option<[f32; 3]>,
    link: [f32; 3],
}

/// Fish for placement `hash` until one is landed or `budget` runs out.
/// Rents the rod first when a cast leaves no lure. Stops at once when
/// `lost` says the turn is gone.
pub fn fish<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
    hash: u64,
    budget: Duration,
    lost: &dyn Fn() -> bool,
) -> Result<Fished> {
    let pond = crate::fish::find(romfs)?;
    let flags = (pond.iter())
        .map(|f| live::hash(&f.landed()))
        .collect::<Result<Vec<_>>>()?;
    let size_flag = live::hash(flag::MINI_GAME_FISHING_CATCH_FISH_SIZE.get())?;
    let was = live::bools(dev.game(), dev.global(), &flags)?;
    let size = live::value(dev.game(), dev.global(), size_flag)?;
    let landed = |casts| -> Result<Option<Fished>> {
        let now = live::bools(dev.game(), dev.global(), &flags)?;
        let new = (pond.iter().zip(now.iter().zip(&was))).find(|(_, (n, w))| **n && !**w);
        if let Some((f, _)) = new {
            let target = f.hash == hash;
            return Ok(Some(Fished::Landed {
                hash: Some(f.hash),
                target,
                casts,
            }));
        }
        let grew = live::value(dev.game(), dev.global(), size_flag)? != size;
        Ok(grew.then_some(Fished::Landed {
            hash: None,
            target: false,
            casts,
        }))
    };
    let start = Instant::now();
    let (mut casts, mut hooked, mut rented) = (0, false, false);
    while start.elapsed() < budget {
        held(lost)?;
        if !through(dev, input)? {
            return Ok(Fished::Event);
        }
        if let Some(done) = landed(casts)? {
            return Ok(done);
        }
        reel_empty(dev, input)?;
        let Some(at) = water(dev, hash)?.fish else {
            return Ok(Fished::NoFish);
        };
        dev.warp(shore(at))?;
        sleep(Duration::from_millis(1500));
        cast(dev, input, romfs, game, at)?;
        if water(dev, hash)?.lure.is_none() {
            anyhow::ensure!(!rented, "a cast left no lure, with the rod rented");
            rent(dev, input, romfs, game)?;
            rented = true;
            continue;
        }
        casts += 1;
        if work(dev, input, hash, lost)? {
            hooked = true;
            if let Some(done) = reel(dev, input, &landed, casts, lost)? {
                return Ok(done);
            }
        }
    }
    Ok(match hooked {
        true => Fished::Escaped { casts },
        false => Fished::NoBite { casts },
    })
}

/// Refuse to go on once the turn is lost: the game is someone else's.
fn held(lost: &dyn Fn() -> bool) -> Result<()> {
    anyhow::ensure!(!lost(), "lost the turn: stopped");
    Ok(())
}

/// The live fish of placement `hash`, the lure and Link.
fn water<M: Memory>(dev: &Dev<M>, hash: u64) -> Result<Water> {
    let near = dev.nearby(true)?.0;
    Ok(Water {
        fish: near.iter().find(|n| n.hash == Some(hash)).map(|n| n.at),
        lure: (near.iter().find(|n| n.name == actor::WEAPON_LURE.get())).map(|n| n.at),
        link: dev.link()?,
    })
}

/// The cast spot nearest [`CAST_FROM`] from `fish`.
fn shore(fish: [f32; 3]) -> [f32; 3] {
    let off = |s: &[f32; 3]| (flat(*s, fish) - CAST_FROM).abs();
    *SHORE
        .iter()
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .expect("spots")
}

/// How far `lure` lies off the line from `link` to `fish`, in metres,
/// signed: LLeft brings a positive one back, LRight a negative one (live).
fn side(link: [f32; 3], fish: [f32; 3], lure: [f32; 3]) -> f32 {
    let (ax, az) = (fish[0] - link[0], fish[2] - link[2]);
    let (bx, bz) = (lure[0] - link[0], lure[2] - link[2]);
    (ax * bz - az * bx) / ax.hypot(az).max(0.1)
}

/// Press A while an event plays. False if it outlasts [`EVENT`].
fn through<M: Memory, I: Input>(dev: &Dev<M>, input: &mut I) -> Result<bool> {
    let start = Instant::now();
    while dev.state()?.event {
        if start.elapsed() > EVENT {
            return Ok(false);
        }
        input.hold("A", 700)?;
        sleep(Duration::from_millis(1000));
    }
    Ok(true)
}

/// Reel a cast lure home with X.
fn reel_empty<M: Memory, I: Input>(dev: &Dev<M>, input: &mut I) -> Result<()> {
    for _ in 0..40 {
        let w = water(dev, 0)?;
        match w.lure {
            Some(lure) if flat(lure, w.link) > 1.0 => input.hold("X", 1000)?,
            _ => break,
        }
    }
    Ok(())
}

/// Face `at` and cast as far as the rod goes.
fn cast<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
    at: [f32; 3],
) -> Result<()> {
    let spot = format!("{},{},{}", at[0], at[1], at[2]);
    act::faced(dev, input, romfs, game, &spot.parse()?)?;
    input.hold("ZR", 1500)?;
    input.hold("ZR+X", 1000)?;
    sleep(Duration::from_millis(2500));
    Ok(())
}

/// Rent the rod from the fishman of Link's age.
fn rent<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
) -> Result<()> {
    let men = [
        actor::NPC_HYLIA_FISHMAN_001_CHILD,
        actor::NPC_HYLIA_FISHMAN_001_ADULT,
    ];
    let near = dev.nearby(false)?.0;
    let man = (near.iter())
        .find(|n| men.iter().any(|m| n.name == m.get()))
        .and_then(|n| n.hash);
    let man = man.ok_or_else(|| anyhow::anyhow!("no fishman here to rent the rod from"))?;
    act::used(dev, input, romfs, game, man)?;
    through(dev, input)?;
    Ok(())
}

/// Work one cast: steer the lure onto the fish, let it bite, strike.
/// Whether a fish was hooked.
fn work<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    hash: u64,
    lost: &dyn Fn() -> bool,
) -> Result<bool> {
    let end = Instant::now() + CAST;
    let mut on: Option<Instant> = None;
    while Instant::now() < end {
        held(lost)?;
        through(dev, input)?;
        let w = water(dev, hash)?;
        let (Some(fish), Some(lure)) = (w.fish, w.lure) else {
            return Ok(false);
        };
        // Drawn in past the fish: cast again.
        if flat(lure, w.link) < flat(fish, w.link) - 2.0 {
            return Ok(false);
        }
        let apart = flat(lure, fish);
        if apart > 1.5 {
            on = None;
            let off = side(w.link, fish, lure);
            match off.abs() > 0.8 {
                true => input.hold(if off > 0.0 { "LLeft" } else { "LRight" }, 200)?,
                false => input.hold("X", 700)?,
            }
        } else if apart > 0.6 {
            on = None;
            sleep(Duration::from_millis(300));
        } else if on.get_or_insert_with(Instant::now).elapsed() >= BITE {
            let from = flat(fish, w.link);
            input.hold("ZR", REEL_MS)?;
            let after = water(dev, hash)?;
            // Hooked only if the fish came in with the lure.
            let came = after.fish.is_some_and(|f| flat(f, after.link) < from - 1.0);
            if came {
                return Ok(true);
            }
            on = None;
        } else {
            sleep(Duration::from_millis(200));
        }
    }
    Ok(false)
}

/// Reel a hooked fish in until it lands or the lure comes home empty.
fn reel<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    landed: &impl Fn(u32) -> Result<Option<Fished>>,
    casts: u32,
    lost: &dyn Fn() -> bool,
) -> Result<Option<Fished>> {
    let end = Instant::now() + FIGHT;
    while Instant::now() < end {
        held(lost)?;
        if let Some(done) = landed(casts)? {
            return Ok(Some(done));
        }
        if dev.state()?.event {
            through(dev, input)?;
            continue;
        }
        let w = water(dev, 0)?;
        match w.lure {
            Some(lure) if flat(lure, w.link) > 1.0 => input.hold("ZR", REEL_MS)?,
            _ => return landed(casts),
        }
    }
    landed(casts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cast_begins_from_the_spot_nearest_twelve_metres() {
        let fish = [-56.0, 137.0, 517.0];
        assert_eq!(shore(fish), SHORE[0]);
    }

    #[test]
    fn a_lure_off_the_line_reads_signed_metres() {
        let (link, fish) = ([0.0, 0.0, 0.0], [0.0, 0.0, 10.0]);
        assert_eq!(side(link, fish, [-2.0, 0.0, 10.0]), 2.0);
        assert_eq!(side(link, fish, [2.0, 0.0, 10.0]), -2.0);
        assert_eq!(side(link, fish, [0.0, 0.0, 5.0]), 0.0);
    }

    #[test]
    fn a_landing_says_which_fish() {
        let other = Fished::Landed {
            hash: Some(7),
            target: false,
            casts: 3,
        };
        assert_eq!(
            other.to_string(),
            "landed 7, not the one asked for, after 3 casts"
        );
        let json = serde_json::to_string(&Fished::NoBite { casts: 2 }).unwrap();
        assert_eq!(json, r#"{"result":"no_bite","casts":2}"#);
    }
}
