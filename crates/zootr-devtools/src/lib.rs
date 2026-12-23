//! What answers a developer's questions: `zootr probe` about the game's
//! data, most of `zootr logic` about the logic, and `zootr selftest`. The
//! command line runs them, and nothing here is a player's.

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

pub mod audits;
pub mod probe;
pub mod selftest;
