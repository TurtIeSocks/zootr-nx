//! What a holder drops for the item it holds: the pickup itself where one
//! shows it, a stand-in built on a template otherwise.

use super::DROP;
use crate::known::{ItemName, item};

/// A pickup that gives a major item with its get, the stand-ins' template.
pub(super) const TEMPLATE: &ItemName = item::OBJ_ARROW_FIRE;
/// The template of a stand-in a holder drops: a pickup that gives with the
/// same get, but falls, bounces and lands as drops do. One built on
/// [`TEMPLATE`], which lies placed and never falls, drops through the floor
/// (Mac, 2026-11-14).
pub(super) const DROPPED: &ItemName = item::OBJ_SHIELD_DEKU;
/// Pickups the game only places, never drops. They have no contact with
/// the ground, so a holder drops a stand-in for them.
pub(super) const PLACED_ONLY: [&ItemName; 2] = [item::OBJ_HEART_PIECE, item::OBJ_HEART_CONTAINER];
/// A pickup that flies: placed inside a rock it left it unbroken, and
/// Link took it (played 2026-12-28). A stand-in for it stays put, and the
/// hook tells its get from a wild fairy's.
pub(super) const FLIES: &ItemName = item::OBJ_FAIRY;
/// World pickups already, which a holder gives as they are.
const PICKUP: &str = "Obj_";
/// A chest's rupee, which a holder drops as the floor rupee of its color:
/// a stand-in rupee pays 1 (Mac, 2026-11-14).
const CHEST_RUPEE: &str = "TBox_Rupee_";
const FLOOR_RUPEE: &str = "Obj_Rupee_";
/// The pack files of a pickup that lands: its contact with the ground.
#[cfg(test)]
pub(super) const LANDS: &str = "Phive/ContactCollectionEntityParam/HitOnlyGroundAndObject";

/// The pickup a holder places for `item` as it is, when there is one that
/// shows where it's put: one that stays there, and lands when the holder
/// `dropped` it.
pub fn pickup_for(item: &ItemName, dropped: bool) -> Option<String> {
    let pickup = match item.strip_prefix(CHEST_RUPEE) {
        Some(color) => format!("{FLOOR_RUPEE}{color}"),
        None => item.starts_with(PICKUP).then(|| item.to_string())?,
    };
    let falls = !PLACED_ONLY.iter().any(|p| **p == *pickup);
    (*FLIES != *pickup && (falls || !dropped)).then_some(pickup)
}

/// The pickup a stand-in for what `field` names is built on.
pub(super) fn template_for(field: &str) -> &'static str {
    match field {
        DROP => DROPPED,
        _ => TEMPLATE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::GYAML;
    use crate::known::item;

    #[test]
    fn a_chest_rupee_drops_as_the_floor_rupee_and_a_major_item_as_a_stand_in() {
        needs_names!();
        assert_eq!(
            pickup_for(item::T_BOX_RUPEE_RED, true).as_deref(),
            Some(item::OBJ_RUPEE_RED.get())
        );
        assert_eq!(
            pickup_for(item::OBJ_HEART_PIECE, false).as_deref(),
            Some(item::OBJ_HEART_PIECE.get())
        );
        assert_eq!(pickup_for(item::SHIELD_MIRROR, false), None);
    }

    #[test]
    fn a_fairy_is_a_stand_in_that_stays_put() {
        needs_names!();
        assert_eq!(pickup_for(item::OBJ_FAIRY, true), None);
        assert_eq!(pickup_for(item::OBJ_FAIRY, false), None);
    }

    /// Whatever a check may lie as is taken by a touch and comes back on a
    /// hook or the Boomerang: the game's own pickup as it is or as
    /// `touch::write` edits it, or a stand-in, which borrows what its
    /// template lacks.
    #[test]
    fn everything_a_check_lies_as_is_taken_by_a_touch_and_fetched() {
        use crate::standins::touch::{WAIT, fetched, unasked};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pool = crate::holders::roster::all(&romfs).unwrap();
        let lying: std::collections::BTreeSet<String> = (pool.iter())
            .filter_map(|c| pickup_for(&c.item, false))
            .filter(|actor| !WAIT.iter().any(|w| **w.item == **actor))
            .collect();
        for actor in &lying {
            let pack = ounce_romfs::ActorPack::load(&romfs, actor).unwrap();
            assert_eq!(unasked(&pack).unwrap(), Some(true), "{actor}");
            assert!(fetched(&pack).unwrap(), "{actor}");
        }
    }

    /// A Triforce piece, a soul or any other item of our own is always a
    /// stand-in, so it's taken by a touch and fetched like the rest.
    #[test]
    fn our_own_items_lie_and_drop_as_stand_ins() {
        for item in crate::known::ours::ours() {
            assert_eq!(pickup_for(&item, true), None, "{item}");
            assert_eq!(pickup_for(&item, false), None, "{item}");
        }
    }

    #[test]
    fn a_heart_piece_a_holder_drops_is_a_stand_in_that_lands() {
        needs_names!();
        assert_eq!(pickup_for(item::OBJ_HEART_PIECE, true), None);
        assert_eq!(pickup_for(item::OBJ_HEART_CONTAINER, true), None);
        assert_eq!(template_for(DROP), DROPPED);
        assert_eq!(template_for(GYAML), TEMPLATE);
    }
}
