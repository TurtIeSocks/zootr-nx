//! `dev fish`: land one pond fish, for fishsanity's live checks. Casts
//! from the shore at it, waits out the bite, strikes, reels, and says
//! which fish was landed: whichever bit, not only the one asked for.

use std::fmt;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::here;
use crate::dev::calm::calmly;
use crate::dev::{Dev, Near};
use crate::live::actors::is_link;
use crate::live::{self, Memory};
use crate::play::Input;
use zootr_edits::fish::Fish;
use zootr_game::known::{actor, flag, item};
use zootr_game::saved::RUPEES;
use zootr_game::warp::{self, Side};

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
/// How far before his place in the map the fishman is talked to from.
const COUNTER: f32 = 1.2;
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
/// How long a fish near a still lure is waited for before the lure is
/// twitched: one hovered 0.7 m off it for 40 s and never bit (live).
const DULL: Duration = Duration::from_millis(1500);
/// One twitch: X, tapped.
const TWITCH_MS: u64 = 150;
/// How long one cast is worked before the next.
const CAST: Duration = Duration::from_secs(40);
/// How many casts in a row may come down on the bank.
const ASHORE: u32 = 5;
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

/// Fish for placement `hash`, or with none for any that holds a check,
/// until one is landed or `budget` runs out. With no rod `rented` yet, it
/// rents one when a cast leaves no lure. Stops at once when `lost` says
/// the turn is gone.
pub fn fish<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    hash: Option<u64>,
    mut rented: bool,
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
            let target = hash.is_none_or(|h| f.hash == h);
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
    let (mut casts, mut hooked, mut ashore) = (0, false, 0);
    while start.elapsed() < budget {
        ensure_ours(lost)?;
        if !through(dev, input, lost)? {
            return Ok(Fished::Event);
        }
        if let Some(done) = landed(casts)? {
            return Ok(done);
        }
        reel_empty(dev, input, lost)?;
        let Some((hash, at)) = aim(&water(dev, hash)?, hash, &pond, casts) else {
            return Ok(Fished::NoFish);
        };
        let press = |i: &mut I| through(dev, i, lost);
        calm(input, lost, press, |i| cast(dev, i, at, lost))?;
        if water(dev, Some(hash))?.lure.is_none() {
            if !rented {
                rent(dev, input, romfs, lost)?;
                rented = true;
                continue;
            }
            // The game puts away a lure that comes down on the bank.
            ashore += 1;
            anyhow::ensure!(ashore < ASHORE, "{ASHORE} casts in a row left no lure");
            casts += 1;
            continue;
        }
        (casts, ashore, rented) = (casts + 1, 0, true);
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

/// The fish cast `n` goes for, and where it is: the one asked for, or with
/// none each of the `pond`'s in turn, the best placed for a cast first.
fn aim(w: &Water, hash: Option<u64>, pond: &[Fish], n: u32) -> Option<(u64, [f32; 3])> {
    if let Some(hash) = hash {
        return w.fish.map(|at| (hash, at));
    }
    let held = |n: &&Near| pond.iter().any(|f| Some(f.hash) == n.hash);
    let mut fish: Vec<&Near> = w.near.iter().filter(held).collect();
    let off = |n: &Near| (flat(shore(n.at), n.at) - CAST_FROM).abs();
    fish.sort_by(|a, b| off(a).total_cmp(&off(b)));
    let picked = fish.get(n as usize % fish.len().max(1))?;
    Some((picked.hash?, picked.at))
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

/// Reel a cast lure home with X, about 0.75 m a press. A fish that got away
/// has the fishman talk with the lure still out, and X does nothing then.
fn reel_empty<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    lost: &dyn Fn() -> bool,
) -> Result<()> {
    for _ in 0..40 {
        ensure_ours(lost)?;
        through(dev, input, lost)?;
        if !lure_out(&water(dev, None)?) {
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

/// Stand Link before the fishman of his age, facing him. The nav map has no
/// walk to him. His front is by the map's word, never where he stands: once
/// loaded he's 1.5 m back, and the spot before him there is behind his own
/// counter.
fn to_counter<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    lost: &dyn Fn() -> bool,
) -> Result<()> {
    let men = [
        actor::NPC_HYLIA_FISHMAN_001_CHILD,
        actor::NPC_HYLIA_FISHMAN_001_ADULT,
    ];
    let level = here::level(dev, romfs)?;
    let man = (level.placed.iter()).find(|p| men.iter().any(|m| p.name == m.get()));
    let man = man.context("no fishman here")?;
    let from = warp::landing_at(&warp::facing(&man.name, &man.pose), Side::Front, COUNTER);
    let yaw = facing(from, man.pose.at);
    let press = |i: &mut I| through(dev, i, lost);
    calm(input, lost, press, |_| dev.warp_facing(from, Some(yaw)))?;
    sleep(Duration::from_millis(1500));
    Ok(())
}

/// Press A at the fishman until `done`, then through the rest of his talk.
/// False when it's never done.
fn talk<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    done: &dyn Fn() -> Result<bool>,
    lost: &dyn Fn() -> bool,
) -> Result<bool> {
    let start = Instant::now();
    while !done()? {
        if start.elapsed() > EVENT {
            return Ok(false);
        }
        ensure_ours(lost)?;
        input.hold("A", 200)?;
        sleep(Duration::from_millis(1000));
    }
    through(dev, input, lost)?;
    Ok(true)
}

/// Rent the rod: A until the fee is paid, since the fishman's talk stops on
/// a choice, "Let's fish!" first.
pub(crate) fn rent<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    lost: &dyn Fn() -> bool,
) -> Result<()> {
    let was = dev.read(RUPEES)?;
    to_counter(dev, input, romfs, lost)?;
    let paid = || Ok(dev.read(RUPEES)? != was);
    anyhow::ensure!(
        talk(dev, input, &paid, lost)?,
        "the fishman's talk took no fee"
    );
    Ok(())
}

/// End the fishing. Until it ends the game doesn't save, not even once a
/// map load has taken the rod (other machine, 2026-12-30). With Link just
/// back from the door, ending it is the first choice of the fishman's talk.
pub(crate) fn hand_back<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    lost: &dyn Fn() -> bool,
) -> Result<()> {
    to_counter(dev, input, romfs, lost)?;
    let over = live::hash(flag::MINI_GAME_FISHING_AFTER_FINISH_FISHING.get())?;
    let back = live::hash(flag::MINI_GAME_FISHING_IS_ACCESS_DOOR.get())?;
    live::set(dev.game(), dev.global(), over, "false")?;
    live::set(dev.game(), dev.global(), back, "true")?;
    let ended = || Ok(live::bools(dev.game(), dev.global(), &[over])?[0]);
    anyhow::ensure!(
        talk(dev, input, &ended, lost)?,
        "the fishman didn't take the rod back"
    );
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
    let mut still = Instant::now();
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
            still = Instant::now();
        } else if apart > ON {
            on = None;
            if still.elapsed() >= DULL {
                input.hold("X", TWITCH_MS)?;
                still = Instant::now();
            }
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
    fn with_no_fish_asked_for_each_cast_goes_for_another_that_holds_a_check() {
        let swims = |hash, z| Near {
            hash: Some(hash),
            name: actor::ANIMAL_FISH_BASS.get().into(),
            at: [-56.0, 137.0, z],
            distance: 0.0,
            hidden: Hidden::Shown,
        };
        let holds = |hash| Fish {
            actor: "FakeBass".into(),
            file: "FakePond".into(),
            hash,
            check: hash,
            pos: [0.0; 3],
        };
        let near = vec![swims(1, 505.0), swims(2, 517.0), swims(3, 516.0)];
        let water = Water {
            fish: Some(near[0].at),
            near,
            lure: None,
            link: [0.0; 3],
        };
        let pond = [holds(1), holds(3), holds(9)];
        let of = |hash, n| aim(&water, hash, &pond, n).unwrap().0;
        assert_eq!(of(Some(1), 5), 1);
        let turns = [0, 1, 2].map(|n| of(None, n));
        assert_eq!((turns[0], turns[2]), (3, 3), "the best placed first");
        assert_eq!(turns[1], 1);
        assert!(aim(&water, None, &[], 0).is_none());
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
