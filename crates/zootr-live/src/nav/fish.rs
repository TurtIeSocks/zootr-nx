//! `dev fish`: land one pond fish, for fishsanity's live checks. Casts
//! from the shore at it, waits out the bite, strikes, reels, and says
//! which fish was landed: whichever bit, not only the one asked for.

use std::fmt;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::Result;
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::here;
use crate::dev::calm::calmly;
use crate::dev::stand::{self, Spot};
use crate::dev::{Dev, Near};
use crate::live::actors::is_link;
use crate::live::{self, Memory};
use crate::play::Input;
use zootr_game::known::{actor, flag, item};
use zootr_game::saved::RUPEES;
use zootr_game::warp::Side;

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
/// How long a fish stays on the lure before the strike: long enough that
/// it bites rather than nudges, short of the fishman's "not quick enough"
/// (live: a fish on the lure dragged it off within 0.6 s).
const BITE: Duration = Duration::from_millis(500);
/// One reel: holding ZR draws a hooked fish in.
const REEL_MS: u64 = 5000;
/// A lure farther out than any cast is the idle one the game keeps at the
/// world's origin while Link holds no rod.
const LINE: f32 = 30.0;
/// A lure this near Link is reeled in.
const REELED: f32 = 1.0;
/// Every pond fish's actor name starts so: the bass, the loach and their
/// fishsanity copies.
const FISH: &str = "Animal_Fish_";
/// How near the lure a fish is on it, in metres.
const ON: f32 = 0.6;
/// How long one cast is worked before the next.
const CAST: Duration = Duration::from_secs(40);
/// How long a hooked fish is reeled before it counts as lost.
const FIGHT: Duration = Duration::from_secs(90);
/// How long an event may run while A is pressed through it.
const EVENT: Duration = Duration::from_secs(60);
/// The wait before a request an event refused is asked again.
const BEAT: Duration = Duration::from_secs(1);

/// What came of fishing.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Fished {
    /// A fish was landed: the one asked for, or another that bit first.
    /// `hash` is None for a fish with no check (a plain bass, or one
    /// whose check was taken before), which only the catch's size shows.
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
                write!(f, "landed a fish with no check, after {casts} casts")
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
    near: Vec<Near>,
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
    let pond = zootr_edits::fish::find(romfs)?;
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
        ensure_ours(lost)?;
        if !through(dev, input, lost)? {
            return Ok(Fished::Event);
        }
        if let Some(done) = landed(casts)? {
            return Ok(done);
        }
        reel_empty(dev, input, lost)?;
        let Some(at) = water(dev, Some(hash))?.fish else {
            return Ok(Fished::NoFish);
        };
        let press = |i: &mut I| through(dev, i, lost);
        calm(input, lost, press, |i| cast(dev, i, at, lost))?;
        if water(dev, Some(hash))?.lure.is_none() {
            anyhow::ensure!(!rented, "a cast left no lure, with the rod rented");
            rent(dev, input, romfs, game, lost)?;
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
fn ensure_ours(lost: &dyn Fn() -> bool) -> Result<()> {
    anyhow::ensure!(!lost(), "lost the turn: stopped");
    Ok(())
}

/// [`calmly`], pressing on with `through` past an event that refuses `ask`:
/// the fishman's tips come up mid-cast, and the hook refuses every request
/// under them, even where Link stands.
fn calm<I, T>(
    input: &mut I,
    lost: &dyn Fn() -> bool,
    mut through: impl FnMut(&mut I) -> Result<bool>,
    mut ask: impl FnMut(&mut I) -> Result<T>,
) -> Result<T> {
    calmly(
        input,
        |i| {
            ensure_ours(lost)?;
            ask(i)
        },
        |i| {
            anyhow::ensure!(through(i)?, "an event outlasted {EVENT:?}");
            // The hook may refuse a beat after the event reads as over.
            sleep(BEAT);
            Ok(())
        },
    )
}

/// The live fish of placement `hash` if asked for, the lure and Link, from the
/// actor table alone: with the lure out, Link's update barely runs, so the
/// hook leaves its requests (even where he stands) unanswered.
fn water<M: Memory>(dev: &Dev<M>, hash: Option<u64>) -> Result<Water> {
    let near = dev.nearby_from([0.0; 3], true)?.0;
    let link = (near.iter())
        .find(|n| is_link(&n.name))
        .map(|n| n.at)
        .ok_or_else(|| anyhow::anyhow!("Link's actor isn't loaded"))?;
    let fish = hash.and_then(|h| near.iter().find(|n| n.hash == Some(h)));
    Ok(Water {
        fish: fish.map(|n| n.at),
        lure: lure(&near, link),
        link,
        near,
    })
}

/// The lure is still out from Link.
fn lure_out(w: &Water) -> bool {
    w.lure.is_some_and(|lure| flat(lure, w.link) > REELED)
}

/// How near the lure the nearest pond fish swims, in metres.
fn bite(near: &[Near], lure: [f32; 3]) -> f32 {
    (near.iter())
        .filter(|n| n.name.starts_with(FISH))
        .map(|n| flat(n.at, lure))
        .fold(f32::MAX, f32::min)
}

/// Where the lure on the line of Link at `link` is, if one is.
fn lure(near: &[Near], link: [f32; 3]) -> Option<[f32; 3]> {
    (near.iter())
        .find(|n| n.name == item::WEAPON_LURE.get() && flat(n.at, link) < LINE)
        .map(|n| n.at)
}

/// The cast spot nearest [`CAST_FROM`] from `fish`.
fn shore(fish: [f32; 3]) -> [f32; 3] {
    let off = |s: &[f32; 3]| (flat(*s, fish) - CAST_FROM).abs();
    *SHORE
        .iter()
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .expect("spots")
}

/// The yaw that faces Link at `from` toward `to`.
fn facing(from: [f32; 3], to: [f32; 3]) -> f32 {
    (to[0] - from[0]).atan2(to[2] - from[2])
}

/// How far `lure` lies off the line from `link` to `fish`, in metres,
/// signed: LLeft brings a positive one back, LRight a negative one (live).
fn side(link: [f32; 3], fish: [f32; 3], lure: [f32; 3]) -> f32 {
    let (ax, az) = (fish[0] - link[0], fish[2] - link[2]);
    let (bx, bz) = (lure[0] - link[0], lure[2] - link[2]);
    (ax * bz - az * bx) / ax.hypot(az).max(0.1)
}

/// Press A while an event plays. False if it outlasts [`EVENT`].
fn through<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    lost: &dyn Fn() -> bool,
) -> Result<bool> {
    let start = Instant::now();
    while dev.state()?.event {
        if start.elapsed() > EVENT {
            return Ok(false);
        }
        ensure_ours(lost)?;
        input.hold("A", 700)?;
        sleep(Duration::from_millis(1000));
    }
    Ok(true)
}

/// Reel a cast lure home with X.
fn reel_empty<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    lost: &dyn Fn() -> bool,
) -> Result<()> {
    for _ in 0..40 {
        ensure_ours(lost)?;
        let w = water(dev, None)?;
        if !lure_out(&w) {
            break;
        }
        input.hold("X", 1000)?;
    }
    Ok(())
}

/// From the shore spot for `at`, facing it, cast as far as the rod goes.
/// The warp turns Link: with the rod out, the stick walks him instead.
fn cast<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    at: [f32; 3],
    lost: &dyn Fn() -> bool,
) -> Result<()> {
    let from = shore(at);
    dev.warp_facing(from, Some(facing(from, at)))?;
    sleep(Duration::from_millis(1500));
    ensure_ours(lost)?;
    input.hold("ZR", 1500)?;
    ensure_ours(lost)?;
    input.hold("ZR+X", 1000)?;
    sleep(Duration::from_millis(2500));
    Ok(())
}

/// Rent the rod from the fishman of Link's age: warp to his front,
/// facing him, and press A until the fee is paid (his talk stops on a
/// choice, "Let's fish!" first). The nav map has no walk to him, and
/// from the far shore he isn't loaded, so he's looked up in the map.
fn rent<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
    lost: &dyn Fn() -> bool,
) -> Result<()> {
    let men = [
        actor::NPC_HYLIA_FISHMAN_001_CHILD,
        actor::NPC_HYLIA_FISHMAN_001_ADULT,
    ];
    let level = here::level(dev, romfs, game)?;
    let man = (level.placed.iter())
        .find(|p| men.iter().any(|m| p.name == m.get()))
        .and_then(|p| p.hash);
    let man = man.ok_or_else(|| anyhow::anyhow!("no fishman here to rent the rod from"))?;
    let rupees = || dev.read(RUPEES);
    let was = rupees()?;
    let front = Spot::Side(Side::Front);
    let press = |i: &mut I| through(dev, i, lost);
    calm(input, lost, press, |_| {
        stand::warp(dev, romfs, game, &man.into(), front)
    })?;
    sleep(Duration::from_millis(1500));
    let start = Instant::now();
    while rupees()? == was {
        anyhow::ensure!(start.elapsed() < EVENT, "the fishman's talk took no fee");
        ensure_ours(lost)?;
        input.hold("A", 200)?;
        sleep(Duration::from_millis(1000));
    }
    through(dev, input, lost)?;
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
        ensure_ours(lost)?;
        through(dev, input, lost)?;
        let w = water(dev, Some(hash))?;
        let (Some(fish), Some(lure)) = (w.fish, w.lure) else {
            return Ok(false);
        };
        // Drawn in past the fish: cast again.
        if flat(lure, w.link) < flat(fish, w.link) - 2.0 {
            return Ok(false);
        }
        // Any pond fish may bite: the one at the lure is struck for.
        let apart = flat(lure, fish).min(bite(&w.near, lure));
        if apart > 1.5 {
            on = None;
            let off = side(w.link, fish, lure);
            match off.abs() > 0.8 {
                true => input.hold(if off > 0.0 { "LLeft" } else { "LRight" }, 200)?,
                false => input.hold("X", 700)?,
            }
        } else if apart > ON {
            on = None;
            sleep(Duration::from_millis(300));
        } else if on.get_or_insert_with(Instant::now).elapsed() >= BITE {
            input.hold("ZR", REEL_MS)?;
            // Hooked if a fish is still on the lure: struck for nothing,
            // it swims off.
            let after = water(dev, Some(hash))?;
            if after.lure.is_some_and(|l| bite(&after.near, l) <= ON) {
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
        ensure_ours(lost)?;
        if let Some(done) = landed(casts)? {
            return Ok(Some(done));
        }
        if dev.state()?.event {
            through(dev, input, lost)?;
            continue;
        }
        let w = water(dev, None)?;
        if !lure_out(&w) {
            return landed(casts);
        }
        input.hold("ZR", REEL_MS)?;
    }
    landed(casts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::EventPlaying;
    use crate::live::actors::Hidden;

    #[test]
    fn a_request_an_event_always_refuses_is_given_up() {
        let looks = std::cell::Cell::new(0);
        // The turn is lost after many tries, so one without an end stops.
        let lost = || {
            looks.set(looks.get() + 1);
            looks.get() > 20
        };
        let refused = |_: &mut ()| Err::<(), _>(EventPlaying.into());
        let err = calm(&mut (), &lost, |_| Ok(true), refused).unwrap_err();
        assert!(err.is::<EventPlaying>(), "{err:#}");
    }

    #[test]
    fn a_cast_begins_from_the_spot_nearest_twelve_metres() {
        let fish = [-56.0, 137.0, 517.0];
        assert_eq!(shore(fish), SHORE[0]);
    }

    #[test]
    fn a_bite_is_the_nearest_fish_of_any_kind() {
        let at = |name: &str, x| Near {
            hash: None,
            name: name.into(),
            at: [x, 0.0, 0.0],
            distance: 0.0,
            hidden: Hidden::Shown,
        };
        let near = [
            at(actor::ANIMAL_FISH_BASS.get(), 3.0),
            at("FakePlant_Grass", 0.1),
            at("Animal_Fish_Bass_Rando004", 0.2),
        ];
        assert_eq!(bite(&near, [0.0; 3]), 0.2);
    }

    #[test]
    fn a_cast_faces_the_fish() {
        let (from, fish) = ([-56.0, 137.0, 505.0], [-56.0, 137.0, 517.0]);
        let yaw = facing(from, fish);
        assert!(zootr_derive::nav::clockwise(yaw, from, fish).abs() < 1e-6);
    }

    #[test]
    fn a_lure_off_the_line_reads_signed_metres() {
        let (link, fish) = ([0.0, 0.0, 0.0], [0.0, 0.0, 10.0]);
        assert_eq!(side(link, fish, [-2.0, 0.0, 10.0]), 2.0);
        assert_eq!(side(link, fish, [2.0, 0.0, 10.0]), -2.0);
        assert_eq!(side(link, fish, [0.0, 0.0, 5.0]), 0.0);
    }

    #[test]
    fn the_idle_lure_at_the_origin_is_no_cast() {
        let at = |at: [f32; 3]| Near {
            hash: None,
            name: item::WEAPON_LURE.get().into(),
            at,
            distance: 0.0,
            hidden: Hidden::Shown,
        };
        let (link, cast) = ([-56.0, 137.0, 505.0], [-60.0, 137.0, 520.0]);
        assert_eq!(lure(&[at([0.0; 3])], link), None);
        assert_eq!(lure(&[at([0.0; 3]), at(cast)], link), Some(cast));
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
