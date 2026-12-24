//! Getting Link around a map of the running game: walking a route, using
//! what's there, and reading where he is. The map itself, its graph and its
//! routes are [`zootr_derive::nav`].

pub mod act;
pub mod breach;
pub mod door;
pub mod drive;
pub mod fish;
pub mod here;
pub mod leap;
mod moved;
pub mod plan;
pub mod reach;
pub mod scene;
pub mod shove;
#[cfg(test)]
pub(crate) mod sim;
pub mod sink;
pub mod touched;
pub mod trace;
pub mod went;
