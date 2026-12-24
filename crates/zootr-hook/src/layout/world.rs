//! What runs the world: its events, its clock and its effects.

use super::At;
use super::actor::{ActorLink, Buffer};

super::layout! {
    /// What plays the game's events, one at a time.
    EventManager {
        /// The game's frames since the last event ended (watched at 2 to 30
        /// frames a second, 2026-12-22).
        FRAMES: u32 = 0x14,
        PLAYING: At<Event> = 0x68,
        /// The name of the event an arrival has reserved, empty once it
        /// starts. Set, with no map loading and no event playing, the screen
        /// is an arrival's black: not yet play.
        ARRIVAL: At<u8> = 0xc0,
    }

    Event {}

    /// What asks the event manager for an event.
    EventRequest [0x1b20] {
        ARGUMENT_ROOM: u32 = 0x0,
        ARGUMENTS: At<Argument> = 0x8,
        ARGUMENT_COUNT: u32 = 0x10,
        STARTER: ActorLink = 0x1950,
        /// Released like the starter's. The hook sets no actor in it.
        OTHER: ActorLink = 0x1968,
        EVENT: Buffer = 0x1a90,
    }

    Argument [0xc8] {
        KIND: u32 = 0x0,
        KEY: Buffer = 0x8,
        /// What it is, by its kind.
        TEXT: usize = 0x98,
        BOOL: u8 = 0x98,
    }

    /// What keeps the time. The hook asks it to set it, and what the clock
    /// does on its own is in `docs/research/world-clock.md`.
    World {
        CLOCK: At<Clock> = 0x510,
    }

    Clock {
        /// Since midnight, which it wraps at: a live clock is always under a
        /// day.
        SECONDS: u32 = 0x28,
    }

    /// The game's systems, each found by its number.
    Systems {}

    /// What makes condition sensors, such as a song's around Link. It holds
    /// one at a time.
    ConditionSensors {}

    /// What shows the game's effects.
    Effects {
        /// The effect file's field records.
        FIELDS: EffectFields = [0x8, 0x18, 0x0, 0x28],
    }

    EffectFields {}
}
