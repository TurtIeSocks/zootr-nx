//! The logic data tree, read by the parser in `zootr-logic`: every
//! `*.toml` under its `data/`, built into the binary or read from disk the
//! same way, each entry keeping its [`Origin`]. Re-exported here so the
//! rule loaders take it by one path. [`super::whole`] holds every file to
//! having a loader.

pub use crate::data::{
    BUILT_IN, LOGIC_DIR, Lines, Origin, Placed, built_in, pairs, read, unparsed,
};
pub use crate::{debug_but_origin, placed};
