//! What the build scripts share: the dump they read, the file they write for
//! their crate to include, and what cargo runs them again for.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::{Given, OOT_DUMP, OOT_LOCK, root};

/// The Rust, and each file it was made from. Every one of them is there:
/// cargo runs a script again on each build for a file that isn't.
pub(crate) struct Made {
    pub rust: String,
    pub from: Vec<PathBuf>,
}

/// All that a build script does: writes `file`, which `made` makes of what the
/// build is given, and tells cargo what it was made from.
pub(crate) fn run(file: &str, made: impl FnOnce(&Given) -> Result<Made>) -> Result<()> {
    let of_cargo = |name| std::env::var_os(name).with_context(|| format!("cargo sets {name}"));
    let root = root(Path::new(&of_cargo("CARGO_MANIFEST_DIR")?))?;
    let made = made(&Given::here(root)?)?;
    std::fs::write(Path::new(&of_cargo("OUT_DIR")?).join(file), made.rust)?;
    for var in [OOT_DUMP, OOT_LOCK] {
        println!("cargo::rerun-if-env-changed={var}");
    }
    for file in made.from {
        println!("cargo::rerun-if-changed={}", file.display());
    }
    Ok(())
}
