//! What answers a developer's questions: `zootr probe` about the game's
//! data, most of `zootr logic` about the logic, and `zootr selftest`. The
//! command line runs them, and nothing here is a player's.

// Every module of the library and of `zootr-live` at the name the code
// here already calls it by, as in `zootr-cli`. `ap` and `map` are in both:
// the upper one re-exports the library's, so it is the one named.
#[allow(unused_imports)]
use zootr::*;
#[allow(unused_imports)]
use zootr_live::*;
#[allow(unused_imports)]
use zootr_live::{ap, map};
// The library's test macros, by their bare names.
#[cfg(test)]
#[macro_use]
extern crate zootr;

pub mod audits;
pub mod probe;
pub mod selftest;
