//! Time Savers: each toggle takes the luck or the repeats out of one reward
//! minigame, so its check comes on the first try. Logic doesn't change, nor
//! does the hook patch: every edit is a flow's or a logic graph's. See
//! `docs/superpowers/specs/2026-12-09-time-savers-design.md`.

use std::collections::BTreeSet;

use anyhow::{Result, bail};
use ounce_formats::{EventKind, Flowchart, Link, ModBuilder, Romfs, Value};

use crate::flows::{self, GAME_DATA, Rewrites};
use crate::known::{Name, field, flow};
use crate::settings::{
    ANJU_ONE_CUCCO, BIGGORON_NO_CLOCK, BOWLING_ALL_PRIZES, CHEST_GAME_SURE_WIN, DAMPE_FIRST_DIG,
    FISHING_ANY_SIZE, MEMORY_GAME_ONE_ROUND, ONE_BIG_POE, TALON_ONE_CUCCO,
};

mod anju;
mod bowling;
mod chest;
mod dampe;
mod fishing;
mod memory;
mod poe;
mod talon;
#[cfg(test)]
mod walk;

/// The setter of a GameData Int.
const SET_INT: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_TRIGGER_SET_GAME_DATA_INT,
);

/// A comparison's cases ([`flows::IS_INT`]): the Int is less than its
/// `Value`, equal to it, or more.
const LESS: u32 = 0;
const EQUAL: u32 = 1;

/// A flow edit, by the toggle that turns it on.
type Edit = fn(&Romfs, &mut Rewrites) -> Result<()>;

/// Each time saver's flow edit.
const EDITS: [(&str, Edit); 8] = [
    (DAMPE_FIRST_DIG, dampe::flow),
    (ANJU_ONE_CUCCO, anju::flow),
    (ONE_BIG_POE, poe::flow),
    (BOWLING_ALL_PRIZES, bowling::flow),
    (MEMORY_GAME_ONE_ROUND, memory::flow),
    (FISHING_ANY_SIZE, fishing::flow),
    (TALON_ONE_CUCCO, talon::flow),
    (BIGGORON_NO_CLOCK, crate::gifts::biggoron_ready),
];

/// Rewrite the flows of each time saver `on` holds.
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites, on: &BTreeSet<String>) -> Result<()> {
    for (id, edit) in EDITS {
        if on.contains(id) {
            edit(romfs, rewrites)?;
        }
    }
    Ok(())
}

/// The placement fields of each time saver `on` holds, as
/// `HASH.PATH=VALUE` ([`crate::checks::set_fields`]).
pub fn fields(romfs: &Romfs, on: &BTreeSet<String>) -> Result<Vec<String>> {
    match on.contains(CHEST_GAME_SURE_WIN) {
        true => chest::fields(romfs),
        false => Ok(vec![]),
    }
}

/// Write the logic graphs of each time saver `on` holds.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, on: &BTreeSet<String>) -> Result<()> {
    if on.contains(ANJU_ONE_CUCCO) {
        anju::write(romfs, builder)?;
    }
    Ok(())
}

/// The lines the time savers `on` holds reword.
pub fn captions(on: &BTreeSet<String>) -> Vec<crate::text::Copies<'static>> {
    match on.contains(ANJU_ONE_CUCCO) {
        true => vec![anju::captions()],
        false => Vec::new(),
    }
}

/// The Bools the time savers `on` holds set, which a new game adds to its
/// save data.
pub fn flags(on: &BTreeSet<String>) -> Result<Vec<String>> {
    match on.contains(ONE_BIG_POE) {
        true => poe::flags(on),
        false => Ok(Vec::new()),
    }
}

/// The events of `flow` running `what` on GameData `name` with `Value`
/// `value`.
fn valued(flow: &Flowchart, what: (&Name, &Name), name: &Name, value: i32) -> Vec<u16> {
    let at = |p: &ounce_formats::Params| {
        flows::param(p, GAME_DATA) == Some(name.get()) && flows::int(p, field::VALUE) == Some(value)
    };
    (flows::events(flow, what).into_iter())
        .filter(|(_, p)| at(p))
        .map(|(i, _)| i)
        .collect()
}

/// Set the `Value` of `flow`'s one event running `what` on `name` with
/// `Value` `from` to `to`.
fn revalue(
    flow: &mut Flowchart,
    what: (&Name, &Name),
    name: &Name,
    from: i32,
    to: i32,
) -> Result<()> {
    let at = match valued(flow, what, name, from)[..] {
        [at] => at,
        ref all => bail!(
            "{} runs {} on {name} = {from} {} times, not once",
            flow.name,
            what.1,
            all.len()
        ),
    };
    let params = flows::params_mut(&mut flow.events[at as usize].kind);
    flows::set(params, field::VALUE, Value::Int(vec![to]))
}

/// The event switch `at` runs on `case`.
fn case(flow: &Flowchart, at: u16, case: u32) -> Result<u16> {
    match &flow.events[at as usize].kind {
        EventKind::Switch { cases, .. } => match cases.iter().find(|c| c.0 == case) {
            Some(&(_, to)) => Ok(to),
            None => bail!("{} event {at} has no case {case}", flow.name),
        },
        _ => bail!("{} event {at} isn't a question", flow.name),
    }
}

/// Send switch `at`'s `case` to event `to`.
fn reroute(flow: &mut Flowchart, at: u16, case: u32, to: u16) -> Result<()> {
    let n = match &flow.events[at as usize].kind {
        EventKind::Switch { cases, .. } => cases.iter().position(|c| c.0 == case),
        _ => None,
    };
    let Some(n) = n else {
        bail!("{} event {at} has no case {case}", flow.name);
    };
    flow.link(Link::Branch(at, n), Some(to))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::checks::Drop;
    use crate::events::Flows;
    use crate::gifts::{GIFTS, give_all};

    /// A made-up item, to mark where a gift's grant is.
    pub(super) const FAKE: &str = "Item_FakePrize";

    /// `ids`, as the seed's toggles.
    pub(super) fn on(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    /// The flow of the gift `giver` as a seed writes it with the toggles
    /// `ids` on, after them the gifts, with [`FAKE`] dealt to that gift.
    pub(super) fn dealt(romfs: &Romfs, ids: &[&str], giver: &str) -> Flowchart {
        let gift =
            (GIFTS.iter().find(|g| g.giver == giver)).unwrap_or_else(|| panic!("no gift {giver}"));
        let on = on(ids);
        let mut rewrites = Rewrites::default();
        flows(romfs, &mut rewrites, &on).unwrap();
        let all = Flows::shared(romfs).unwrap();
        let drops = HashMap::from([(gift.hash(), Drop::from(FAKE.to_owned()))]);
        give_all(
            romfs,
            &all,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&on),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        flows::current(romfs, &rewrites, gift.flow).unwrap()
    }

    /// The flow `name` as the toggles `ids` write it.
    pub(super) fn written(romfs: &Romfs, ids: &[&str], name: &Name) -> Flowchart {
        let mut rewrites = Rewrites::default();
        flows(romfs, &mut rewrites, &on(ids)).unwrap();
        flows::current(romfs, &rewrites, name).unwrap()
    }

    #[test]
    fn no_toggle_writes_nothing_and_each_writes_its_own_flow_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::default();
        flows(&romfs, &mut rewrites, &on(&[])).unwrap();
        assert!(rewrites.is_empty());
        let named = [
            (DAMPE_FIRST_DIG, crate::known::actor::NPC_HYLIA_DAMPE_001),
            (ANJU_ONE_CUCCO, flow::MINIGAME_CATCH_CUCCO),
            (BOWLING_ALL_PRIZES, flow::MINI_GAME_BOMBCHU_BOWLING),
            (
                MEMORY_GAME_ONE_ROUND,
                crate::known::actor::NPC_SKULL_KID_CHILD_02,
            ),
            (FISHING_ANY_SIZE, flow::MINI_GAME_FISHING),
            (ONE_BIG_POE, crate::known::actor::NPC_HYLIA_048_BOTTLE_SHOP),
            (TALON_ONE_CUCCO, flow::MINIGAME_FIND_OUT_CUCCO),
        ];
        for (id, name) in named {
            let mut rewrites = Rewrites::default();
            flows(&romfs, &mut rewrites, &on(&[id])).unwrap();
            let keys: Vec<&String> = rewrites.keys().collect();
            assert_eq!(keys, [&flows::rel(name)], "{id}");
        }
        // The chest game's edit is placement data alone.
        let mut rewrites = Rewrites::default();
        flows(&romfs, &mut rewrites, &on(&[CHEST_GAME_SURE_WIN])).unwrap();
        assert!(rewrites.is_empty());
    }
}
