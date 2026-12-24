//! Fishsanity: each fish of the fishing pond is a check, given once Link
//! lands it, kept or let go.
//!
//! The pond places 18 bass and a loach per era's file, 38 placements, each
//! its own check. The flow never learns which fish was landed, so the hook
//! names it: each fish is a spot, and the catch's size read sets the
//! landed fish's `Landed` Bool (`zootr-hook/src/game/fish.rs`). The catch
//! flow's gate then gives each fish landed and not yet got (`flow`).

mod display;
mod flow;
pub mod look;
#[cfg(test)]
mod tests;

pub use display::Display;
pub(crate) use display::Holder;
pub use flow::give;

pub use crate::holders::fish::*;
