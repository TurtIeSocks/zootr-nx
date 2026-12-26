//! The Gold Skulltulas and heart pieces a seed leaves unshuffled, which hold
//! what the game gives them. The map can show where each is and whether Link
//! can get it, beside the seed's own checks.

use std::collections::HashSet;

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::checks::ItemCheck;
use crate::generate::Spot;
use crate::known::item;
use crate::scrubs;
use crate::seed_names::SeedNames;
use crate::shuffle::Placement;
use crate::{holders::roster, places};

/// Each Skulltula and heart piece some setting shuffles that isn't one of
/// the `dealt` checks, once.
pub fn checks(romfs: &Romfs, dealt: impl IntoIterator<Item = u64>) -> Result<Vec<ItemCheck>> {
    let mut seen: HashSet<u64> = dealt.into_iter().collect();
    let mut every = roster::every(romfs)?;
    every.retain(|c| gives(&c.item) && seen.insert(c.hash));
    Ok(every)
}

/// Whether a check whose vanilla item is `item` is one of them: a Skulltula
/// or a heart piece.
pub fn gives(item: &str) -> bool {
    [item::TOKEN_GOLD, item::OBJ_HEART_PIECE]
        .iter()
        .any(|i| i.get() == item)
}

/// [`checks`] as spots holding their own item, for a seed dealing `dealt`.
pub fn spots(romfs: &Romfs, dealt: &[Spot]) -> Result<Vec<Spot>> {
    let left = checks(romfs, dealt.iter().map(|s| s.hash))?;
    let names = SeedNames::load(romfs, left.iter().map(|c| &c.item))?;
    let mut spots: Vec<Spot> = left.iter().map(|c| spot(c, &names)).collect();
    places::fill(romfs, &mut spots)?;
    Ok(spots)
}

/// `check` holding its own item. A scrub's own Bool is the seed's, there
/// only once it's shuffled: unshuffled, the game's says it sold.
fn spot(check: &ItemCheck, names: &SeedNames) -> Spot {
    let item = check.item;
    let sold = scrubs::at(check.hash).and_then(|s| s.vanilla_sold);
    Spot {
        taken: sold.iter().map(ToString::to_string).collect(),
        ..Spot::new(&Placement { check, item }, names)
    }
}
