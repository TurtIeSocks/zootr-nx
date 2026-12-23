//! `zootr probe guard`: the name guard (`known/guard.rs`) over another
//! checkout, with this build and the open dump. CI guards a pull request
//! this way with a binary built from main, so the request's own code never
//! has to build or run where the dump is.

use std::path::PathBuf;

use anyhow::{Result, bail, ensure};
use clap::Subcommand;

use zootr_game::known;

#[derive(Subcommand)]
pub enum Probe {
    /// Game names written as text in a checkout: each as `file:line: name`,
    /// by the checkout's own `guard.toml`. Fails on any.
    Guard {
        /// The checkout's workspace root.
        root: PathBuf,
    },
}

pub(super) fn run(probe: Probe) -> Result<()> {
    let Probe::Guard { root } = probe;
    ensure!(
        known::names_loaded(),
        "the dump's names didn't load, so nothing would be found"
    );
    let found = known::guard::scan(&root, known::is_dump_name)?;
    let mut lines: Vec<&String> = found.shaped.iter().chain(&found.in_dump).collect();
    lines.sort_unstable();
    lines.dedup();
    for line in &lines {
        println!("{line}");
    }
    if !lines.is_empty() {
        bail!(
            "{} of the game's names written as text. Use a `known::*` const \
             (`n!(0x…)`, hash from `zootr probe hash`), a logic vocabulary \
             word, or a made-up name in a test",
            lines.len()
        );
    }
    println!("no game name written as text");
    Ok(())
}
