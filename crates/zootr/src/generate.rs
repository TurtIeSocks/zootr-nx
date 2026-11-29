//! Builds a seed's mod and reports what it placed.
//!
//! The options and report types live in `extras` and `report`, the dealing
//! of a seed in `seed`, the mod's files in `write`, and putting it on the
//! targets in `install`.

mod extras;
mod install;
pub mod plando;
mod report;
mod seed;
pub(crate) use seed::DOOR_TRIES;
mod write;

#[cfg(test)]
mod tests;

pub use extras::{Drafts, Extras};
#[cfg(test)]
pub(crate) use install::INSTALLS;
pub use install::{install, running, throwaway, uninstall};
pub(crate) use report::u64_text;
pub use report::{Door, Held, Report, RoundEvent, SPOILER, Spot, Start, Written};
pub use seed::{generate, known_world, shuffle, time_seed};
pub use write::write_mod;
