//! The MCP server player agents drive the game through: the `zootr`
//! server's tools, the frame each runs in, the run, and the stream it
//! speaks over.

mod boxes;
mod build;
mod check;
mod end;
#[cfg(test)]
mod fake;
#[cfg(test)]
mod fake_world;
mod frame;
mod log;
mod questions;
pub mod relay;
mod report;
mod run;
mod said;
mod server;
mod shots;
mod slot;
mod start;
pub mod stream;
pub mod timings;
mod world;

pub use build::{Build, word as build_word};
pub use check::{Checked, check};
pub use end::{End, Finished};
pub use frame::{Play, Reach, Run, SENSE};
pub use report::Reported;
pub use said::{Clock, Kind, Link, Said};
pub use server::Server;
pub use shots::{Evidenced, Files};
pub use slot::Slot;
pub use start::{Question, Setup, Start};
pub use stream::{Ended, serve};
pub use world::{Times, World};

/// `held`, locked. A call that panicked while it held it leaves it as it
/// was: what one call did never stops the next.
fn lock<T>(held: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock().unwrap_or_else(|e| e.into_inner())
}
