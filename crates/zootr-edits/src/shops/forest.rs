//! Until Mido lets Link by, the Kokiri Shop's keeper runs low: he sells
//! three goods and leaves boards in the other five slots. With Shopsanity
//! those slots are checks logic opens from the start, and one may hold the
//! sword Mido asks for. So the shop has its full shelf from the start.
//!
//! The Kokiri talk by the same flag, so it's left alone, and only what's in
//! the shop reads [`FULL`] in its place.

use anyhow::{Result, ensure};
use ounce_formats::{Byml, EventKind, Flowchart, murmur3};

use crate::checks;
use crate::flows::{GAME_DATA, IS_EXP, Rewrites, running_on};
use crate::gamedata::Op;
use crate::known::{field, flag, flow};
use crate::shows::{by_name, not, or};
use crate::world::presence_of;

/// The BoolExp that's always true.
const FULL: &str = "ZootrShelf.Full";

/// Whether Mido has let Link by.
fn restocked() -> &'static str {
    flag::MEET_DEKU_TREE_IS_AFTER_STEP02_EXP.get()
}

/// Has the shop's flow answer that the shelf is full wherever it asks.
pub fn write(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(flow::DISPLAY_SHOP, |shop| {
        let asks = asks(shop);
        ensure!(!asks.is_empty(), "the shop never asks who keeps it");
        (asks.into_iter()).try_for_each(|ask| shop.settle(ask, EventKind::YES))
    })
}

fn asks(shop: &Flowchart) -> Vec<u16> {
    running_on(shop, IS_EXP, GAME_DATA, restocked())
}

/// The shelves' BoolExps `exps` with [`FULL`] in place of the flag, and
/// [`FULL`] itself.
pub fn exps(exps: &[(String, Vec<Op>)]) -> Vec<(String, Vec<Op>)> {
    let (from, to) = (murmur3(restocked()), murmur3(FULL));
    let asks = by_name(restocked(), Op::Exp);
    let full = (FULL.to_owned(), or(asks.clone(), not(asks)));
    let moved = exps.iter().map(|(name, program)| {
        let program = program.iter().map(|op| match op {
            Op::Exp(hash) if *hash == from => Op::Exp(to),
            op => *op,
        });
        (name.clone(), program.collect())
    });
    [full].into_iter().chain(moved).collect()
}

/// Has each placement in `root`, a map's doc, that stands by the flag stand
/// by [`FULL`]. Whether there's any.
pub fn place(root: &mut Byml) -> Result<bool> {
    let mut changed = false;
    for actor in checks::actors_mut(root)? {
        if presence_of(actor).is_some_and(|p| p.flag == restocked()) {
            let presence = (actor.as_mut_map()?.get_mut(checks::PRESENCE)).expect("read above");
            let name = field::FLAG_NAME.get().into();
            (presence.as_mut_map()?).insert(name, Byml::String(FULL.into()));
            changed = true;
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{area_of, banc_files, hash_of, load_bancs};
    use crate::game::dev_dump;
    use crate::known::area;
    use crate::shops::{Slot, slots};

    #[test]
    fn the_shop_never_asks_if_mido_let_link_by() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites).unwrap();
        let shop = rewrites.flow(flow::DISPLAY_SHOP).unwrap();
        for ask in asks(&shop) {
            assert!(shop.links_to(ask).is_empty(), "#{ask} is still asked");
        }
    }

    #[test]
    fn every_kokiri_slot_stands_and_the_low_keepers_goods_do_not() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let low = |s: &&Slot| s.presence.values().any(|p| p.flag == restocked());
        let shop: Vec<_> = slots.iter().filter(low).collect();
        assert_eq!(shop.len(), 8);
        let mut files = banc_files(&romfs).unwrap();
        files.retain(|f| area_of(f) == area::KOKIRI_FOREST.get());
        let mut stands: Vec<u64> = Vec::new();
        for (_, doc) in load_bancs(&romfs, files) {
            let mut root = std::sync::Arc::unwrap_or_clone(doc.unwrap()).root;
            place(&mut root).unwrap();
            let full = (checks::actors(&root).unwrap().iter())
                .filter(|a| presence_of(a).is_some_and(|p| p.flag == FULL && !p.negated));
            stands.extend(full.filter_map(hash_of));
        }
        for slot in shop {
            let up = slot.placements.iter().filter(|p| stands.contains(p));
            assert_eq!(up.count(), 1, "{}", slot.holder());
        }
    }

    #[test]
    fn a_shelf_s_program_reads_the_full_shelf() {
        needs_names!();
        let own = or(by_name(restocked(), Op::Exp), by_name("Sold", Op::Bool));
        let moved = exps(&[("Shelf".to_owned(), own)]);
        let want = or(by_name(FULL, Op::Exp), by_name("Sold", Op::Bool));
        assert_eq!(moved[1], ("Shelf".to_owned(), want));
        assert_eq!(moved[0].0, FULL);
    }
}
