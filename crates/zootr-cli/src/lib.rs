//! The `zootr` command line: its arguments, its commands and `probe`.

// Every module of the library at the name the code here already calls it
// by, so a file that moves up from the library needs no edit.
#[allow(unused_imports)]
use zootr::*;
// The library's test macros, by their bare names.
#[cfg(test)]
#[macro_use]
extern crate zootr;

pub mod cli;
pub mod probe;
