//! Lists every data file under `data/` with its text, for `data`: every
//! loader takes its files from this one list.

use std::path::{Path, PathBuf};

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

fn main() {
    logic_files();
}

fn logic_files() {
    let logic = manifest_dir().join("data");
    println!("cargo:rerun-if-changed={}", logic.display());
    let mut files = Vec::new();
    collect(&logic, &mut files);
    files.sort();
    let mut out = String::from("&[\n");
    for f in &files {
        let rel = f
            .strip_prefix(&logic)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        out += &format!("    ({rel:?}, include_str!({:?})),\n", f.to_str().unwrap());
    }
    out += "]\n";
    let dest = out_dir().join("logic_files.rs");
    std::fs::write(dest, out).unwrap();
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
            .path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|e| e == "toml") {
            files.push(path);
        }
    }
}
