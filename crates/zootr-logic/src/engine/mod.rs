//! The engine: plays a world and says what gets Link where. It knows places,
//! the ways between them and what each asks, and nothing of how they were
//! built: item and flag names are text it only compares.
//!
//! A [`Graph`] is the world, a [`Need`] what a way or a check asks, and
//! [`Have`] what Link holds. [`Graph::play`] collects all he can reach,
//! [`Fewest`] and [`sets::Sets`] find what a check still takes.

mod fewest;
#[cfg(any(test, feature = "fixture"))]
pub mod fixture;
mod graph;
mod need;
pub mod opened;
mod play;
mod search;
pub mod sets;
mod way;
pub mod worst;

pub use fewest::Fewest;
pub use graph::{Edge, Gives, Got, Graph, Location, Place, Play, Source};
pub use need::{Have, Need, texts};
pub use play::Past;
