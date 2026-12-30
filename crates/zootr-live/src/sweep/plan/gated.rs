//! What a gated holder waits on: the values that raise it, the NPCs whose
//! flags move them out of its way, and what Link wields at it first.

use anyhow::Result;

use super::quest::quests;
use super::room::{heard, noted, water};
use super::{Blow, NPC, Planner, Raise, Ready, in_map, lazy};
use crate::sweep::wield::{self, Wield};
use zootr_game::events::{Effect, Flows};
use zootr_game::flags;
use zootr_game::known::{ActorName, AreaName, MapName, Name, entry, field, flag};
use zootr_game::placed;
use zootr_game::world::Era;
use zootr_logic::gates;
use zootr_logic::holders::pickups;
use zootr_seed::generate::Spot;

/// The actors `expr` reads, by name: a switch, an enemy beaten.
fn drivers(expr: &gates::Expr) -> Vec<ActorName> {
    let actor = |a: &gates::Atom| match a {
        gates::Atom::Actor { name, .. } => Some(ActorName(Name(zootr_game::known::hash(name)))),
        _ => None,
    };
    expr.atoms().into_iter().filter_map(actor).collect()
}

impl Planner<'_> {
    /// The GameData values and quest steps that raise the chest, boss heart
    /// container, enemy or breakable with placement hash `hash`, and the age
    /// it rises for when only one can meet it.
    pub(super) fn appear(&mut self, hash: u64) -> Result<Raise> {
        if self.appear.is_none() {
            let gated = [
                gates::trace(self.romfs)?,
                gates::hearts(self.romfs)?,
                gates::called(self.romfs, |h| pickups::beaten(h) || pickups::broken(h))?,
            ]
            .concat();
            self.drivers = (gated.iter())
                .map(|g| (g.hash, drivers(&g.expr)))
                .filter(|(_, d)| !d.is_empty())
                .collect();
            self.foes = (gated.iter())
                .map(|g| (g.hash, g.expr.foes()))
                .filter(|(_, f)| !f.is_empty())
                .collect();
            let gd = self.gamedata()?;
            let raise = |g: gates::Gate| {
                let steps = quests(gd, &g.expr);
                let child = g.expr.age().map(|era| era == Era::Child);
                (g.hash, (g.expr.opening(), steps, child))
            };
            self.appear = Some(gated.into_iter().map(raise).collect());
        }
        Ok((self.appear.as_ref())
            .and_then(|a| a.get(&hash).cloned())
            .unwrap_or_default())
    }

    /// The values the holder of `spot` in `map` waits on besides its gate's:
    /// the note its chest reads, the room's water, a scene to keep from
    /// starting, and what brings out an enemy to `beat`, as the bugs do a
    /// Gold Skulltula in a soil.
    pub(super) fn waits(
        &mut self,
        map: &MapName,
        spot: &Spot,
        beat: Option<Blow>,
    ) -> Result<Ready> {
        let placed = self.placements(map)?;
        let foe = (placed.iter()).find(|p| beat.is_some() && p.hash == Some(spot.hash));
        let out = self.bring(foe.and_then(|p| p.presence.as_ref()))?.1;
        Ok([out, noted(&spot.holder), water(map), heard(map)].concat())
    }

    /// What Link wields before he uses the holder of `spot` at `face` in
    /// `map`: a pour on red ice it's frozen in, else a pound on a pillar
    /// pinning down a switch its gate reads. Needs [`Planner::appear`] run
    /// first, for the switches.
    pub(super) fn wield(
        &self,
        spot: &Spot,
        map: &MapName,
        face: [f32; 3],
    ) -> Result<Option<Wield>> {
        let area = AreaName::of(&spot.area);
        let of = |by| in_map(by, &area, map);
        if let Some(melt) = wield::melt(of(&self.ice), face) {
            return Ok(Some(melt));
        }
        let Some(drivers) = self.drivers.get(&spot.hash) else {
            return Ok(None);
        };
        let drivers: Vec<&ActorName> = drivers.iter().collect();
        let switches = placed::spots_in(self.romfs, &area, &drivers)?;
        let switches = switches.get(map).map_or(&[][..], Vec::as_slice);
        Ok(wield::pound(of(&self.pillars), switches))
    }

    /// The actor delete flags play sets along with `ready`'s, through the
    /// flows of the NPCs that set them. A jailed Fire Temple Goron's talk
    /// sets his delete flag, which unlocks the chest behind him, and
    /// his rescue sets another. Without that one
    /// he still sits in front of the chest after a load.
    pub(super) fn leaving(&mut self, ready: &[String]) -> Result<Ready> {
        if ready.is_empty() {
            return Ok(vec![]);
        }
        let flows = lazy(&mut self.flows, || Flows::load(self.romfs))?;
        let mut out: Ready = vec![];
        // The barrier stands on without its own flag, and throws Link off
        // the pots beside it (other machine, 2026-12-30).
        if ready.contains(&flag::HAVE_PLAYED_EVENT_DM_INSIDE_GANON_CASTLE_0090.to_string()) {
            out.push(flag::INSIDE_GANON_CASTLE_IS_ALL_BARRIER_CLEAR.to_string());
        }
        for flag in ready {
            let setters = (flows.charts.iter()).filter(|(name, chart)| {
                name.starts_with(NPC) && flags::set_in(chart).any(|f| f == flag)
            });
            for (setter, _) in setters {
                let deletes = flows.effects(setter).unwrap_or_default();
                for gone in deletes.iter().filter_map(deleted) {
                    if !out.contains(&gone) && !ready.contains(&gone) {
                        out.push(gone);
                    }
                }
            }
        }
        Ok(out)
    }
}

/// The actor delete flag `effect` sets, if it sets one: a name ending
/// `_Delete`, set true.
fn deleted(effect: &Effect) -> Option<String> {
    let set = effect.action == entry::EVENT_TRIGGER_SET_GAME_DATA_BOOL
        && effect.params.contains("Value=true");
    let (_, rest) = effect
        .params
        .split_once(&format!("{}=\"", field::GAME_DATA_NAME))?;
    let (name, _) = rest.split_once('"')?;
    (set && name.ends_with("_Delete")).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::super::Trigger;
    use super::super::tests::{chest, held, planned};
    use super::*;
    use oot_api::{Check, SageOfSpirit, SageOfWater};
    use zootr_game::known::{actor, area, item};
    use zootr_ids::steps;

    #[test]
    fn a_skulltula_in_a_soil_is_planned_with_the_flag_that_brings_it_out() {
        let of = |check| held(check, actor::ENEMY_SKULLTULA_GOLD, area::LOST_WOOD);
        let Some([soil, wall]) = planned([
            of(Check::LWGSBeanPatchNearTheater),
            of(Check::LWGSAboveTheater),
        ]) else {
            return;
        };
        let soils = [
            flag::GIMMICK_MAGIC_BEAN_SOIL_LOST_WOOD01,
            flag::GIMMICK_MAGIC_BEAN_SOIL_LOST_WOOD02,
        ];
        let ready = soil.trigger.ready();
        assert!(
            ready.iter().any(|r| soils.iter().any(|s| r == s)),
            "{ready:?}"
        );
        let ready = wall.trigger.ready();
        assert!(
            !ready.iter().any(|r| soils.iter().any(|s| r == s)),
            "{ready:?}"
        );
    }

    #[test]
    fn a_chest_that_rises_is_planned_with_the_flag_that_raises_it() {
        // Dodongo's Cavern's Red Rupee chest, risen once the Lizalfos fall:
        // they're beaten for real, and the flag is held back for a kill
        // that doesn't take. And one of Mido's, which just sits there.
        let Some(chests) = planned([
            chest(
                Check::DodongosCavern1FLowerLizalfosChest,
                area::DODONGO_CAVERN,
            ),
            chest(Check::KFMidosTopLeftChest, area::KOKIRI_FOREST),
        ]) else {
            return;
        };
        let [risen, plain] = chests.map(|p| match p.trigger {
            Trigger::Open {
                ready, foes, latch, ..
            } => (ready, !foes.is_empty(), latch),
            other => panic!("{other:?}"),
        });
        let falls = flag::GIMMICK_DEFEAT_ENEMY_OPEN_DODONGO_CAVE_01.to_string();
        assert_eq!(risen, (vec![], true, vec![falls]));
        assert_eq!(plain, (vec![], false, vec![]));
    }

    #[test]
    fn an_enemy_is_planned_with_what_calls_it_out() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut planner = Planner::new(&romfs);
        let mut raised = |check: Check| planner.appear(check.hash()).unwrap().0;
        // Dark Link stands up once the doors lock behind Link, and the
        // sweep lands past them. The meadow's Wolfos is there already.
        let locked = flag::WATER_TEMPLE_DARK_LINK_ROOM_LOCKED.to_string();
        assert_eq!(raised(Check::WaterTemple3FDarkLink), [locked]);
        assert!(raised(Check::SFMGateChildWolfos).is_empty());
    }

    #[test]
    fn the_barrier_pots_wait_for_the_barrier_to_be_gone() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut planner = Planner::new(&romfs);
        let (ready, ..) = (planner.appear(Check::GanonsCastleBarrierPot2.hash())).unwrap();
        let scene = flag::HAVE_PLAYED_EVENT_DM_INSIDE_GANON_CASTLE_0090.to_string();
        assert_eq!(ready, [scene]);
        let gone = flag::INSIDE_GANON_CASTLE_IS_ALL_BARRIER_CLEAR.to_string();
        assert_eq!(planner.leaving(&ready).unwrap(), [gone]);
    }

    #[test]
    fn the_fire_temple_boss_key_waits_for_its_goron_to_leave() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        // The boss key chest's gate holds his talk's flag. His rescue takes
        // him out of the way.
        let mut planner = Planner::new(&romfs);
        let gate = [flag::NPC_GORON_010_DELETE.to_string()];
        let leaving = planner.leaving(&gate).unwrap();
        assert_eq!(leaving, [flag::NPC_GORON_010_ADULT_FIRE_TEMPLE_DELETE]);
    }

    #[test]
    fn a_boss_heart_container_waits_for_its_quest_past_the_boss() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut planner = Planner::new(&romfs);
        let mut raised = |hash| planner.appear(hash).unwrap();
        // Read live from the quest system: past Step07_2 is Step08.
        let water = raised(Check::WaterTemple3FMorphaHeart.hash());
        assert_eq!(water.1, [steps::named(SageOfWater::Step08)]);
        // Through a BoolExp, the Spirit sage's "after step 9" one.
        let spirit = raised(Check::SpiritTemple3FTwinrovaHeart.hash());
        assert_eq!(spirit.1, [steps::named(SageOfSpirit::Step10)]);
        // A plain flag.
        let fire = raised(Check::FireTemple1FVolvagiaHeart.hash());
        assert_eq!(
            (fire.0, fire.1),
            (
                vec![flag::FIRE_TEMPLE_BOSS_GROUND_CHANGE.to_string()],
                vec![]
            )
        );
        for g in gates::hearts(&romfs).unwrap() {
            let (ready, steps, _) = raised(g.hash);
            assert!(
                !ready.is_empty() || !steps.is_empty(),
                "{} raises on nothing",
                g.area
            );
        }
    }

    #[test]
    fn holders_frozen_in_red_ice_melt_it_first() {
        // Two pots and the map chest of the Ice Cavern, and a chest of its
        // no ice holds.
        let pot = |check| held(check, actor::OBJ_POT_A_01, area::ICE_CAVERN);
        let Some(holders) = planned([
            pot(Check::IceCavernMapRoomPot4),
            pot(Check::IceCavernEntrancePot),
            chest(Check::IceCavernMapChest, area::ICE_CAVERN),
            chest(Check::IceCavernIronBootsChest, area::ICE_CAVERN),
        ]) else {
            return;
        };
        let poured = holders.map(|p| match p.trigger {
            Trigger::Open { wield, .. } => wield.map(|w| w.item),
            other => panic!("{other:?}"),
        });
        let fire = Some(item::BOTTLE_BLUE_FIRE);
        assert_eq!(poured, [fire, fire, fire, None]);
    }

    #[test]
    fn a_chest_whose_switch_a_pillar_pins_has_the_hammer_pound_it_first() {
        // The Spirit Trial's chest ringed by flames, and one an eye
        // switch opens.
        let ground = area::GERUDO_TRAINING_GROUND;
        let Some(chests) = planned([
            chest(Check::GerudoTrainingGroundHammerRoomSwitchChest, ground),
            chest(Check::GerudoTrainingGroundLobbyRightChest, ground),
        ]) else {
            return;
        };
        let wields = chests.map(|p| match p.trigger {
            Trigger::Open { wield, .. } => wield.map(|w| (w.item, w.on.map(f32::round))),
            other => panic!("{other:?}"),
        });
        assert_eq!(wields, [Some((item::HAMMER, [52.0, 98.0, -86.0])), None]);
    }
}
