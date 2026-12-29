//! Signs as checks: the first read of a sign, plaque, tablet or headstone
//! gives the seed's item, then it reads as before.
//!
//! Each placement of a readable sign is its own check, keyed by its hash.
//! Its read runs an `EventSetting` row: the one its placement names, or its
//! pack's. A dealt sign's placement names a row of its own instead, whose
//! entry is a copy of the vanilla one with a grant after each read (`event`).
//! Goron City's cut-the-right-signs puzzle stays as it is. Until its item
//! is taken, a dealt sign stands as its marked copy, and its vanilla twin
//! from the load after (`place`). One that never moves reads past its own
//! solid part (`prompt`).

mod event;
mod place;
mod prompt;
#[cfg(test)]
mod tests;

pub use event::{give, rows};
pub use place::{SUNK, driven, exps, leave_solid, marked, place, shown};
pub use prompt::write as see_past;

pub use crate::holders::signs::*;
