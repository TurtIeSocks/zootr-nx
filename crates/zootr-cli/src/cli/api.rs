//! `zootr api`: the lock `oot-api` builds from on a machine with no dump.

use anyhow::{Context, Result};
use clap::Subcommand;
use oot_dump::{Dump, LOCK, root, uses};

#[derive(Subcommand)]
pub(super) enum ApiCommand {
    /// Write the lock again from the workspace's dump: each quest step and
    /// placement our source uses, and nothing else. Run it after using a
    /// new one. One the game doesn't have is an error, and leaves the lock
    /// as it was.
    Lock,
}

pub(super) fn api(ApiCommand::Lock: ApiCommand) -> Result<()> {
    let root = root(&std::env::current_dir()?)?;
    let lock = uses::lock(&root, &Dump::open(&root.join(oot_api::DUMP))?)?;
    std::fs::write(root.join(LOCK), lock.to_string()).context(LOCK)?;
    let (quests, placements) = (lock.quests.len(), lock.placements.len());
    println!("{LOCK}: {quests} quests, {placements} placements");
    Ok(())
}
