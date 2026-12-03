//! The world clock, and where it sits. The hook's `Ask::Time` walks to it to
//! set it, and `zootr_live::dev::Dev::clock` walks the same chain to read it,
//! so the numbers live here. What the clock does on its own is in
//! `docs/research/world-clock.md`.

/// The clock object in the WorldMgr.
pub const WORLD_CLOCK: usize = 0x510;
/// The running clock in the clock object: seconds since midnight, a u32.
/// It wraps midnight, so a live clock is always under a day.
pub const SECONDS: usize = 0x28;
