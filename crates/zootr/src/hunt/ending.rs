//! Triforce Hunt (`win-condition`): the seed's half of
//! [`zootr_hook::hunt`]. Ganon's flow gains two entries.
//!
//! - [`SAVE`]: a copy of the step that completes his quest, then his
//!   flow's autosave. It ends, so the save lands: an autosave asked for
//!   inside the ending never does, since the ending never ends.
//! - [`EVENT`]: a copy of the load of the credits' names (only his
//!   fight's path runs it, and without it the credits show their template
//!   text, standing still), then his own ending: the ending cutscene, the
//!   first half of the credits, the map change to the credits' stage,
//!   whose boot event plays the second half and returns to the title.
//!
//! Each row is the credits' second half's, which starts where Link
//! stands. The ending's also goes to the two cutscenes it plays.

use anyhow::{Context, Result};
use ounce_formats::{EntryPoint, EventKind, Flowchart};
use ounce_romfs::Romfs;
use zootr_hook::hunt::{EVENT, SAVE};

use crate::flows::{self, Rewrites};
use crate::known::{Name, field, flow, scene};
use crate::rsdb;
use crate::steps::arg;

/// Add [`SAVE`] and [`EVENT`] to Ganon's flow.
pub(crate) fn entry(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::DEFEAT_GANON, |flow| {
        let ending = cutscene(flow, scene::ENDING_0000)?;
        let step = before(flow, ending)?;
        let save = copy(flow, flows::only(flow, crate::starting::AUTOSAVE)?, None)?;
        let save = copy(flow, step, Some(save))?;
        let win = copy(flow, flows::only(flow, NAMES)?, Some(ending))?;
        for (name, main) in [(SAVE, save), (EVENT, win)] {
            flow.entry_points.push(EntryPoint {
                name: arg(name),
                main: Some(main),
                vars: vec![],
            });
        }
        Ok(())
    })
}

/// [`SAVE`]'s and [`EVENT`]'s event rows.
pub(crate) fn event(events: &mut rsdb::Events) -> Result<()> {
    const LIKE: &Name = flow::INSIDE_GANON_CASTLE_DUNGEON_STAFF_ROLL_HYRULE_CASTLE;
    events.copy(&arg(SAVE), LIKE)?;
    let plays = [scene::ENDING_0000, scene::STAFF_CREDIT_0000].map(|s| s.to_string());
    events.copy_binding(&arg(EVENT), LIKE, &[], &plays)
}

/// The load of the credits' names.
const NAMES: (&Name, &Name) = (
    field::UI_SYSTEM_ACTOR,
    flow::EVENT_TRIGGER_REQUEST_LOAD_STAFF_ROLL_TABLE,
);

/// A copy of action `e` that goes on to `next`, or ends.
fn copy(flow: &mut Flowchart, e: u16, next: Option<u16>) -> Result<u16> {
    let mut kind = flow.events[e as usize].kind.clone();
    let EventKind::Action { next: to, .. } = &mut kind else {
        anyhow::bail!("{} #{e} isn't an action", flow.name);
    };
    *to = next;
    Ok(flow.push(kind))
}

/// The event in `flow` that plays cutscene `name`.
fn cutscene(flow: &Flowchart, name: &str) -> Result<u16> {
    (0u16..)
        .zip(&flow.events)
        .find(|(_, e)| {
            flows::params_of(&e.kind)
                .is_some_and(|p| flows::param(p, field::EVENT_NAME.get()) == Some(name))
        })
        .map(|(i, _)| i)
        .with_context(|| format!("{} never plays {name}", flow.name))
}

/// The one event in `flow` that goes on to `e`.
fn before(flow: &Flowchart, e: u16) -> Result<u16> {
    let led: Vec<u16> = (0u16..)
        .zip(&flow.events)
        .filter(|(_, ev)| flows::successors(&ev.kind) == [e])
        .map(|(i, _)| i)
        .collect();
    match led[..] {
        [one] => Ok(one),
        _ => anyhow::bail!("{} leads to #{e} from {led:?}, not one event", flow.name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oot_api::DefeatGanon;

    #[test]
    fn the_win_saves_then_plays_ganon_s_ending() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::default();
        entry(&romfs, &mut rewrites).unwrap();
        let flow = flows::current(&romfs, &rewrites, flow::DEFEAT_GANON).unwrap();
        let main = |name: &[u8]| {
            let at = flow.entry_points.iter().find(|e| e.name == arg(name));
            at.and_then(|e| e.main).expect("the entry")
        };
        let next = |e: u16| flows::successors(&flow.events[e as usize].kind);
        let step = main(SAVE);
        let params = flows::params_of(&flow.events[step as usize].kind).unwrap();
        assert_eq!(
            flows::param(params, field::STEP_NAME.get()),
            Some(DefeatGanon::Complete.name())
        );
        let [save] = next(step)[..] else { panic!() };
        assert!(flows::running(&flow, crate::starting::AUTOSAVE).contains(&save));
        assert!(next(save).is_empty(), "the save ends its event");
        let names = main(EVENT);
        assert!(flows::running(&flow, NAMES).contains(&names));
        assert_eq!(next(names), [cutscene(&flow, scene::ENDING_0000).unwrap()]);
        let mut events = rsdb::Events::load(&romfs).unwrap();
        event(&mut events).unwrap();
        assert!(
            [SAVE, EVENT]
                .iter()
                .all(|e| events.runs().contains_key(&arg(e)))
        );
    }
}
