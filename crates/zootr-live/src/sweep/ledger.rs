//! The check ledger with the sweep's column: how the sweep triggers each
//! dealt check, or why it skips it.

use anyhow::Result;
use ounce_romfs::Romfs;

use super::night;
use super::plan::{self, Planned};
use zootr_seed::ledger::{self, Ledger};

/// The ledger, with every shuffle on.
pub fn build(romfs: &Romfs) -> Result<Ledger> {
    planned(romfs).map(|(ledger, _)| ledger)
}

/// [`build`], with the sweep's plan of each dealt check: where its giver
/// stands, for a photo.
pub(crate) fn planned(romfs: &Romfs) -> Result<(Ledger, Vec<Planned>)> {
    let mut planned = Vec::new();
    let ledger = ledger::build(romfs, |spots| {
        planned = plan::plan(romfs, spots)?;
        Ok((planned.iter())
            .map(|p| (p.spot.hash, night::how(&p.trigger)))
            .collect())
    })?;
    Ok((ledger, planned))
}
