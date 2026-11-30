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
    /// A map started loading since the last update. Link's update doesn't
    /// run during a load, so this is how it learns of one.
    pub loaded: bool,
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
    /// A map load started and hasn't ended in an arrival yet, so the
    /// next arrival with a change pending is that change's.
    pub armed: bool,
}

/// What to do this update.
pub fn decide(c: &mut Clock, s: Seen, now: u64) -> Act {
    c.armed |= s.loaded;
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
    if !c.armed || s.reserved || s.loading {
        return Act::Wait;
    }
    // The load ended: its change arrived, or it had none (a reload).
    c.armed = false;
    match s.pending {
        true => Act::Promote,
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
    /// 1 once a map load starts, taken by Link's next update: [`Seen::loaded`].
    pub loaded: AtomicU32,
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
            loaded: false,
        }
    }

    /// Link's first update after a map load.
    fn after_load(s: Seen) -> Seen {
        Seen { loaded: true, ..s }
    }

    #[test]
    fn a_reservation_that_outlives_the_load_by_two_seconds_is_rescued_once() {
        let mut c = Clock::default();
        let stuck = seen(true, false, false, true);
        assert_eq!(decide(&mut c, after_load(stuck), 1000), Act::Wait);
        assert_eq!(decide(&mut c, stuck, 1000 + STUCK_MS - 1), Act::Wait);
        assert_eq!(decide(&mut c, stuck, 1000 + STUCK_MS), Act::Rescue);
        assert_eq!(decide(&mut c, stuck, 1000 + STUCK_MS + 1), Act::Wait);
    }

    #[test]
    fn a_good_arrival_is_never_rescued_and_becomes_the_last_good_one() {
        // As watched live: the map change's flow plays, Link's update
        // stops for the load, and comes back as the arrival event starts,
        // the reservation cleared and the change still whole.
        let mut c = Clock::default();
        let go = seen(false, false, true, false);
        let arrived = after_load(seen(false, false, true, true));
        assert_eq!(decide(&mut c, go, 0), Act::Wait);
        assert_eq!(decide(&mut c, arrived, 8475), Act::Promote);
        assert_eq!(
            decide(&mut c, seen(false, false, true, true), 8500),
            Act::Wait
        );
    }

    #[test]
    fn a_change_written_before_its_load_is_not_promoted_until_the_load_ends() {
        let mut c = Clock::default();
        let written = seen(false, false, true, true);
        assert_eq!(decide(&mut c, written, 0), Act::Wait);
        assert_eq!(decide(&mut c, written, 10), Act::Wait);
        assert_eq!(decide(&mut c, after_load(written), 20), Act::Promote);
    }

    #[test]
    fn a_load_with_no_change_arms_nothing_for_the_next() {
        let mut c = Clock::default();
        let reload = after_load(seen(false, false, false, false));
        assert_eq!(decide(&mut c, reload, 0), Act::Wait);
        assert_eq!(
            decide(&mut c, seen(false, false, true, true), 10),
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
