//! Picking up what lies out, a broken holder's drop included, and telling a
//! neighbour's drop from the spot's own.

use std::time::Duration;

use anyhow::{Result, ensure};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use super::{BEAT, Sweeper};
use crate::dev::collect::collect;
use crate::dev::{EventPlaying, evidence, poll};
use crate::live::actors::{Actor, Hidden};
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::verdict::Evidence;
use crate::sweep::watch::{Other, lands_as, owned_as, pouch_table};
use zootr_derive::nav::kinds;
use zootr_edits::pickups::taken;
use zootr_edits::spots::Spot;
use zootr_game::known::ItemName;

/// How far from a broken holder its drop is looked for, in m: a thrown rock
/// breaks a few steps ahead, and the drop bounces on from there (the
/// Colossus, other machine, 2026-12-29).
const DROPPED: f32 = 8.0;
/// How far from its placement a pickup lying out may stand, in m.
const LYING: f32 = 1.0;
/// What ends the name of an item in Link's own hands: his ocarina stood
/// nearest a rock's drop (other machine, 2026-12-29).
const HELD: &str = "_Holder";
/// How long a pickup gets to show: a map still streams in as Link lands.
const SHOWS: Duration = Duration::from_secs(5);

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Take what `spot`'s broken holder at `at` dropped, unless it already
    /// landed or its get plays: `use` stepped onto the holder's spot, where
    /// most drops fall.
    pub(super) fn fetch(
        &mut self,
        spot: &Spot,
        at: [f32; 3],
        landed: &impl Fn(&Self) -> Result<bool>,
        evidence: &mut Evidence,
    ) -> Result<()> {
        if self.dev.state()?.event || landed(self)? {
            return Ok(());
        }
        if !self.take(spot, at, DROPPED, evidence)? {
            evidence.notes.push("no drop lies near it".into());
        }
        Ok(())
    }

    /// Take `spot`'s pickup, lying out at `at`.
    pub(super) fn pick_up(
        &mut self,
        spot: &Spot,
        at: [f32; 3],
        evidence: &mut Evidence,
    ) -> Result<()> {
        // The warp beside it may have been enough.
        if self.dev.state()?.event {
            return Ok(());
        }
        let took = self.take(spot, at, LYING, evidence)?;
        ensure!(took, "no pickup shows at its spot");
        Ok(())
    }

    /// Collect `spot`'s pickup within `reach` of `at`, once it shows, and
    /// say whether it did.
    fn take(
        &mut self,
        spot: &Spot,
        at: [f32; 3],
        reach: f32,
        evidence: &mut Evidence,
    ) -> Result<bool> {
        let mut found = None;
        poll(SHOWS, BEAT / 2, || {
            found = nearest(evidence::scene(self.dev)?, spot, at, reach);
            Ok(found.is_some())
        })?;
        let Some(found) = found else {
            return Ok(false);
        };
        match collect(self.dev, self.gd, &mut *self.input, &(&found).into()) {
            Ok(took) => evidence.notes.push(took.to_string()),
            // A warp for the next try, refused by the get of the last.
            Err(e) if e.is::<EventPlaying>() => {}
            Err(e) => return Err(e),
        }
        Ok(true)
    }
}

/// `spot`'s pickup nearest `at`, within `reach`, that the game shows: the
/// stand-in the seed made for it, else anything Link picks up that no
/// placement made, but what he holds himself.
fn nearest(live: Vec<Actor>, spot: &Spot, at: [f32; 3], reach: f32) -> Option<Actor> {
    let ours: Vec<&str> = (spot.taken.iter())
        .filter_map(|flag| taken::stand_in(flag))
        .collect();
    let wanted = |a: &Actor| match ours.is_empty() {
        true => kinds::is_pickup(&a.name) && !a.name.ends_with(HELD),
        false => ours.contains(&a.name.as_str()),
    };
    (live.into_iter())
        .filter(|a| a.hidden == Hidden::Shown && dist(a.pos, at) < reach && wanted(a))
        .min_by(|a, b| dist(a.pos, at).total_cmp(&dist(b.pos, at)))
}

/// The item of the one of `near` that `other`, an item landing beside the
/// spot's own, is the get of.
pub(super) fn neighbour(romfs: &Romfs, near: &[ItemName], other: &Other) -> Option<ItemName> {
    let pouch = pouch_table(romfs).ok()?;
    (near.iter())
        .find(|item| owned_as(&pouch, item).is_ok_and(|names| lands_as(other, &names)))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::item;

    #[test]
    fn the_nearest_shown_pickup_of_the_spots_own_is_taken() {
        let actor = |name: &str, x: f32, hidden| Actor {
            at: x as u64,
            name: name.into(),
            pos: [x, 0.0, 0.0],
            hash: None,
            model: None,
            hidden,
        };
        let live = vec![
            actor("Obj_FakeRock", 0.0, Hidden::Shown),
            actor("Item_FakeSeed", 1.0, Hidden::Game),
            actor("Item_FakeOcarina_Holder", 1.5, Hidden::Shown),
            actor("Item_FakeJar", 5.0, Hidden::Shown),
            actor("Item_FakeNut", 3.0, Hidden::Shown),
            actor("Obj_Rando_FakeStandIn", 6.0, Hidden::Shown),
            actor("Item_FakeBean", 20.0, Hidden::Shown),
        ];
        let mut spot = Spot::default();
        let name =
            |spot: &Spot, reach| nearest(live.clone(), spot, [0.0; 3], reach).map(|a| a.name);
        assert_eq!(name(&spot, DROPPED).as_deref(), Some("Item_FakeNut"));
        assert_eq!(name(&spot, 2.0), None);
        spot.taken = vec![taken::flag("Obj_Rando_FakeStandIn")];
        let ours = name(&spot, DROPPED);
        assert_eq!(ours.as_deref(), Some("Obj_Rando_FakeStandIn"));
    }

    #[test]
    fn an_item_landing_is_told_to_be_a_neighbours_by_its_names() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let near = [*item::OBJ_RUPEE_RED, *item::OBJ_ARMOR_GORON];
        let got = |item: &ItemName| Other::Flag(*item);
        let found = neighbour(&romfs, &near, &got(item::OBJ_ARMOR_GORON));
        assert_eq!(found, Some(*item::OBJ_ARMOR_GORON));
        let gear = got(item::ARMOR_ADULT_GORON);
        assert_eq!(neighbour(&romfs, &near, &gear), found);
        assert_eq!(
            neighbour(&romfs, &near, &got(&ItemName::of("Item_A"))),
            None
        );
        assert_eq!(neighbour(&romfs, &[], &gear), None);
    }
}
