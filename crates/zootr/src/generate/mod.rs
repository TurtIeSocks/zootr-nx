//! Builds a seed's mod and reports what it placed.
//!
//! The options and report types live in `extras` and `report`, the dealing
//! of a seed in `seed`, the mod's files in `write`, putting it on the
//! targets in `install`, and one seed built and put where it goes in
//! `place`.

mod args;
mod bench;
mod deal;
pub mod exclude;
mod extras;
mod frozen;
mod install;
pub mod kind;
mod log;
mod need;
mod place;
pub mod plando;
mod report;
mod rolled;
mod seed;
mod stamp;
pub use deal::DOOR_TRIES;
mod write;

#[cfg(test)]
pub(crate) mod tests;

pub use args::SeedArgs;
pub use bench::{Bench, bench};
pub use extras::{Drafts, Extras};
pub use frozen::spend_sim;
#[cfg(any(test, feature = "fixture"))]
pub use install::INSTALLS;
pub use install::{install, install_stamped, refresh, running, throwaway, uninstall};
pub use log::About;
pub use place::{Out, Placed, Put, place, place_warned};
pub use report::u64_text;
pub use report::{
    Door, DoorKind, Held, IMPOSSIBLE, Report, RoundEvent, SPOILER, Spot, Start, StoneHint,
    StoneWay, Written,
};
pub use rolled::Rolled;
pub(crate) use seed::world_of;
pub use seed::{frozen, generate, known_game, shuffle};
pub use stamp::{Stamp, VERSION, keeps, seed_key, seed_stamp, stamped_seed};
pub use write::write_mod;
