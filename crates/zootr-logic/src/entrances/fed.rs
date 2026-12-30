//! Where Jabu-Jabu takes Link once he's fed. The event that swallows him
//! names the belly, so it follows his mouth's door ([`super::by_event`]).
//!
//! In vanilla the belly comes next, and its arrival moves the Water stone's
//! quest to the step that opens Jabu's mouth for good and brings Ruto. With
//! his mouth led elsewhere the feeding moves the quest itself, and the door
//! that leads to the belly boots the arrival (`presets::doors`). Either may
//! come before Link has met King Zora, whose events would then move the
//! quest back and Ruto with it, so none moves it back.

use anyhow::{Context, Result, ensure};
use oot_api::{GetStoneOfWater, Step};

use super::by_event::Stand;
use super::reveal::Arrival;
use super::{Entrances, Table};
use crate::flows::{self, GAME_DATA, IS_BOOL, IS_EXP, Model, Rewrites, SET_BOOL, string};
use crate::gamedata::GameData;
use crate::known::{FlowName, field, flag, flow, scene};
use crate::steps;
use crate::world::Era;

/// Adult Link has no fish to give.
pub(super) const SWALLOWED: Stand = Stand {
    flows: &[flow::GET_STONE_OF_WATER],
    era: Era::Child,
    to: field::INSIDE_JABU_JABU_BELLY_FROM_ZORA_FOUNTAIN,
};

/// The step the belly's arrival moves the quest to.
const SWALLOWED_STEP: Step = GetStoneOfWater::Step09;

/// The flows that move the quest there or to a step before it.
const MOVES: [&FlowName; 2] = [flow::GET_STONE_OF_WATER, scene::SY_BANC_CHANGE_ARRIVE];

/// Has a fed Jabu-Jabu take Link where `entrances` leads his mouth, and
/// keeps the quest from moving back. `arrivals` are the events the reveal
/// renames.
pub fn flows(
    rewrites: &mut Rewrites,
    table: &Table,
    entrances: &Entrances,
    arrivals: &[Arrival],
) -> Result<()> {
    if SWALLOWED.follow(rewrites, table, entrances, arrivals)? {
        rewrites.edit(flow::GET_STONE_OF_WATER, |flow| {
            let moves = steps::moves_to(flow, SWALLOWED_STEP);
            let to_step = *moves.first().context("nothing starts the belly's step")?;
            let fed = flag::GAVE_FISH_TO_JAB_JAB.get();
            let fed = flows::running_on(flow, SET_BOOL, GAME_DATA, fed);
            ensure!(!fed.is_empty(), "nothing marks Jabu-Jabu fed");
            for e in fed {
                let into = flow.links_to(e);
                let step = flow.copy(to_step, Some(e));
                flow.link_all(into, Some(step))?;
            }
            Ok(())
        })?;
    }
    only_forward(rewrites)
}

/// Steps over each move of the quest up to [`SWALLOWED_STEP`] once the quest
/// is past the step it moves to.
fn only_forward(rewrites: &mut Rewrites) -> Result<()> {
    let (quest, last) = steps::named(SWALLOWED_STEP);
    let gd = GameData::load(rewrites.romfs())?;
    let all = gd.enum_values(&steps::saved(&quest));
    let all = all.with_context(|| format!("{quest} isn't a quest"))?;
    let at = all.iter().position(|s| *s == last);
    let early = &all[..=at.with_context(|| format!("{quest} has no {last}"))?];
    let past = Model::first(&rewrites.flow(flow::GET_STONE_OF_WATER)?, IS_BOOL)?.asking(IS_EXP);
    for name in MOVES {
        rewrites.edit(name, |flow| {
            for step in early {
                for e in steps::rewinds(flow, &quest, std::slice::from_ref(step)) {
                    let into = flow.links_to(e);
                    let over = flow.next(e).or_else(|| flows::ending_or_new(flow));
                    let over = over.with_context(|| format!("{} never ends quietly", flow.name))?;
                    let sets = [(GAME_DATA, string(&steps::past_named(&quest, step)))];
                    let ask = past.ask(flow, sets, over, e)?;
                    flow.link_all(into, Some(ask))?;
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::events::Flows;
    use crate::flows::BANC_CHANGE;
    use ounce_formats::{EventKind, Flowchart};

    /// Where a fed Jabu takes Link in `flow`.
    fn taken(flow: &Flowchart) -> Vec<String> {
        (flows::events(flow, BANC_CHANGE).into_iter())
            .map(|(_, p)| flows::param(p, field::NEXT_START_POS).unwrap().to_owned())
            .collect()
    }

    /// Every event `flow` can run from `from`.
    fn after(flow: &Flowchart, from: u16) -> Vec<u16> {
        let mut seen = vec![from];
        let mut at = 0;
        while let Some(&e) = seen.get(at) {
            let next: Vec<u16> = match &flow.events[e as usize].kind {
                EventKind::Switch { cases, .. } => cases.iter().map(|c| c.1).collect(),
                _ => flow.next(e).into_iter().collect(),
            };
            seen.extend(
                next.into_iter()
                    .filter(|n| !seen.contains(n))
                    .collect::<Vec<_>>(),
            );
            at += 1;
        }
        seen
    }

    #[test]
    fn a_fed_jabu_takes_link_where_his_mouth_leads() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let belly = SWALLOWED.to.get();
        let [mouth, cavern] = [Dungeon::JabuJabu, Dungeon::DodongosCavern]
            .map(|d| table.exit(table.front_of(d).unwrap()));
        let led = Entrances::led(&table, &[(&mouth.id, &cavern.id)]);
        for (led, to) in [
            (Entrances::default(), belly),
            (led, cavern.start_of(Era::Child)),
        ] {
            let mut rewrites = Rewrites::new(&romfs);
            flows(&mut rewrites, &table, &led, &[]).unwrap();
            let flow = rewrites.flow(flow::GET_STONE_OF_WATER).unwrap();
            let taken = taken(&flow);
            assert!(
                !taken.is_empty() && taken.iter().all(|t| t == to),
                "{taken:?}"
            );
            // Led elsewhere, the feeding moves the quest on before he goes.
            let moves = steps::moves_to(&flow, SWALLOWED_STEP);
            let goes = flows::running(&flow, BANC_CHANGE);
            let fed = (moves.iter()).any(|&m| goes.iter().any(|g| after(&flow, m).contains(g)));
            assert_eq!(fed, to != belly);
        }
    }

    #[test]
    fn the_quest_never_moves_back_before_the_belly() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (quest, _) = steps::named(SWALLOWED_STEP);
        let gd = GameData::load(&romfs).unwrap();
        let all = gd.enum_values(&steps::saved(&quest)).unwrap();
        let end = all
            .iter()
            .position(|s| *s == SWALLOWED_STEP.name())
            .unwrap();
        let early = &all[..=end];
        let charts = Flows::shared(&romfs).unwrap();
        let mut moving: Vec<&str> = (charts.charts.iter())
            .filter(|(_, flow)| !steps::rewinds(flow, &quest, early).is_empty())
            .map(|(name, _)| name.as_str())
            .collect();
        moving.sort_unstable();
        let mut listed = MOVES.map(|m: &FlowName| m.get());
        listed.sort_unstable();
        assert_eq!(moving, listed);

        let mut rewrites = Rewrites::new(&romfs);
        only_forward(&mut rewrites).unwrap();
        for name in MOVES {
            let flow = rewrites.flow(name).unwrap();
            for step in early {
                let past = steps::past_named(&quest, step);
                let asks = flows::running_on(&flow, IS_EXP, GAME_DATA, &past);
                for e in steps::rewinds(&flow, &quest, std::slice::from_ref(step)) {
                    assert!(gd.expr(&past).unwrap().is_some(), "{past}");
                    let into = flow.links_to(e);
                    let asked = asks.iter().any(|&a| {
                        matches!(&flow.events[a as usize].kind, EventKind::Switch { cases, .. }
                            if cases.contains(&(EventKind::NO, e)))
                    });
                    assert!(asked && into.len() == 1, "{name}: {step} at {e}: {into:?}");
                }
            }
        }
    }
}
