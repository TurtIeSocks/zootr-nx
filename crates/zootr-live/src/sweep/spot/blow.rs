//! What Link needs in hand to bring a holder down, and a boulder broken
//! with it.

use std::time::Duration;

use anyhow::{Result, ensure};
use ounce_formats::vec3::flat;

use super::Sweeper;
use crate::dev::aim::Weapon;
use crate::dev::slay::{Refused, enemy};
use crate::dev::{self, Dev, stand};
use crate::nav::breach::{Came, SET_DOWN, Wall, blow};
use crate::nav::drive::Drive;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::{Blow, Planned, Trigger};
use crate::sweep::verdict::Evidence;
use zootr_derive::nav::kinds;
use zootr_edits::fish;
use zootr_game::known::{ItemName, item};
use zootr_ids::grid::STICK_BAGS;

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
                self.beside(p)?;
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
        self.beside(p)?;
        self.close_up(face)?;
        let boulder = Wall {
            name: p.spot.holder.clone(),
            hash: p.spot.hash,
        };
        let presses = match by {
            Blow::Hammer => &[("ZR", Duration::ZERO)],
            _ => SET_DOWN,
        };
        let map = self.dev.map()?;
        let came = blow(self.dev, &mut *self.input, &boulder, &map, presses)?;
        self.shot(p, name, "broken", evidence);
        ensure!(came == Came::Broken, "it still stands");
        Ok(())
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

    /// Warp clear of `p`'s rock. A landing planned from its middle lies
    /// inside it, and the game pushed Link out by another rock (Goron City's
    /// maze, other machine, 2026-12-30).
    fn beside(&mut self, p: &Planned) -> Result<()> {
        let romfs = self.romfs;
        let warped =
            self.calmly(|dev| stand::warp(dev, romfs, &p.spot.hash.into(), Default::default()))?;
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
