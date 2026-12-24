//! `zootr dev teleport`: take Link to a place, and when asked beside an
//! actor of its map.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use serde::Serialize;

use super::arrive::Warp;
use super::stand::{self, Spot, Warped};
use super::timing::timed;
use super::{Dev, Place, SETTLE, State, Way, hold, wait_while, way_to};
use crate::live::{self, Memory};
use zootr_game::known::MapName;
use zootr_game::saved::{NEXT_MAP, NEXT_STARTER};
use zootr_game::world::Era;

/// A teleport, and the warp beside an actor after it.
#[derive(Serialize)]
pub struct Teleported {
    /// The hook's word for the teleport.
    pub went: &'static str,
    pub beside: Option<Warped>,
}

impl fmt::Display for Teleported {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.went)?;
        match &self.beside {
            Some(warped) => write!(f, ", then {warped}"),
            None => Ok(()),
        }
    }
}

impl<M: Memory> Dev<M> {
    /// Teleport to `place` (`MAP/SPOT`) as `age` when given, and when
    /// `near` names an actor of its map, warp to its `spot` once Link has
    /// landed, as `dev warp` does. With `near`, Link already in the map at
    /// the age it asks skips the teleport and warps there at once.
    /// Refuses a place the game never takes Link to, an actor the map doesn't place,
    /// and `top` or `below` of one with no body, before anything is sent.
    pub fn teleport(
        &self,
        romfs: &Romfs,
        game: &Path,
        place: &str,
        near: Option<&str>,
        spot: Spot,
        age: Option<Era>,
    ) -> Result<Teleported> {
        let warp = Warp {
            near,
            side: spot,
            age,
            hold: &[],
        };
        self.teleport_holding(romfs, game, place, &warp, false)
    }

    /// [`Dev::teleport`] as `warp` asks, its held entries written before the
    /// teleport and all through its load. With `through` it returns only
    /// once that load is over.
    pub(super) fn teleport_holding(
        &self,
        romfs: &Romfs,
        game: &Path,
        place: &str,
        warp: &Warp,
        through: bool,
    ) -> Result<Teleported> {
        let Warp {
            near,
            side: spot,
            age,
            hold: entries,
        } = *warp;
        let place = Place::parse(place)?;
        let way = timed("places", || way_to(romfs, &place))?;
        let aim = timed("aim", || {
            let map = MapName::of(&place.map);
            near.map(|actor| stand::aim(romfs, &map, &actor.parse()?, spot, None))
                .transpose()
        })?;
        hold::check(self, entries)?;
        let child = age.map(|a| a == Era::Child);
        let there = aim.is_some() && already_there(&self.state()?, &place, child);
        let go = || {
            let went = timed("go", || self.go_as(&place, child))?;
            if way == Way::Event {
                self.start_by_itself(&place)?;
            }
            Ok(went)
        };
        let went = match (there, aim.is_some() || through) {
            (true, _) => {
                hold::hold(self, entries)?;
                ALREADY_THERE
            }
            (false, true) => self.go_holding(&MapName::of(&place.map), entries, go)?,
            (false, false) => go()?,
        };
        let beside = match aim {
            Some(aim) => Some(aim.land(self, romfs, game)?),
            None => None,
        };
        Ok(Teleported { went, beside })
    }

    /// Empties the starter of the arrival in `place` the game is about to
    /// load, as its own way there leaves it. A teleport names the spot as
    /// one, and an arrival waits for its starter on a black screen.
    fn start_by_itself(&self, place: &Place) -> Result<()> {
        wait_while(|| Ok(self.read(NEXT_MAP)? != place.map), SETTLE, LOOK)
            .context("the map change never came")?;
        let (_, starter, _) = live::locate(&self.game, self.global, NEXT_STARTER.id())?;
        self.game.write(starter, &[0])
    }
}

/// How often a teleport looks for its map change: it's there from the fade
/// to the end of the load, which reads the starter.
const LOOK: Duration = Duration::from_millis(20);

/// What a teleport says when Link was already where it goes.
const ALREADY_THERE: &str = "already there";

/// Whether Link, in `state`, is in play in `place`'s map at the age a
/// teleport there as `child` asks (else the map's): a warp beside a thing
/// there needs no teleport first.
fn already_there(state: &State, place: &Place, child: Option<bool>) -> bool {
    !state.loading
        && state.map == place.map
        && child.or(place.child()).is_none_or(|c| c == state.child)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_map(map: &str, child: bool) -> State {
        State {
            map: map.into(),
            child,
            loading: false,
            event: false,
            switches: Default::default(),
        }
    }

    #[test]
    fn a_warp_beside_a_thing_skips_the_teleport_when_link_is_there_at_its_age() {
        let place = |map: &str| Place::parse(&format!("{map}/FakeGate")).unwrap();
        let village = place("FakeVillage_Child");
        assert!(already_there(
            &in_map("FakeVillage_Child", true),
            &village,
            None
        ));
        assert!(!already_there(
            &in_map("FakeField_Child", true),
            &village,
            None
        ));
        // The age asked beats the map's, and a map with none takes either.
        assert!(!already_there(
            &in_map("FakeVillage_Child", true),
            &village,
            Some(false)
        ));
        let temple = place("FakeTemple");
        assert!(already_there(&in_map("FakeTemple", false), &temple, None));
        assert!(!already_there(
            &in_map("FakeTemple", false),
            &temple,
            Some(true)
        ));
        let loading = State {
            loading: true,
            ..in_map("FakeVillage_Child", true)
        };
        assert!(!already_there(&loading, &village, None));
    }

    #[test]
    fn a_teleport_says_the_warp_after_it_when_there_was_one() {
        let alone = Teleported {
            went: "sent",
            beside: None,
        };
        assert_eq!(alone.to_string(), "sent");
        let beside = Teleported {
            went: "sent",
            beside: Some(Warped {
                done: "warped",
                target: "FakeStatue".into(),
                placed: Some(stand::Placed {
                    spot: Spot::Top,
                    live: true,
                    auto: None,
                    ice: None,
                }),
                yaw: None,
                thrown: None,
                fell: None,
            }),
        };
        assert_eq!(
            beside.to_string(),
            "sent, then warped on top of FakeStatue (where it stands live)"
        );
    }
}
