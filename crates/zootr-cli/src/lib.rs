//! The `zootr` command line: its arguments and its commands.

// Every module of the library at the name the code here already calls it
// by, so a file that moves up from the library needs no edit.
#[allow(unused_imports)]
use zootr::*;
// The developer commands' the same way.
#[allow(unused_imports)]
use zootr_devtools::*;
// The upper layer's too. `ap` and `map` are in both: the upper
// one re-exports the library's, so it is the one named.
#[allow(unused_imports)]
use zootr_live::*;
#[allow(unused_imports)]
use zootr_live::{ap, map};
// The library's test macros, by their bare names.
#[cfg(test)]
#[macro_use]
extern crate zootr;

pub mod cli;
