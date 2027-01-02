//! What Link needs in hand to bring a holder down, and a boulder broken
//! with it.

use std::time::Duration;

use anyhow::{Result, anyhow, ensure};
use ounce_formats::vec3::flat;

use super::Sweeper;
use super::drop::DROPPED;
use crate::dev::aim::Weapon;
use crate::dev::slay::{Refused, enemy};
use crate::dev::stand::{self, Spot};
use crate::dev::{self, Dev, evidence};
use crate::nav::breach::{Came, SET_DOWN, Wall, blow};
use crate::nav::drive::Drive;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::{self, Blow, Planned, Trigger};
use crate::sweep::verdict::Evidence;
use crate::target::Target;
use zootr_derive::nav::kinds;
use zootr_edits::fish;
use zootr_game::known::{ItemName, item};
use zootr_game::placed::Placement;
use zootr_game::warp::Side;
use zootr_game::worded::Worded;
use zootr_ids::progressive::STICK_BAGS;

/// What lifts a silver rock, and a gold one.
const GAUNTLETS: [&ItemName; 2] = [
    item::ARMOR_ADULT_GAUNTLET_SILVER,
    item::ARMOR_ADULT_GAUNTLET_GOLD,
];

/// How near a rock's middle Link walks to break or lift it, in m: nearer
/// than its side, which stops him.
const AT_FOOT: f32 = 1.0;
/// How many times Link tries to lift a rock.
const LIFTS: usize = 4;
/// How far round a holder enemies are beaten before Link uses it, in m.
const CLEAR: f32 = 15.0;

/// Where Link is warped to be beside `p`'s rock, the best first: each gap
/// round it, then each side, which can still hold him when the map can't
/// vouch for it.
fn round(p: &Planned) -> Vec<(Target, Spot)> {
    let gaps = match &p.trigger {
        Trigger::Open { gaps, .. } => gaps.as_slice(),
        _ => &[],
    };
    let sides = Side::ALL.iter().map(|&side| Spot::Side(side));
    let sides = std::iter::once(Spot::Auto).chain(sides);
    (gaps.iter().map(|&at| (at.into(), Spot::Auto)))
        .chain(sides.map(|spot| (p.spot.hash.into(), spot)))
        .collect()
}

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Put what brings `p`'s holder down in Link's hands, when it takes more
    /// than his sword (the rod, for a fish), and beat what would keep him
    /// from it.
    pub(super) fn arm(&mut self, p: &Planned) -> Result<()> {
        if fish::is_holder(&p.spot.holder) {
            return self.rent();
        }
        let Trigger::Open { beat, at, .. } = p.trigger else {
            return Ok(());
        };
        if plan::stand::hooked(p.spot.hash) {
            // The menu stays shut under water, where the map lets him in.
            self.by_rock(p)?;
            if beat.is_none() {
                self.clear()?;
            }
            return self.equip(Weapon::Longshot.item());
        }
        let Some(by) = beat else {
            // An enemy that is the check itself is left for the trigger.
            if enemy(&p.spot.holder) {
                return Ok(());
            }
            self.calmly(|dev| dev.warp(at))?;
            return self.clear();
        };
        match by {
            Blow::Shot => {
                let weapon = match self.dev.state()?.child {
                    // A seed does a hive no harm.
                    true => Weapon::Boomerang,
                    false => Weapon::Bow,
                };
                self.equip(weapon.item())
            }
            Blow::Stick => {
                // A shuffled bag isn't his from the start.
                let bagged = (STICK_BAGS.iter())
                    .map(|bag| self.holds(bag))
                    .collect::<Result<Vec<_>>>()?;
                if !bagged.contains(&true) {
                    self.dev.give_item(self.gd, item::STICK_BAG_SMALL, 1)?;
                }
                self.equip(item::DEKU_STICK)
            }
            Blow::Bomb => self.equip(item::BOMB),
            Blow::Hammer => self.equip(item::HAMMER),
            Blow::Lift => {
                // Both: the one the holder gives is taken away again.
                (GAUNTLETS.iter()).try_for_each(|g| self.dev.give_item(self.gd, g, 1))?;
                self.by_rock(p)?;
                self.clear()
            }
            Blow::Life | Blow::Sword => Ok(()),
        }
    }

    /// Break `p`'s boulder, at `face`, `by` what [`Self::arm`] put on ZR: the
    /// hammer, or a bomb set down at its foot, as one thrown at it rolls
    /// back (other machine, 2026-12-30).
    pub(super) fn shatter(
        &mut self,
        p: &Planned,
        by: Blow,
        face: [f32; 3],
        name: &str,
        evidence: &mut Evidence,
    ) -> Result<()> {
        let boulder = Wall {
            name: p.spot.holder.clone(),
            hash: p.spot.hash,
        };
        let presses = match by {
            Blow::Hammer => &[("ZR", Duration::ZERO)],
            _ => SET_DOWN,
        };
        let map = self.dev.map()?;
        // One side can land him on it, or behind a rock beside it (Goron
        // City's maze, other machine, 2026-12-30).
        let mut last = Ok(());
        for (target, spot) in round(p) {
            last = self.beside(&target, spot);
            if last.is_err() {
                continue;
            }
            self.close_up(face)?;
            let came = blow(self.dev, &mut *self.input, &boulder, &map, presses)?;
            self.shot(p, name, "broken", evidence);
            if came == Came::Broken {
                return Ok(());
            }
            last = Err(anyhow!("it still stands"));
        }
        last
    }

    /// Whether `holder` still stands with nothing `p` drops lying near
    /// `face`: what Link just did there came to nothing.
    pub(super) fn untouched(
        &self,
        p: &Planned,
        holder: &Placement,
        face: [f32; 3],
    ) -> Result<bool> {
        let Some(hash) = holder.hash else {
            return Ok(false);
        };
        Ok(evidence::live(self.dev, hash)?.is_some()
            && self.lies(&p.spot, face, DROPPED)?.is_none())
    }

    /// Lift `p`'s heavy rock, at `face`, and throw it, again while it stands:
    /// a hit knocks it out of Link's hands.
    pub(super) fn lift(
        &mut self,
        p: &Planned,
        face: [f32; 3],
        name: &str,
        evidence: &mut Evidence,
    ) -> Result<()> {
        let mut stands = true;
        for _ in 0..LIFTS {
            self.close_up(face)?.deal(kinds::THROW)?;
            // A gold rock is lifted in a scene of its own.
            self.finish("A", None)?;
            // The game still lists a thrown rock where it stood, so Link
            // walks onto its spot, where its item may start an event.
            Drive::new(self.dev, &mut *self.input).close_in(face, AT_FOOT)?;
            stands = flat(self.dev.link()?, face) > AT_FOOT && !self.dev.state()?.event;
            if !stands {
                break;
            }
        }
        self.shot(p, name, "lifted", evidence);
        ensure!(!stands, "it still stands");
        Ok(())
    }

    /// Warp to the first spot round `p`'s rock that holds Link, or its own.
    fn by_rock(&mut self, p: &Planned) -> Result<()> {
        if let Some(at) = plan::stand::at(p.spot.hash) {
            return self.calmly(|dev| dev.warp(at)).map(drop);
        }
        let mut last = Ok(());
        for (target, spot) in round(p) {
            last = self.beside(&target, spot);
            if last.is_ok() {
                break;
            }
        }
        last
    }

    /// Warp to `spot` of `target`, and see that it holds Link.
    fn beside(&mut self, target: &Target, spot: Spot) -> Result<()> {
        let romfs = self.romfs;
        let warped = self.calmly(|dev| stand::warp(dev, romfs, target, spot))?;
        ensure!(
            warped.thrown.is_none() && warped.fell.is_none(),
            "no spot beside it holds Link: {warped}"
        );
        Ok(())
    }

    /// Beat the enemies near Link, and see out what their drops start. A
    /// Tektite knocked him out of four lifts (Zora's Fountain), and two
    /// Wolfos off a bush before he swung (Forest Temple; other machine,
    /// 2026-12-30).
    fn clear(&mut self) -> Result<()> {
        match self.dev.slay_all(self.romfs, CLEAR, dev::BUDGET) {
            Err(e) if !matches!(e.downcast_ref(), Some(Refused::Unreached { .. })) => Err(e),
            _ => self.calm(),
        }
    }

    /// Walk Link up against the rock at `face`, facing it.
    fn close_up(&mut self, face: [f32; 3]) -> Result<Drive<'_, Dev, I>> {
        let mut drive = Drive::new(self.dev, &mut *self.input);
        drive.close_in(face, AT_FOOT)?;
        drive.face(face)?;
        Ok(drive)
    }
}
