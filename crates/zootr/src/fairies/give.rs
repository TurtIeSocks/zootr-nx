//! A touched fairy's give: the seed's half of [`zootr_hook::fairies`].
//! Every seed adds [`DUE`]: a dealt fairy touched and not got, else
//! false. With a fairy dealt, the map change flow gains [`EVENT`]: for
//! each touched and not got, set got, then grant its item inline with its
//! get window, as the pond's catch grants a fish's (`fish::flow`).

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::Romfs;
use zootr_hook::fairies::{DUE, EVENT};

use super::{Fairy, VANILLA, kept};
use crate::checks::Drop;
use crate::flows::{self, Rewrites, string};
use crate::gamedata::{GameData, Op};
use crate::gifts::levels::Level;
use crate::shows::{and, any, by_name, not};
use crate::steps::{BANC, arg};
use crate::{gifts, grant, rsdb};

/// The fairies dealt another item: each gives through [`EVENT`].
fn dealt<'a>(
    fairies: &'a [Fairy],
    drops: &'a HashMap<u64, Drop>,
) -> impl DoubleEndedIterator<Item = &'a Fairy> {
    fairies.iter().filter(|f| !kept(drops, f))
}

/// Whether a fairy is dealt another item, so [`EVENT`] is written.
pub(crate) fn due(fairies: &[Fairy], drops: &HashMap<u64, Drop>) -> bool {
    dealt(fairies, drops).next().is_some()
}

/// [`DUE`]: a dealt fairy touched and not got, else false.
pub(crate) fn exp(
    gd: &GameData,
    fairies: &[Fairy],
    drops: &HashMap<u64, Drop>,
) -> Result<(String, Vec<Op>)> {
    let due = |f: &Fairy| {
        let got = not(by_name(&f.got(), Op::Bool));
        and(by_name(&f.touched(), Op::Bool), got)
    };
    let program = match any(dealt(fairies, drops).map(due)) {
        none if none.is_empty() => crate::goals::never(gd)?,
        due => due,
    };
    Ok((DUE.0.into(), program))
}

/// Add [`EVENT`] to the map change flow: each dealt fairy, touched and not
/// got, sets got and grants its item, then the next is asked. Ammo, and a
/// line's item with progressive items on, give the step Link needs.
pub(crate) fn entry(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    fairies: &[Fairy],
    drops: &HashMap<u64, Drop>,
    level: Level,
) -> Result<()> {
    if !due(fairies, drops) {
        return Ok(());
    }
    let (template, pouch) = grant::Models::load(romfs)?;
    let inline = grant::Models::of(&template, &pouch);
    let wait = grant::frame(&pouch)?;
    flows::edit(romfs, rewrites, BANC, |flow| {
        let bools = flows::Bools::load(flow)?;
        let mut next = crate::steps::quiet_end(flow, &wait);
        for f in dealt(fairies, drops).rev() {
            let item = gifts::item_at(drops, f.hash, VANILLA);
            let grant = inline.push(flow, string(item), Some(next))?;
            let got = bools.once(flow, string(&f.got()), next, grant)?;
            level.chain(flow, item, grant)?;
            next = bools.ask(flow, string(&f.touched()), got, next)?;
        }
        flow.entry_points.push(ounce_formats::EntryPoint {
            name: arg(EVENT),
            main: Some(next),
            vars: vec![],
        });
        Ok(())
    })
}

/// [`EVENT`]'s event row: the map change's own. Its grant is inline, so
/// it binds no other flow.
pub(crate) fn event(events: &mut rsdb::Events) -> Result<()> {
    events.copy(&arg(EVENT), BANC)
}

#[cfg(test)]
mod tests {
    use ounce_formats::{EventKind, Flowchart, murmur3};

    use super::*;
    use crate::flows::{GAME_DATA, IS_BOOL, SET_BOOL, param};
    use crate::game::dev_dump;
    use crate::gifts::levels;
    use crate::known::item;

    /// Each dealt fairy in turn: touched and not got, set got, grant its
    /// item, then ask of the next. One keeping its Fairy isn't asked, and
    /// [`DUE`] reads each dealt one's pair.
    #[test]
    fn the_give_asks_each_dealt_fairy_touched_and_not_got() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = super::super::find(&romfs).unwrap();
        let dealt = &fairies[..2];
        let drops: HashMap<u64, Drop> = (dealt.iter())
            .map(|f| (f.hash, Drop::from(item::HOOKSHOT.get().to_string())))
            .collect();
        let model = levels::model(&crate::events::Flows::shared(&romfs).unwrap()).unwrap();
        let level = Level {
            model: &model,
            lines: Default::default(),
        };
        let mut rewrites = Rewrites::new();
        entry(&romfs, &mut rewrites, &fairies, &drops, level).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(BANC)])
            .unwrap()
            .unwrap();
        let main = (flow.entry_points.iter())
            .find(|e| e.name == arg(EVENT))
            .and_then(|e| e.main)
            .unwrap();
        let switch = |e: u16| match &flow.events[e as usize].kind {
            EventKind::Switch { cases, params, .. } => {
                let [(0, yes), (1, no)] = cases[..] else {
                    panic!("{cases:?}")
                };
                (param(params, GAME_DATA).unwrap().to_owned(), yes, no)
            }
            other => panic!("event {e} isn't a question: {other:?}"),
        };
        let runs = |e: u16| match &flow.events[e as usize].kind {
            EventKind::Action {
                actor,
                action,
                next,
                ..
            } => {
                let a = flow.actor_of(*actor);
                (
                    (a.name.as_str(), a.actions[*action as usize].as_str()),
                    *next,
                )
            }
            other => panic!("event {e} isn't an action: {other:?}"),
        };
        let mut head = main;
        for f in dealt {
            let (asked, got, skip) = switch(head);
            assert_eq!(asked, f.touched());
            let (asked, done, mark) = switch(got);
            assert_eq!((asked, done), (f.got(), skip));
            let (set, grant) = runs(mark);
            assert_eq!(set, flows::said(SET_BOOL));
            assert_eq!(runs(grant.unwrap()).0, flows::said(flows::GRANT));
            head = skip;
        }
        assert_ne!(flows::said(IS_BOOL), runs(head).0, "past the last, the end");
        let gd = GameData::load(&romfs).unwrap();
        let (name, program) = exp(&gd, &fairies, &drops).unwrap();
        assert_eq!(murmur3(name.as_bytes()), DUE.1);
        for f in dealt {
            assert!(program.contains(&Op::Bool(murmur3(f.touched().as_bytes()))));
            assert!(program.contains(&Op::Bool(murmur3(f.got().as_bytes()))));
        }
        let none = exp(&gd, &fairies, &HashMap::new()).unwrap().1;
        assert_eq!(
            none,
            crate::goals::never(&gd).unwrap(),
            "false with none dealt"
        );
    }
}
