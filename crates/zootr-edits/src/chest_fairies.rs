//! A chest asks whether its item fits Link's pouch, and only shows one that
//! doesn't. At full health a Fairy doesn't, so the hook, which puts it in an
//! empty bottle as the pouch adds it, never ran. A Fairy skips the question.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart};

use crate::checks::Dropped;
use crate::chest_levels::FLOWS;
use crate::flows::{self, FITS_POUCH, Model, Rewrites};
use crate::known::{ActorName, EntryName, actor, entry, field, item, scene};

/// The query whether an `ActorName` is a Fairy.
const IS_FAIRY: (&ActorName, &EntryName) = (actor::POUCH_SYSTEM_ACTOR, entry::EVENT_QUERY_IS_FAIRY);

/// Has both chest flows add a Fairy without asking if it fits, when `drops`
/// deals one.
pub fn write(rewrites: &mut Rewrites, drops: &HashMap<u64, Dropped>) -> Result<()> {
    if !drops.values().any(|d| d.item == *item::OBJ_FAIRY) {
        return Ok(());
    }
    let gets = flows::timeline(rewrites.romfs(), scene::SY_GET)?;
    let is_fairy = Model::first(&gets, IS_FAIRY)?;
    for chest in FLOWS {
        rewrites.edit(chest, |flow| skip(flow, &is_fairy))?;
    }
    Ok(())
}

fn skip(flow: &mut Flowchart, is_fairy: &Model) -> Result<()> {
    let ask = flows::only(flow, FITS_POUCH)?;
    let fits = flow.case(ask, EventKind::YES)?;
    let into = flow.links_to(ask);
    let held = flows::params_mut(&mut flow.events[ask as usize].kind);
    let held = flows::held_mut(held, field::ACTOR).expect("the question names its item");
    let sets = [(field::ACTOR_NAME, held.clone())];
    let first = is_fairy.ask(flow, sets, fits, ask)?;
    flow.link_all(into, Some(first))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::ItemName;

    fn dealt(item: &ItemName) -> HashMap<u64, Dropped> {
        HashMap::from([(1, Dropped::from(item))])
    }

    #[test]
    fn a_chests_fairy_is_added_without_asking_if_it_fits() {
        let Some(romfs) = dev_dump() else { return };
        for chest in FLOWS {
            let mut rewrites = Rewrites::new(&romfs);
            write(&mut rewrites, &dealt(item::HOOKSHOT)).unwrap();
            let vanilla = flows::render(&rewrites.flow(chest).unwrap());
            write(&mut rewrites, &dealt(item::OBJ_FAIRY)).unwrap();
            let flow = rewrites.flow(chest).unwrap();
            assert_ne!(flows::render(&flow), vanilla);
            let ask = flows::only(&flow, FITS_POUCH).unwrap();
            let first = flows::only(&flow, IS_FAIRY).unwrap();
            assert_eq!(flow.case(first, EventKind::NO).unwrap(), ask);
            assert_eq!(flow.links_to(ask).len(), 1, "only the Fairy's question");
            let added = flow.case(ask, EventKind::YES).unwrap();
            assert_eq!(flow.case(first, EventKind::YES).unwrap(), added);
        }
    }
}
