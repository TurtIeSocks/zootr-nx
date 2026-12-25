//! What the build scripts share: the dump they read, the file they write for
//! their crate to include, and what cargo runs them again for.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::{OOT_DUMP, dump_at, root};

/// The Rust, and each file it was made from. Every one of them is there:
/// cargo runs a script again on each build for a file that isn't.
pub(crate) struct Made {
    pub rust: String,
    pub from: Vec<PathBuf>,
}

/// All that a build script does: writes `file`, which `made` makes of the
/// workspace's root and the dump, and tells cargo what it was made from.
pub(crate) fn run(
    file: &str,
    made: impl FnOnce(&Path, Option<&Path>) -> Result<Made>,
) -> Result<()> {
    let of_cargo = |name| std::env::var_os(name).with_context(|| format!("cargo sets {name}"));
    let root = root(Path::new(&of_cargo("CARGO_MANIFEST_DIR")?))?;
    let dump = dump_at(&root, std::env::var_os(OOT_DUMP).as_deref())?;
    let made = made(&root, dump.as_deref())?;
    std::fs::write(Path::new(&of_cargo("OUT_DIR")?).join(file), made.rust)?;
    println!("cargo::rerun-if-env-changed={OOT_DUMP}");
    for file in made.from {
        println!("cargo::rerun-if-changed={}", file.display());
    }
    Ok(())
}
