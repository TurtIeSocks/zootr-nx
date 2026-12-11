//! The logic parser: reads the logic data under `data/` into plain Rust
//! values. The library (`zootr`) interprets them.
//!
//! It knows no game names, no dump and no settings: a rule is an [`Expr`]
//! of words and a rule file is plain values, an `era` among them a word.
//! The files are built in by [`build.rs`](../build.rs) and read the same
//! from disk, each entry keeping its [`data::Origin`].

pub mod data;
pub mod files;
pub mod lang;

pub use data::{BUILT_IN, LOGIC_DIR, Origin};
pub use lang::{Expr, flag_hash, parse};
