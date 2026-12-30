//! Planning a fairy that holds a check: Link walks into it where it flies,
//! one a song calls up called already.

use anyhow::{Context, Result};

use super::{Planner, Trigger};
use crate::sweep::wield;
use zootr_content::beans;
use zootr_edits::fairies;
use zootr_game::warp::Side;
use zootr_seed::generate::Spot;

/// The entry that sets the Bool hashed `flag`.
fn set(flag: u32) -> String {
    format!("#{flag:08x}=true")
}

impl Planner<'_> {
    /// A fairy, in the map it's placed in: where it flies, or where its song
    /// calls it to.
    pub(super) fn fairy(&mut self, spot: &Spot) -> Result<(Trigger, Option<bool>, Side)> {
        let (mut trigger, child, side) = self.placed(spot)?;
        let all = fairies::find(self.romfs)?;
        let fairy = (all.iter())
            .find(|f| f.hash == spot.hash)
            .with_context(|| format!("no fairy {}", spot.hash))?;
        let Trigger::Open {
            at, face, ready, ..
        } = &mut trigger
        else {
            return Ok((trigger, child, side));
        };
        if let Some(gate) = fairy.presence.as_ref().filter(|_| !fairy.is_called()) {
            ready.push(format!("{}={}", gate.flag, !gate.negated));
        }
        if fairy.is_called() {
            ready.push(format!("{}=true", fairy.called()));
            // From any nearer its stone, the stone's "Check" takes the A.
            let [x, y, z] = fairy.called_at();
            // One of a sprout names no spot for him, and flies right on it.
            *at = (fairy.player).unwrap_or_else(|| wield::beside([x, y, z], [x, y, z + 1.0]));
            *face = [x, y, z];
        }
        if let Some(soil) = fairy.soil {
            // Which of the two the seed's soils read hangs on a setting.
            let gd = self.gamedata()?;
            for plant in [false, true] {
                ready.push(set(beans::planted(gd, soil, plant)?));
            }
        }
        Ok((trigger, child, side))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{held, planned};
    use super::*;
    use oot_api::Check;
    use zootr_edits::fish;
    use zootr_game::known::{area, item, map};

    #[test]
    fn a_called_fairy_is_up_already_and_a_fountains_flies_where_its_placed() {
        let Some(spots) = planned([
            held(
                Check::GanonsCastleFairyFountainFairy1,
                item::OBJ_FAIRY_HIDING_HOLE_FAIRY_FOUNTAIN,
                area::INSIDE_GANON_CASTLE,
            ),
            held(
                Check::GVBeanSproutChildFairy,
                item::OBJ_FAIRY_SPIRIT,
                area::GERUDO_VALLEY,
            ),
        ]) else {
            return;
        };
        let [fountain, bean] = spots.map(|p| match p.trigger {
            Trigger::Open {
                ready,
                broken,
                beat,
                ..
            } if !broken && beat.is_none() => ready,
            other => panic!("{other:?}"),
        });
        assert!(fountain.is_empty(), "{fountain:?}");
        let called = format!(
            "Rando_Fairy_Called_{}=true",
            Check::GVBeanSproutChildFairy.hash()
        );
        assert_eq!(bean[0], called);
        assert_eq!(bean.len(), 3, "and its soil planted, either way: {bean:?}");
    }

    #[test]
    fn a_fish_is_planned_in_its_own_eras_field() {
        let of = |check| held(check, fish::HOLDER, area::HYRULE_FIELD);
        let Some(spots) = planned([of(Check::LHChildPondBass1), of(Check::LHAdultPondBass1)])
        else {
            return;
        };
        let maps = spots.map(|p| p.trigger.map().copied());
        assert_eq!(
            maps,
            [map::HYRULE_FIELD_CHILD, map::HYRULE_FIELD_ADULT].map(|m| Some(*m))
        );
    }
}
