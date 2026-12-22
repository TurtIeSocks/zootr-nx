//! Rebuilds this crate when a `checks.toml` is added to the logic data: its
//! macro can only watch the files it has read.

fn main() {
    println!("cargo:rerun-if-changed=../zootr-logic/data/areas");
}
