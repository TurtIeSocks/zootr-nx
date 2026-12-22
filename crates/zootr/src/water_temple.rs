//! The Water Temple's mouth at the bottom of Lake Hylia.
//!
//! An air wall stands over it while the Water sage's quest is short of past a
//! step, which is how vanilla keeps Link out until he's done Ice Cavern. A
//! seed that deals the Hookshot before that leaves the mouth walled while
//! logic already promises it to `iron-boots and zora-tunic and hookshot`
//! (`areas/water-temple/links.toml`), so the temple can't be opened at all: the shutter
//! behind the wall opens only on the chain demo, and the demo needs the switch
//! Link hooks, which he can't reach through the wall (issue #560).
//!
//! So in a randomizer the wall goes, the way a quiet enemy does
//! (`checks::take_out`). The shutter stays shut until Link hooks the switch, and
//! the switch takes his control only while he wears the Iron Boots, so the
//! entrance keeps exactly the need its logic rule names. The quest is left
//! alone: fifteen other edges read it, from the King Zora talk to the Ice
//! Cavern arrival.
//!
//! The child lake places the same wall over the same spot. It stays: there's
//! no door to reach there, and no Iron Boots for a child to swim down with.

use anyhow::Result;
use oot_api::{Placement, placement};
use ounce_formats::Byml;

use crate::checks::{actors_mut, hash_of, take_out};

/// The wall over the mouth, in the adult lake.
const WALL: Placement = placement!(2935529029587700987);

/// Take the wall out of `root`, a map's placements, in a randomizer. A
/// Vanilla+ Link meets the sage's step before he holds what the mouth
/// needs. Returns whether it went.
pub fn open(root: &mut Byml, randomized: bool) -> Result<bool> {
    if !randomized {
        return Ok(false);
    }
    for actor in actors_mut(root)? {
        if hash_of(actor) != Some(WALL.hash) {
            continue;
        }
        take_out(actor)?;
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use ounce_formats::Romfs;

    use super::*;
    use crate::checks::{NEVER, actors, banc_files, load_banc};
    use crate::game::dev_dump;
    use crate::known::{Name, flag, map};
    use crate::world::presence_of;

    /// The lake's map file for `era` (`Adult`, `Child`).
    fn lake(romfs: &Romfs, era: &Name) -> String {
        let name = format!("{}_Dynamic", era.get());
        (banc_files(romfs).unwrap().into_iter())
            .find(|rel| rel.contains(&name))
            .unwrap()
    }

    /// The wall's gate in `root`, shown as the game reads it, or `None` where
    /// this map has no wall of ours.
    fn wall(root: &Byml) -> Option<String> {
        let actor = actors(root)
            .unwrap()
            .iter()
            .find(|a| hash_of(a) == Some(WALL.hash))?;
        Some(presence_of(actor).unwrap().to_string())
    }

    #[test]
    fn the_wall_over_the_adult_mouth_goes() {
        let Some(romfs) = dev_dump() else { return };
        let rel = lake(&romfs, map::HYRULE_FIELD_ADULT);
        let mut root = load_banc(&romfs, &rel).unwrap().root;
        assert_eq!(
            wall(&root),
            Some(format!("!{}", flag::SAGE_OF_WATER_IS_AFTER_STEP03_EXP)),
            "{rel}"
        );
        let game = wall(&root);
        assert!(!open(&mut root, false).unwrap());
        assert_eq!(wall(&root), game, "a Vanilla+ game's wall moved");
        assert!(open(&mut root, true).unwrap());
        assert_eq!(wall(&root), Some(NEVER.into()));
    }

    #[test]
    fn the_child_lakes_copy_of_the_wall_stays() {
        let Some(romfs) = dev_dump() else { return };
        let rel = lake(&romfs, map::HYRULE_FIELD_CHILD);
        let mut root = load_banc(&romfs, &rel).unwrap().root;
        assert!(!open(&mut root, true).unwrap(), "{rel}");
    }
}
