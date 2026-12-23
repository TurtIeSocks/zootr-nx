//! Going through a door: a push into it, its A when it stays shut, and
//! whether Link came out past it.

use anyhow::Result;

use super::act::Touch;
use super::drive::{Drive, Sense};
use crate::play::Input;
use zootr_derive::nav::flat_dir;

/// How far past a door Link walks, in m.
const PAST: f32 = 1.5;
/// How far past the door's line Link has to stand to have entered, in m.
/// Beside a shut one in Dodongo's Cavern he slid 0.5 m past it (Mac,
/// 2026-12-23).
const INSIDE: f32 = 0.8;
/// How near a door that stays shut Link goes for its A, in m.
const AT_DOOR: f32 = 0.7;

/// Whether Link at `link` stands past the door at `door`, having come from
/// `from`.
pub(super) fn is_past(door: [f32; 3], from: [f32; 3], link: [f32; 3]) -> bool {
    let [ux, uz] = flat_dir(from, door);
    (link[0] - door[0]) * ux + (link[2] - door[2]) * uz > INSIDE
}

impl<S: Sense, I: Input> Drive<'_, S, I> {
    /// Go through the door at `door` from the spot `from` before it: walk
    /// into it, and when it stays shut, press A there, give it time to open
    /// and walk again. A dungeon's door opens to A, and one offered "Open"
    /// only once Link had walked right into it (2026-12-22). The walk can
    /// slide him to its side, so he goes back to its middle first.
    pub(super) fn through(&mut self, door: [f32; 3], from: [f32; 3]) -> Result<Touch> {
        let walked = self.walk_through(door, from)?;
        if walked != Touch::Nothing {
            return Ok(walked);
        }
        self.close_in(door, AT_DOOR)?;
        self.face(door)?;
        self.input.press("A")?;
        self.watch(|s| s.event || s.loading)?;
        self.walk_through(door, from)
    }

    /// One push toward a point past the door at `door`, from `from`.
    fn walk_through(&mut self, door: [f32; 3], from: [f32; 3]) -> Result<Touch> {
        let map = self.sense.state()?.map;
        let [ux, uz] = flat_dir(from, door);
        let past = [door[0] + ux * PAST, door[1], door[2] + uz * PAST];
        self.steer_at(past)?;
        let state = self.sense.state()?;
        let link = self.sense.link()?;
        // Entered first: a room's scene starts as he comes through.
        Ok(match state.event {
            _ if state.loading || state.map != map || is_past(door, from, link) => Touch::Entered,
            true => Touch::Event,
            false => Touch::Nothing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::sim::touched;
    use zootr_derive::nav::fixture::placed;
    use zootr_game::known::actor;

    #[test]
    fn a_door_is_walked_through_without_a() {
        needs_names!();
        let door = placed(actor::OBJ_KOKIRI_DOOR_A_02, Some(5), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&door, |_| {});
        assert_eq!(used.result, Touch::Entered);
        let world = eyes.0.borrow();
        assert!(world.at[0] > 10.3, "{:?}", world.at);
        assert!(
            world.presses.iter().all(|b| b == "ZL"),
            "{:?}",
            world.presses
        );
    }

    #[test]
    fn a_door_that_opens_to_a_is_walked_through() {
        needs_names!();
        let door = placed("Obj_FakeCave_SwitchShutter_A", Some(5), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&door, |e| {
            let mut world = e.0.borrow_mut();
            world.walls = vec![[9.9, 0.0, 10.1, 4.0]];
            world.after_press = Some(Box::new(|w| {
                if w.presses.last().is_some_and(|b| b == "A") {
                    w.walls.clear();
                }
            }));
        });
        assert_eq!(used.result, Touch::Entered);
        let presses = eyes.0.borrow().presses.clone();
        assert_eq!(presses.iter().filter(|b| *b == "A").count(), 1);
    }

    #[test]
    fn a_door_whose_room_plays_a_scene_is_entered() {
        needs_names!();
        let door = placed(actor::OBJ_KOKIRI_DOOR_A_02, Some(5), [10.0, 0.0, 2.0]);
        let after = |x: f32| {
            let (used, _) = touched(&door, |e| {
                e.0.borrow_mut().after_push = Some(Box::new(move |w| w.event = w.at[0] > x));
            });
            used.result
        };
        assert_eq!(after(10.9), Touch::Entered);
        // One before it, a lock's text, is only an event.
        let (used, _) = touched(&door, |e| {
            let mut world = e.0.borrow_mut();
            world.walls = vec![[9.9, 0.0, 10.1, 4.0]];
            world.after_push = Some(Box::new(|w| w.event = w.at[0] > 9.5));
        });
        assert_eq!(used.result, Touch::Event);
    }

    /// A room's scene started with Link in the doorway and left him 2.3 m
    /// inside (Mac, 2026-12-23).
    #[test]
    fn a_door_is_past_only_well_over_its_line() {
        let (door, from) = ([10.0, 0.0, 2.0], [8.0, 0.0, 2.0]);
        assert!(is_past(door, from, [12.3, 0.0, 2.2]));
        assert!(!is_past(door, from, [10.5, 0.0, 3.0]), "beside it");
        assert!(!is_past(door, from, [8.0, 0.0, 2.0]), "before it");
        assert!(
            is_past(door, [12.0, 0.0, 2.0], [8.0, 0.0, 2.0]),
            "from the back"
        );
    }

    /// Link slid 0.5 m past a shut door's line, beside it.
    #[test]
    fn a_door_slid_past_at_its_side_is_nothing() {
        needs_names!();
        let door = placed(actor::OBJ_KOKIRI_DOOR_A_02, Some(5), [10.0, 0.0, 2.0]);
        let (used, _) = touched(&door, |e| {
            e.0.borrow_mut().walls = vec![[10.5, 0.0, 10.7, 4.0]]
        });
        assert_eq!(used.result, Touch::Nothing);
    }

    #[test]
    fn a_door_that_stays_shut_is_nothing() {
        needs_names!();
        let door = placed(actor::OBJ_KOKIRI_DOOR_A_02, Some(5), [10.0, 0.0, 2.0]);
        let (used, _) = touched(&door, |e| {
            e.0.borrow_mut().walls = vec![[9.9, 0.0, 10.1, 4.0]]
        });
        assert_eq!(used.result, Touch::Nothing);
    }

    #[test]
    fn a_door_that_loads_a_map_is_entered() {
        needs_names!();
        let door = placed(actor::OBJ_KOKIRI_DOOR_A_02, Some(5), [10.0, 0.0, 2.0]);
        let (used, _) = touched(&door, |e| {
            e.0.borrow_mut().after_push = Some(Box::new(|w| {
                if w.at[0] > 9.9 {
                    w.map = "Inside".into();
                }
            }));
        });
        assert_eq!(used.result, Touch::Entered);
    }
}
