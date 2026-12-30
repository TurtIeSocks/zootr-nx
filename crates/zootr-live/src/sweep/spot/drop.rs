//! Picking up what lies out, a broken holder's drop included, and telling a
//! neighbour's drop from the spot's own.

use std::time::Duration;

use anyhow::{Result, ensure};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use super::{BEAT, Sweeper};
use crate::dev::aim::{Aimed, Weapon, aim};
use crate::dev::collect::collect;
use crate::dev::{EventPlaying, evidence, poll};
use crate::live::actors::{Actor, Hidden};
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::stand;
use crate::sweep::verdict::Evidence;
use crate::sweep::watch::{Other, lands_as, owned_as, pouch_table};
use zootr_edits::pickups::{pickup_for, taken};
use zootr_edits::spots::Spot;
use zootr_game::known::ItemName;

/// How far from a broken holder its drop is looked for, in m: a thrown rock
/// breaks a few steps ahead, and the drop bounces on from there (the
/// Colossus, other machine, 2026-12-29).
pub(super) const DROPPED: f32 = 8.0;
/// How far from its placement, or from where it lay, a pickup may be, in m.
const LYING: f32 = 1.0;
/// How long a pickup gets to show: a map still streams in as Link lands.
const SHOWS: Duration = Duration::from_secs(5);
/// How many shots the Longshot gets at an enemy or its drop.
const SHOTS: usize = 3;

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Take what `spot`'s holder, broken or beaten at `at`, dropped within
    /// `reach` of there, unless it already landed or its get plays: `use`
    /// stepped onto the holder's spot, where most drops fall.
    pub(super) fn fetch(
        &mut self,
        spot: &Spot,
        (at, reach): ([f32; 3], f32),
        landed: &impl Fn(&Self) -> Result<bool>,
        evidence: &mut Evidence,
    ) -> Result<()> {
        if self.dev.state()?.event || landed(self)? {
            return Ok(());
        }
        if !self.take(spot, at, reach, evidence)? {
            let live = strays(&evidence::scene(self.dev)?, spot);
            evidence.notes.push(format!("no drop lies near it{live}"));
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

    /// `spot`'s pickup lying within `reach` of `at` now.
    pub(super) fn lies(&self, spot: &Spot, at: [f32; 3], reach: f32) -> Result<Option<Actor>> {
        Ok(nearest(evidence::scene(self.dev)?, spot, at, reach))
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
            found = self.lies(spot, at, reach)?;
            Ok(found.is_some())
        })?;
        let Some(found) = found else {
            return Ok(false);
        };
        if stand::hooked(spot.hash) {
            // Its get can start a moment after it's in his hands.
            let got = |s: &Self, shot: &Aimed| {
                Ok(shot.event || s.lies(spot, found.pos, LYING)?.is_none())
            };
            ensure!(
                self.hook(found.pos, evidence, got)?,
                "the Longshot didn't bring it in"
            );
            return Ok(true);
        }
        match collect(self.dev, self.gd, &mut *self.input, &(&found).into()) {
            Ok(took) => evidence.notes.push(took.to_string()),
            // A warp for the next try, refused by the get of the last.
            Err(e) if e.is::<EventPlaying>() => {}
            Err(e) => return Err(e),
        }
        Ok(true)
    }

    /// Shoot the Longshot [`Self::arm`] put on ZR at `at`, from where Link
    /// stands, until `done`, and say whether it was.
    pub(super) fn hook(
        &mut self,
        at: [f32; 3],
        evidence: &mut Evidence,
        done: impl Fn(&Self, &Aimed) -> Result<bool>,
    ) -> Result<bool> {
        for _ in 0..SHOTS {
            let shot = aim(
                self.dev,
                self.gd,
                &mut *self.input,
                self.romfs,
                &at.into(),
                Some(Weapon::Longshot),
            )?;
            evidence.notes.push(shot.to_string());
            if done(self, &shot)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// The actors `spot`'s pickup may be: the stand-in the seed made for it, else
/// its item's own.
fn pickups(spot: &Spot) -> Vec<String> {
    let mut ours: Vec<String> = (spot.taken.iter())
        .filter_map(|flag| Some(taken::stand_in(flag)?.into()))
        .collect();
    if ours.is_empty() {
        ours.push(spot.item.clone());
        ours.extend(pickup_for(&ItemName::of(&spot.item), false));
    }
    ours
}

/// `spot`'s pickup nearest `at`, within `reach`, that the game shows. Any
/// other won't do: an ocarina lay nearer than Dark Link's rupee (other
/// machine, 2026-12-29).
fn nearest(live: Vec<Actor>, spot: &Spot, at: [f32; 3], reach: f32) -> Option<Actor> {
    let ours = pickups(spot);
    (live.into_iter())
        .filter(|a| a.hidden == Hidden::Shown && dist(a.pos, at) < reach && ours.contains(&a.name))
        .min_by(|a, b| dist(a.pos, at).total_cmp(&dist(b.pos, at)))
}

/// Where each of `live` that may be `spot`'s pickup is, as a note ends: the
/// whole map's, a hidden one too.
fn strays(live: &[Actor], spot: &Spot) -> String {
    let ours = pickups(spot);
    (live.iter().filter(|a| ours.contains(&a.name)))
        .map(|a| {
            let [x, y, z] = a.pos;
            let hidden = a.hidden.words().map(|w| format!(", {w}"));
            let hidden = hidden.unwrap_or_default();
            format!("; {} at {x:.1},{y:.1},{z:.1}{hidden}", a.name)
        })
        .collect()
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
            actor("Item_FakeOcarina", 1.5, Hidden::Shown),
            actor("Item_FakeNut", 5.0, Hidden::Shown),
            actor("Item_FakeNut", 3.0, Hidden::Shown),
            actor("Obj_Rando_FakeStandIn", 6.0, Hidden::Shown),
            actor("Item_FakeBean", 20.0, Hidden::Shown),
        ];
        let mut spot = Spot {
            item: "Item_FakeNut".into(),
            ..Default::default()
        };
        let found = |spot: &Spot, reach| {
            nearest(live.clone(), spot, [0.0; 3], reach).map(|a| (a.name, a.pos[0]))
        };
        assert_eq!(found(&spot, DROPPED), Some(("Item_FakeNut".into(), 3.0)));
        assert_eq!(found(&spot, 2.0), None);
        let hidden = actor("Item_FakeNut", 9.0, Hidden::Game);
        assert_eq!(
            strays(&[live[0].clone(), hidden], &spot),
            "; Item_FakeNut at 9.0,0.0,0.0, hidden by the game"
        );
        spot.taken = vec![taken::flag("Obj_Rando_FakeStandIn")];
        let ours = Some(("Obj_Rando_FakeStandIn".into(), 6.0));
        assert_eq!(found(&spot, DROPPED), ours);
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
