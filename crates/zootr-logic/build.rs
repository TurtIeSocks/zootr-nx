//! Lists every data file under `data/` with its text, for a release build's
//! `data`: every loader takes its files from this one list.

use std::path::PathBuf;

#[path = "src/walk.rs"]
mod walk;

/// This crate's folder, read when the script runs. `env!` would bake in the
/// checkout that compiled the script, and a target folder shared between
/// checkouts (the dump runners' cache) reuses the script after that
/// checkout is gone.
fn manifest_dir() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .expect("cargo sets CARGO_MANIFEST_DIR for build scripts")
        .into()
}

fn out_dir() -> PathBuf {
    std::env::var_os("OUT_DIR")
        .expect("cargo sets OUT_DIR for build scripts")
        .into()
}

/// Only a release build holds the data. Any other reads the checkout it was
/// built in, so an edited file is no change to this crate.
fn main() {
    println!("cargo:rustc-check-cfg=cfg(logic_built_in)");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("PROFILE").is_some_and(|p| p == "release") {
        println!("cargo:rustc-cfg=logic_built_in");
        logic_files();
    }
}

fn logic_files() {
    let logic = manifest_dir().join("data");
    println!("cargo:rerun-if-changed={}", logic.display());
    let mut files = Vec::new();
    walk::tomls(&logic, &mut files).unwrap_or_else(|e| panic!("reading {}: {e}", logic.display()));
    files.sort();
    let mut out = String::from("&[\n");
    for f in &files {
        let rel = walk::rel(&logic, f).unwrap();
        out += &format!("    ({rel:?}, include_str!({:?})),\n", f.to_str().unwrap());
    }
    out += "]\n";
    let dest = out_dir().join("logic_files.rs");
    std::fs::write(dest, out).unwrap();
}
