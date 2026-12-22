//! The black screen rescue's GameData, which every seed adds, and the
//! watch the hook keeps between Link's updates. See `game/rescue.rs`.

use core::sync::atomic::{AtomicU16, AtomicU32, AtomicU64};

use crate::{LIST, Shared};

/// GameData name hashes, which every seed adds (`zootr::rescue` names
/// them). String64s: the map change loading now, copied from the game's
/// reserved one (the map, the arrival point, the arrival event), and the
/// last one whose arrival event started.
pub const PENDING: [u32; 3] = [0xe801_bdce, 0xb55a_a763, 0xeda5_92c0];
pub const LAST: [u32; 3] = [0x336b_af04, 0xbf74_024c, 0x276d_667c];
/// The map and arrival point of the last rescue's stuck arrival.
pub const FAILED: [u32; 2] = [0x2263_c227, 0x95cb_8414];
/// Where a rescue sends Link when the last good arrival won't do, child
/// then adult: an exit's arrival in the age's start map (the map, the
/// spot, the boot event), as the seed wrote it.
pub const STARTS: [[u32; 3]; 2] = [
    [0x5ed1_37bf, 0xeb32_730b, 0x3bed_f1cd],
    [0x28aa_dfb1, 0x181f_7667, 0x2906_5dd7],
];
/// An Int: the rescues in this file.
pub const COUNT: u32 = 0x5e00_7fa4;
/// A Bool: Link was a child at the last rescue.
pub const CHILD: u32 = 0x0d19_2e68;
/// The game's own reserved map change, which the map change flow writes
/// and empties once used.
pub const RESERVED: [u32; 3] = [0xee27_bf71, 0x0b57_0ab2, 0xa242_ccc2];
/// Where the event manager keeps a pointer to the reserved arrival event's
/// name, empty once it starts. Set, with no map loading and no event
/// playing, the screen is an arrival's black: not yet play.
pub const ARRIVAL: usize = 0xc0;
/// Where the event manager counts the game's frames since the last event
/// ended, a u32 (watched at 2 to 30 frames a second, 2026-12-22).
pub const FRAMES: usize = 0x14;

/// The seed's events in the map change flow: the rescue's map change
/// (Return to Start's, with no prompt), and the message once Link is back.
pub const EVENT: &[u8] = b"Rando_Rescue\0";
pub const TOLD: &[u8] = b"Rando_Rescued\0";

/// How long a reservation may outlive the load. A good arrival starts its
/// event within a frame or two on the Mac, but a slow runner took past a
/// second (#966), and a stuck one never starts, so waiting longer costs a
/// real rescue little.
pub const STUCK_MS: u64 = 5000;
/// And how many of the game's frames it must outlive the load by. The
/// arrival's sequence waits up to 120 frames for the point that starts the
/// event, and a rescue inside that wait is lost: the sequence goes on
/// asking for the event the rescue cleared, never takes the rescue's map
/// change, and the screen stays black (#972). A game at 3 frames a second
/// is still in that wait past [`STUCK_MS`]. So is a slow start (a slow
/// disk, shaders still building), which ran a good arrival's black at 1 to
/// 9 frames a second for 8 s.
///
/// Never count Link's updates instead: in that black they run about 50
/// times a frame.
pub const STUCK_FRAMES: u32 = 180;

/// What Link's update sees.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    /// An arrival event is reserved and hasn't started.
    pub reserved: bool,
    pub loading: bool,
    pub playing: bool,
    /// A map change was copied as it loaded and hasn't arrived yet.
    pub pending: bool,
    /// The event manager's frame count ([`FRAMES`]).
    pub frame: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Wait,
    /// The pending change arrived: it's the last good arrival.
    Promote,
    /// The reservation outlived the load by [`STUCK_MS`] and
    /// [`STUCK_FRAMES`].
    Rescue,
}

/// What [`decide`] keeps between updates.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    /// When the reservation was first seen outliving its load (ms), 0 for
    /// none.
    pub since: u64,
    /// [`Seen::frame`] at [`Self::since`].
    pub from: u32,
    /// A map load started and hasn't ended in an arrival yet, so the
    /// next arrival with a change pending is that change's. Only the map
    /// load sets it: Link's update doesn't run during a load.
    pub armed: bool,
}

/// What to do this update.
pub fn decide(c: &mut Clock, s: Seen, now: u64) -> Act {
    if s.reserved && !s.loading && !s.playing {
        // A lower frame is a new count: an event ended in between.
        if c.since == 0 || s.frame < c.from {
            (c.since, c.from) = (now.max(1), s.frame);
        }
        if now.saturating_sub(c.since) >= STUCK_MS && s.frame - c.from >= STUCK_FRAMES {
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
    /// The age's start map, at an exit's arrival.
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
    /// Send Link to his age's start map.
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
    /// [`Clock::armed`], 1 for true. Set by the map load, taken (swapped
    /// to 0) by the one update that acts on it: Link's update may run on
    /// two threads at once.
    pub armed: AtomicU32,
    /// Where the rescue is, a [`Stage`].
    pub stage: AtomicU32,
    /// [`Clock::from`].
    pub from: AtomicU32,
    /// Rescues since the last good arrival. Half words, so the watch
    /// keeps its size: the list has no room to spare.
    pub tries: AtomicU16,
    /// Requests of this stage the event manager refused.
    pub attempts: AtomicU16,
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
            frame: 0,
        }
    }

    /// The watch once a map load has started.
    fn loading() -> Clock {
        Clock {
            armed: true,
            ..Clock::default()
        }
    }

    /// Feeds `s` to [`decide`] at `rate` frames a second from `from` to
    /// `to` (ms), 50 of Link's updates a frame as watched in the black, and
    /// says when it first rescued.
    fn run(c: &mut Clock, s: Seen, rate: u64, from: u64, to: u64) -> Option<u64> {
        let step = usize::try_from(1000 / rate).unwrap();
        (from..=to).step_by(step).zip(100..).find_map(|(t, frame)| {
            let s = Seen { frame, ..s };
            (0..50).any(|_| decide(c, s, t) == Act::Rescue).then_some(t)
        })
    }

    #[test]
    fn a_reservation_that_outlives_the_load_by_the_wait_is_rescued_once() {
        let mut c = loading();
        let stuck = seen(true, false, false, true);
        // At 60 frames a second, the seconds run out last.
        let at = run(&mut c, stuck, 60, 1000, 20_000);
        assert_eq!(at.map(|t| t - 1000), Some(5008));
        assert_eq!(decide(&mut c, stuck, 7000), Act::Wait);
        // At 30, the frames do.
        let mut c = loading();
        let at = run(&mut c, stuck, 30, 1000, 20_000);
        assert_eq!(at.map(|t| t - 1000), Some(5940));
    }

    #[test]
    fn a_slow_start_past_the_wait_in_seconds_is_never_rescued() {
        // A new file on a slow disk (Windows, 2026-12-05): the bed's
        // arrival took about 8 s of black at 1 to 9 frames a second.
        let mut c = loading();
        let arriving = seen(true, false, false, false);
        assert_eq!(run(&mut c, arriving, 9, 1000, 9000), None);
        assert_eq!(
            decide(&mut c, seen(false, false, true, false), 9100),
            Act::Wait
        );
        assert_eq!(c.since, 0);
    }

    #[test]
    fn a_slow_game_is_never_rescued_inside_the_sequence_s_wait() {
        // #972: at 3 frames a second, 5 s is 15 frames, and the arrival's
        // sequence still waits for its point at frame 120.
        let mut c = loading();
        let stuck = seen(true, false, false, true);
        let at = run(&mut c, stuck, 3, 1000, 100_000);
        assert_eq!(at.map(|t| (t - 1000) / 333), Some(180));
    }

    #[test]
    fn a_frame_count_that_starts_over_restarts_the_wait() {
        let mut c = loading();
        let at = |frame| Seen {
            frame,
            ..seen(true, false, false, true)
        };
        assert_eq!(decide(&mut c, at(400), 1000), Act::Wait);
        assert_eq!(decide(&mut c, at(0), 9000), Act::Wait);
        assert_eq!(decide(&mut c, at(179), 15_000), Act::Wait);
        assert_eq!(decide(&mut c, at(180), 15_033), Act::Rescue);
    }

    #[test]
    fn a_slow_arrival_that_starts_its_event_within_the_wait_is_never_rescued() {
        // #966: on a slow runner the reservation outlived the load by more
        // than a second before the arrival event started.
        let mut c = loading();
        let arriving = seen(true, false, false, true);
        assert_eq!(decide(&mut c, arriving, 1000), Act::Wait);
        assert_eq!(decide(&mut c, arriving, 1000 + 2500), Act::Wait);
        assert_eq!(
            decide(&mut c, seen(false, false, true, true), 3600),
            Act::Promote
        );
    }

    #[test]
    fn a_good_arrival_is_never_rescued_and_becomes_the_last_good_one() {
        // As watched live: the map change's flow plays, Link's update
        // stops for the load, and comes back as the arrival event starts,
        // the reservation cleared and the change still whole.
        let mut c = Clock::default();
        let go = seen(false, false, true, false);
        let arrived = seen(false, false, true, true);
        assert_eq!(decide(&mut c, go, 0), Act::Wait);
        c.armed = true;
        // As watched: the reservation outlives the load for 130 ms, then
        // the arrival event starts.
        let arriving = seen(true, false, false, true);
        assert_eq!(decide(&mut c, arriving, 5744), Act::Wait);
        assert_eq!(decide(&mut c, arrived, 5871), Act::Promote);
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
        c.armed = true;
        assert_eq!(decide(&mut c, written, 20), Act::Promote);
    }

    #[test]
    fn a_load_with_no_change_arms_nothing_for_the_next() {
        let mut c = loading();
        let reload = seen(false, false, false, false);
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
        assert_eq!(run(&mut c, stuck, 60, 0, 4000), None);
        decide(&mut c, seen(true, false, true, false), 4100);
        let at = run(&mut c, stuck, 60, 4200, 20_000);
        assert_eq!(at.map(|t| t - 4200), Some(5008));
    }

    #[test]
    fn rescues_go_to_the_last_good_arrival_then_the_start_then_stop() {
        assert_eq!(target(0, true), Target::Last);
        assert_eq!(target(0, false), Target::Start);
        assert_eq!(target(1, true), Target::Start);
        assert_eq!(target(2, true), Target::GiveUp);
    }
}
