//! Which scrubs a seed edits, and how each one's item sells.

use std::collections::HashMap;

use super::{SCRUBS, Scrub};
use crate::checks::{self, Dropped};
use crate::known::ItemName;
use crate::settings::Scrubs;

/// The families whose items have no get animation: songs, medallions and
/// spiritual stones. The vanilla sale shows the item in Link's hands before
/// handing it over, and the talk of a scrub holding one of these never
/// started, so they take the plain grant and a talk that never names them
/// in the placement.
const PLAIN: [&str; 3] = ["Item_Melody_", "Item_Medal_", "Item_Stone_"];

/// Whether `item` sells through the plain grant.
pub fn plain(item: &ItemName) -> bool {
    PLAIN.iter().any(|family| item.starts_with(family))
}

/// Every scrub `scrubs` deals, each with the item it sells. Each is
/// edited, its own item too, so its talk passes its own price, and a dealt
/// repeat spot never sells its ammo.
pub(super) fn edits(
    drops: &HashMap<u64, Dropped>,
    scrubs: Scrubs,
) -> impl Iterator<Item = (&'static Scrub, &ItemName)> {
    (SCRUBS.iter().filter(move |s| s.dealt(scrubs)))
        .map(|s| (s, checks::item_at(drops, s.hash(), s.item)))
}
