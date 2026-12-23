//! What answers a developer's questions: `zootr probe` about the game's
//! data, most of `zootr logic` about the logic, `zootr selftest`, and `zootr
//! app`, which drives the desktop app. The command line runs them, and
//! nothing here is a player's.

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

#[cfg(unix)]
pub mod app;
pub mod audits;
pub mod probe;
pub mod selftest;
