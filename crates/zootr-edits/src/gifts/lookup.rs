//! What counts as a gift where one is shown: every check no chest of the
//! game's holds.

use super::*;

/// Saria's and Zelda's, every business scrub's, shop slot's, cow's and
/// minigame prize chest's, and the Goron pot's.
pub fn is_gift(check: &ItemCheck) -> bool {
    of(check).is_some()
        || is_prize(check)
        || scrubs::of(check).is_some()
        || shops::is_shop(check)
        || pickups::is_pickup(check)
        || cows::is_cow(check)
        || crate::fish::is_fish(check)
        || crate::signs::is_sign(check)
        || crate::fairies::is_fairy(check)
        || crate::goron_pot::is_pot(check)
}

/// Whether `holder` is a gift's: a giver's name, a scrub's, a shop slot's,
/// a cow's, a fish's, a sign's or a thief's.
pub fn is_giver(holder: &str) -> bool {
    GIFTS.iter().any(|g| g.giver == holder)
        || holder.starts_with(scrubs::HOLDER)
        || shops::is_holder(holder)
        || cows::is_holder(holder)
        || crate::fish::is_holder(holder)
        || crate::signs::is_holder(holder)
        || crate::fairies::is_holder(holder)
        || holder == pickups::THIEF
        || crate::goron_pot::is_holder(holder)
}
