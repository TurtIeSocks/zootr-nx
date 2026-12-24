//! A touched fairy's give: the seed's half of [`zootr_hook::fairies`].
//! Every seed adds [`DUE`]: a dealt fairy touched and not got, else
//! false. With a fairy dealt, the map change flow gains [`EVENT`]: for
//! each touched and not got, set got, then grant its item inline with its
//! get window, as the pond's catch grants a fish's (`fish::flow`).

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::Flowchart;
use ounce_romfs::Romfs;
use zootr_hook::fairies::EVENT;

use super::{Fairy, VANILLA, kept};
use crate::checks::{self, Dropped};
use crate::flows::{self, Rewrites, string};
use crate::gamedata::{GameData, Op};
use crate::gifts::levels::Level;
use crate::known::ItemName;
use crate::shows::{and, any, by_name, not};
use crate::steps::{BANC, arg};
use crate::{grant, rsdb};

/// The fairies dealt another item: each gives through [`EVENT`].
fn dealt<'a>(
    fairies: &'a [Fairy],
    drops: &'a HashMap<u64, Dropped>,
) -> impl DoubleEndedIterator<Item = &'a Fairy> {
    fairies.iter().filter(|f| !kept(drops, f))
}

/// Whether a fairy is dealt another item, so [`EVENT`] is written.
pub fn due(fairies: &[Fairy], drops: &HashMap<u64, Dropped>) -> bool {
    dealt(fairies, drops).next().is_some()
}

/// [`DUE`]: a dealt fairy touched and not got, else false.
pub fn exp(
    gd: &GameData,
    fairies: &[Fairy],
    drops: &HashMap<u64, Dropped>,
) -> Result<(String, Vec<Op>)> {
    let due = |f: &Fairy| {
        let got = not(by_name(&f.got(), Op::Bool));
        and(by_name(&f.touched(), Op::Bool), got)
    };
    let program = match any(dealt(fairies, drops).map(due)) {
        none if none.is_empty() => crate::goals::never(gd)?,
        due => due,
    };
    Ok((crate::saved::FAIRY_DUE.name().into(), program))
}

/// Add [`EVENT`] to the map change flow: each dealt fairy, touched and not
/// got, sets got and grants its item, then the next is asked. Ammo, and a
/// line's item with progressive items on, give the step Link needs.
pub fn entry(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    fairies: &[Fairy],
    drops: &HashMap<u64, Dropped>,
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
            let item = checks::item_at(drops, f.hash, VANILLA);
            let asked = (item, &*f.touched(), &*f.got());
            next = once_if(flow, &bools, &inline, level, asked, next, next)?;
        }
        flow.add_entry(arg(EVENT), next)
    })
}

/// Ask Bool `asked`, then once by Bool `got`: grant `item` at the level
/// Link needs and go on to `after`. Unasked or got, go on to `skip`.
/// Returns the question.
pub(crate) fn once_if(
    flow: &mut Flowchart,
    bools: &flows::Bools,
    inline: &grant::Models,
    level: Level,
    (item, asked, got): (&ItemName, &str, &str),
    skip: u16,
    after: u16,
) -> Result<u16> {
    let grant = inline.push(flow, string(item), Some(after))?;
    let once = bools.once(flow, string(got), skip, grant)?;
    level.chain(flow, item, grant)?;
    bools.ask(flow, string(asked), once, skip)
}

/// [`EVENT`]'s event row: the map change's own. Its grant is inline, so
/// it binds no other flow.
pub fn event(events: &mut rsdb::Events) -> Result<()> {
    events.copy(&arg(EVENT), BANC)
}

#[cfg(test)]
mod tests {
    use ounce_formats::{Flowchart, murmur3};

    use super::*;
    use crate::fairies::built::{asks, runs};
    use crate::flows::{IS_BOOL, SET_BOOL};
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
        let drops: HashMap<u64, Dropped> = (dealt.iter())
            .map(|f| (f.hash, Dropped::from(item::HOOKSHOT)))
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
        let main = flow.start(&arg(EVENT)).unwrap();
        let mut head = main;
        for f in dealt {
            let (asked, got, skip) = asks(&flow, head);
            assert_eq!(asked, f.touched());
            let (asked, done, mark) = asks(&flow, got);
            assert_eq!((asked, done), (f.got().as_str(), skip));
            assert_eq!(runs(&flow, mark), flows::said(SET_BOOL));
            let grant = flow.next(mark).unwrap();
            assert_eq!(runs(&flow, grant), flows::said(flows::GRANT));
            head = skip;
        }
        assert_ne!(
            flows::said(IS_BOOL),
            runs(&flow, head),
            "past the last, the end"
        );
        let gd = GameData::load(&romfs).unwrap();
        let (_, program) = exp(&gd, &fairies, &drops).unwrap();
        for f in dealt {
            assert!(program.contains(&Op::Bool(murmur3(f.touched()))));
            assert!(program.contains(&Op::Bool(murmur3(f.got()))));
        }
        let none = exp(&gd, &fairies, &HashMap::new()).unwrap().1;
        assert_eq!(
            none,
            crate::goals::never(&gd).unwrap(),
            "false with none dealt"
        );
    }
}
