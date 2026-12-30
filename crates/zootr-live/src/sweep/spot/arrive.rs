//! Getting the game ready for a spot: waiting out an event, pressing A
//! through what holds a request off, and teleporting to an arrival point
//! that settles.

use std::collections::BTreeSet;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use super::{BEAT, CALM};
use crate::dev::calm::calmly;
use crate::dev::{Dev, NotTaken, Place, poll};
use crate::live;
use crate::nav;
use crate::play::Input;
use crate::sweep::night::LOOK;
use zootr_game::known::{MapName, Name, field, map};
use zootr_game::world::plain_map;

/// Whether `e` means the game is gone rather than a request refused.
pub fn gone(e: &anyhow::Error) -> bool {
    let text = format!("{e:#}");
    // The OS's text for a write to a closed socket.
    (live::GONE.iter().chain(&["Broken pipe"])).any(|t| text.contains(t))
}

/// Wait for no event and no load, pressing A through any text left.
pub(in crate::sweep) fn quiet<I: Input>(dev: &Dev, input: &mut I) -> Result<()> {
    let start = Instant::now();
    loop {
        let s = dev.state()?;
        if !s.event && !s.loading {
            return Ok(());
        }
        if start.elapsed() > CALM {
            bail!("an event from before the spot never ended");
        }
        if s.event {
            input.press("A")?;
        }
        sleep(BEAT);
    }
}

/// Whether Link floats over `spot`. Water just `drained` takes a few seconds
/// to sink, and he with it: he's given [`CALM`] to be set down.
pub(super) fn floats(dev: &Dev, spot: [f32; 3], drained: bool) -> Result<bool> {
    let limit = if drained { CALM } else { Duration::ZERO };
    let down = poll(limit, BEAT, || Ok(!nav::sink::floated(dev.link()?, spot)))?;
    Ok(!down)
}

/// `ask` until it's taken, pressing A through what holds it off: its own
/// error once `limit` is past.
pub(in crate::sweep) fn press_through<I: Input, T>(
    input: &mut I,
    limit: Duration,
    mut ask: impl FnMut() -> Result<T>,
) -> Result<T> {
    let start = Instant::now();
    loop {
        match ask() {
            Err(_) if start.elapsed() < limit => {
                input.press("A")?;
                sleep(LOOK);
            }
            done => return done,
        }
    }
}

/// Teleport to `place` as `child`, asking again while the game ignores it
/// right after a load.
pub(in crate::sweep) fn teleport<I: Input>(
    dev: &Dev,
    input: &mut I,
    place: &Place,
    child: Option<bool>,
) -> Result<()> {
    let start = Instant::now();
    loop {
        match calmly(input, |_| dev.go_as(place, child), |i| quiet(dev, i)) {
            Err(e) if e.is::<NotTaken>() && start.elapsed() < CALM => sleep(BEAT),
            done => return done.map(drop),
        }
    }
}

/// Arrival points a teleport doesn't settle at: the adult meadow's by the
/// temple, inside the trigger of Sheik's lesson, which gives the item before
/// the sweep looks, the child fountain's two from the Ice Cavern, where the
/// load stays black, and the child forest's by the Deku Tree, whose meeting
/// carries Link back to him (other machine, 2026-12-30).
const UNSETTLED: [(&MapName, &Name); 4] = [
    (map::KOKIRI_FOREST_CHILD, field::FRONT_DEKU_TREE),
    (
        map::SACRED_FOREST_MEADOW_ADULT,
        field::OUTSIDE_OF_FOREST_TEMPLE,
    ),
    (
        map::ZORA_FOUNTAIN_CHILD,
        field::ZORA_FOUNTAIN_FROM_ICE_CAVERN,
    ),
    (
        map::ZORA_FOUNTAIN_CHILD,
        field::ZORA_FOUNTAIN_FROM_ICE_CAVERN_BACKDOOR,
    ),
];

/// Where a teleport to `map` arrives: its first arrival point that settles,
/// or its first. An `_Alternative` map has its plain map's.
pub(in crate::sweep) fn arrival(places: &BTreeSet<Place>, map: &MapName) -> Option<Place> {
    let settles = |pl: &&Place| !(UNSETTLED.iter()).any(|(m, s)| **m == *pl.map && **s == *pl.spot);
    let first = |map: &str| {
        let mut of = places.iter().filter(|pl| pl.map == *map);
        of.clone().find(settles).or_else(|| of.next())
    };
    let place = first(map).or_else(|| first(plain_map(map)))?;
    Some(Place {
        map: map.to_string(),
        spot: place.spot.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_teleport_arrives_where_it_settles() {
        needs_names!();
        let meadow = map::SACRED_FOREST_MEADOW_ADULT;
        let place = |map: &str, spot: &str| Place {
            map: map.to_string(),
            spot: spot.to_string(),
        };
        let temple = place(meadow, field::OUTSIDE_OF_FOREST_TEMPLE.get());
        let woods = place(meadow, "Zz_FakeEntrance");
        let both = BTreeSet::from([temple.clone(), woods.clone()]);
        assert_eq!(arrival(&both, meadow), Some(woods));
        let only = BTreeSet::from([temple.clone()]);
        assert_eq!(arrival(&only, meadow), Some(temple), "the only way in");
        assert_eq!(arrival(&both, &MapName::of("FakeMap")), None);
        let burning = MapName::of(&format!("{meadow}_Alternative"));
        assert_eq!(
            arrival(&both, &burning),
            Some(place(&burning, "Zz_FakeEntrance")),
            "its plain map's"
        );
    }

    #[test]
    fn a_gone_game_is_told_from_a_refusal() {
        for text in live::GONE {
            assert!(gone(&anyhow::anyhow!("{text} mem_read")), "{text}");
        }
        assert!(!gone(&anyhow::anyhow!("an event is playing")));
    }
}
