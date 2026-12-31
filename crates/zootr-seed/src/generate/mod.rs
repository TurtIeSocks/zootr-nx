//! Builds a seed's mod and reports what it placed.
//!
//! The options and report types live in `extras` and `report`, the dealing
//! of a seed in `seed`, and the mod's files in `write`. Putting it on the
//! targets is `crate::install`.

mod bench;
mod deal;
pub mod exclude;
mod extras;
#[cfg(any(test, feature = "fixture"))]
pub mod fixture;
mod frozen;
mod listing;
mod log;
mod need;
pub mod plando;
pub mod preview;
mod report;
mod rolled;
mod seed;
mod stamp;
mod throwaway;
pub use deal::DOOR_TRIES;
mod write;

#[cfg(test)]
pub(crate) mod tests;

pub use bench::{Bench, bench};
pub use extras::{Drafts, Extras};
pub use frozen::spend_sim;
pub use log::About;
pub use report::{
    Held, IMPOSSIBLE, Report, RoundEvent, SPOILER, SpecialHint, Start, StoneHint, StoneWay, Told,
    Written,
};
pub use rolled::Rolled;
pub(crate) use seed::world_of;
pub use seed::{frozen, generate, known_game};
pub use stamp::{STAMP, Stamp, VERSION, keeps, seed_key, seed_stamp, stamped_seed};
pub use throwaway::throwaway;
pub use write::write_mod;

pub use crate::spots::{Door, DoorKind, Spot, kind, u64_text};
