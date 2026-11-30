//! The black screen rescue's GameData, which every seed adds, and the
//! watch the hook keeps between Link's updates. See `game/rescue.rs`.

use core::sync::atomic::{AtomicU32, AtomicU64};

use crate::{LIST, Shared};

/// GameData name hashes, which every seed adds (`zootr::rescue` names
/// them). String64s: the map change loading now, copied from the game's
/// reserved one (the map, the arrival point, the arrival event), and the
/// last one whose arrival event started.
pub const PENDING: [u32; 3] = [0xe801_bdce, 0xb55a_a763, 0xeda5_92c0];
pub const LAST: [u32; 3] = [0x336b_af04, 0xbf74_024c, 0x276d_667c];
/// The map and arrival point of the last rescue's stuck arrival.
pub const FAILED: [u32; 2] = [0x2263_c227, 0x95cb_8414];
/// An Int: the rescues in this file.
pub const COUNT: u32 = 0x5e00_7fa4;
/// A Bool: Link was a child at the last rescue.
pub const CHILD: u32 = 0x0d19_2e68;
/// The game's own reserved map change, which the map change flow writes
/// and empties once used.
pub const RESERVED: [u32; 3] = [0xee27_bf71, 0x0b57_0ab2, 0xa242_ccc2];

/// The seed's events in the map change flow: the rescue's map change
/// (Return to Start's, with no prompt), and the message once Link is back.
pub const EVENT: &[u8] = b"Rando_Rescue\0";
pub const TOLD: &[u8] = b"Rando_Rescued\0";

/// How long a reservation may outlive the load: a good arrival starts its
/// event within a frame or two.
pub const STUCK_MS: u64 = 2000;

/// What Link's update sees.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    /// An arrival event is reserved and hasn't started.
    pub reserved: bool,
    pub loading: bool,
    pub playing: bool,
    /// A map change was copied as it loaded and hasn't arrived yet.
    pub pending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Wait,
    /// The pending change arrived: it's the last good arrival.
    Promote,
    /// The reservation outlived the load by [`STUCK_MS`].
    Rescue,
}

/// What [`decide`] keeps between updates.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    /// When the reservation was first seen outliving its load (ms), 0 for
    /// none.
    pub since: u64,
    /// A load was seen since the pending change was copied, so its end is
    /// that change's arrival.
    pub armed: bool,
}

/// What to do this update.
pub fn decide(c: &mut Clock, s: Seen, now: u64) -> Act {
    c.armed = s.pending && (c.armed || s.loading);
    if s.reserved && !s.loading && !s.playing {
        if c.since == 0 {
            c.since = now.max(1);
        } else if now.saturating_sub(c.since) >= STUCK_MS {
            *c = Clock::default();
            return Act::Rescue;
        }
        return Act::Wait;
    }
    c.since = 0;
    match c.armed && !s.reserved && !s.loading {
        true => {
            c.armed = false;
            Act::Promote
        }
        false => Act::Wait,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// The last good arrival.
    Last,
    /// The age's start.
    Start,
    /// Rescues keep failing: stop, so it can't loop.
    GiveUp,
}

/// Where a rescue sends Link, after `tries` rescues since his last good
/// arrival: back there, then his age's start, then nowhere.
pub fn target(tries: u32, has_last: bool) -> Target {
    match tries {
        0 if has_last => Target::Last,
        0 | 1 => Target::Start,
        _ => Target::GiveUp,
    }
}

/// Where a rescue is.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    None = 0,
    /// Send Link to the last good arrival.
    Last = 1,
    /// Send Link to his age's start.
    Start = 2,
    /// Sent: tell him once he's back.
    Sent = 3,
    /// Back: show the message.
    Tell = 4,
}

/// Where the watch's stage word sits in `main`.
pub const STAGE: u32 =
    LIST + (core::mem::offset_of!(Shared, rescue) + core::mem::offset_of!(Watch, stage)) as u32;

/// What the hook keeps between Link's updates, all zeros at boot.
#[repr(C)]
#[derive(Default)]
pub struct Watch {
    /// [`Clock::since`].
    pub since: AtomicU64,
    /// [`Clock::armed`], 1 for true.
    pub armed: AtomicU32,
    /// Rescues since the last good arrival.
    pub tries: AtomicU32,
    /// Where the rescue is, a [`Stage`].
    pub stage: AtomicU32,
    /// Requests of this stage the event manager refused.
    pub attempts: AtomicU32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(reserved: bool, loading: bool, playing: bool, pending: bool) -> Seen {
        Seen {
            reserved,
            loading,
            playing,
            pending,
        }
    }

    #[test]
    fn a_reservation_that_outlives_the_load_by_two_seconds_is_rescued_once() {
        let mut c = Clock::default();
        let stuck = seen(true, false, false, true);
        assert_eq!(decide(&mut c, stuck, 1000), Act::Wait);
        assert_eq!(decide(&mut c, stuck, 1000 + STUCK_MS - 1), Act::Wait);
        assert_eq!(decide(&mut c, stuck, 1000 + STUCK_MS), Act::Rescue);
        assert_eq!(decide(&mut c, stuck, 1000 + STUCK_MS + 1), Act::Wait);
    }

    #[test]
    fn a_good_arrival_is_never_rescued_and_becomes_the_last_good_one() {
        // As watched live: the reservation is made while the map loads,
        // and cleared as the arrival event starts.
        let mut c = Clock::default();
        let steps = [
            (0, seen(false, false, true, false)),
            (900, seen(false, true, false, true)),
            (2000, seen(true, true, false, true)),
            (5000, seen(true, true, false, true)),
            (5100, seen(false, false, true, true)),
        ];
        let acts: Vec<_> = (steps.iter()).map(|&(t, s)| decide(&mut c, s, t)).collect();
        assert_eq!(
            acts,
            [Act::Wait, Act::Wait, Act::Wait, Act::Wait, Act::Promote]
        );
    }

    #[test]
    fn a_change_copied_before_its_load_is_not_promoted_until_the_load_ends() {
        let mut c = Clock::default();
        assert_eq!(
            decide(&mut c, seen(false, false, false, true), 0),
            Act::Wait
        );
        assert_eq!(
            decide(&mut c, seen(false, true, false, true), 10),
            Act::Wait
        );
        assert_eq!(
            decide(&mut c, seen(false, false, true, true), 20),
            Act::Promote
        );
        assert_eq!(
            decide(&mut c, seen(false, false, true, true), 30),
            Act::Wait
        );
    }

    #[test]
    fn an_event_or_a_load_resets_the_stuck_clock() {
        let mut c = Clock::default();
        let stuck = seen(true, false, false, false);
        decide(&mut c, stuck, 0);
        decide(&mut c, seen(true, false, true, false), 1500);
        assert_eq!(decide(&mut c, stuck, 2500), Act::Wait);
        assert_eq!(decide(&mut c, stuck, 2500 + STUCK_MS), Act::Rescue);
    }

    #[test]
    fn rescues_go_to_the_last_good_arrival_then_the_start_then_stop() {
        assert_eq!(target(0, true), Target::Last);
        assert_eq!(target(0, false), Target::Start);
        assert_eq!(target(1, true), Target::Start);
        assert_eq!(target(2, true), Target::GiveUp);
    }
}
