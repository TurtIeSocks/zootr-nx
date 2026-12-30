//! Before a sale the shop asks whether the goods all fit in Link's pouch,
//! and warns him when they don't. No vanilla shop sells rupees, and for
//! rupees the pouch answers "only some" with the wallet far from full, so
//! the keeper said the bag was full on every rupee a check slot sold. A
//! rupee sale skips the question. Past the wallet's cap the excess is lost,
//! as with any rupee Link picks up. So does a Fairy's, which the pouch has
//! no room for at full health: the hook then puts it in an empty bottle.

use anyhow::{Result, ensure};
use ounce_formats::{BymlDoc, EventKind, Fields, Flowchart};
use ounce_romfs::Romfs;

use crate::actors::{POUCH_ACTOR_INFO, row_id};
use crate::flows::{self, Rewrites};
use crate::known::{ActorName, EntryName, ItemName, actor, entry, field, flow, item};

/// Whether the item a shop sale gives fits Link's pouch.
pub(super) const FITS: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_QUERY_CAN_ADD_TO_PORCH_BY_GAME_DATA,
);
/// The pouch category of every rupee.
const RUPEE: &str = "Rupee";

/// Every pouch row that's a rupee.
fn rupees(romfs: &Romfs) -> Result<Vec<ItemName>> {
    let pouch = BymlDoc::parse(&romfs.read(POUCH_ACTOR_INFO)?)?;
    let is_rupee = |r: &&ounce_formats::Byml| {
        let category = r.look(field::POUCH_CATEGORY);
        category
            .and_then(|c| c.as_string().ok())
            .is_some_and(|c| *c == RUPEE)
    };
    let rows = pouch.root.as_array()?.iter().filter(is_rupee);
    let rupees: Vec<ItemName> = rows.map(|r| ItemName::of(row_id(r))).collect();
    ensure!(!rupees.is_empty(), "no rupee in the pouch's table");
    Ok(rupees)
}

/// Has every pouch question in the shop flow pass a rupee or a Fairy as
/// fitting.
pub fn write(rewrites: &mut Rewrites) -> Result<()> {
    let mut goods = rupees(rewrites.romfs())?;
    goods.push(*item::OBJ_FAIRY);
    rewrites.edit(flow::DISPLAY_SHOP, |flow| skip(flow, &goods))
}

fn skip(flow: &mut Flowchart, goods: &[ItemName]) -> Result<()> {
    let asks = flows::running(flow, FITS);
    ensure!(!asks.is_empty(), "the shop flow asks no pouch question");
    for ask in asks {
        let fits = flow.case(ask, EventKind::YES)?;
        let into = flow.links_to(ask);
        let goods = goods.iter().map(|good| (good, fits));
        let first = super::selected(flow, goods, ask)?;
        flow.link_all(into, Some(first))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::param;
    use crate::game::dev_dump;

    #[test]
    fn a_rupee_or_fairy_sale_passes_the_pouch_question_as_fitting() {
        let Some(romfs) = dev_dump() else { return };
        let mut goods = rupees(&romfs).unwrap();
        assert!(goods.contains(item::OBJ_RUPEE_RED));
        goods.push(*item::OBJ_FAIRY);
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites).unwrap();
        let flow = rewrites.flow(flow::DISPLAY_SHOP).unwrap();
        let asks = flows::running(&flow, FITS);
        assert!(!asks.is_empty());
        for ask in asks {
            let fits = flow.case(ask, EventKind::YES).unwrap();
            // Whatever came to the question first asks each good by name,
            // each going on to where the question's yes goes.
            let mut seen = Vec::new();
            let mut at = flow.links_to(ask);
            while let [ounce_formats::Link::Branch(e, 1)] = at[..] {
                let EventKind::Switch { params, cases, .. } = &flow.events[e as usize].kind else {
                    break;
                };
                let Some(good) = param(params, field::VALUE) else {
                    break;
                };
                assert_eq!(cases[0].1, fits, "{good}");
                seen.push(good.to_owned());
                at = flow.links_to(e);
            }
            seen.reverse();
            assert_eq!(seen, goods, "pouch question {ask}");
        }
    }
}
