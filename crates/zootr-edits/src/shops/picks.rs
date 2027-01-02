//! Which slot Link picks. The shop flow is one for every keeper, and
//! nothing it keeps names the slot. While Link shops, the keeper's own Bool
//! is set (its flow passes it to the shop's as `GameDataName`), and GameData
//! holds the goods-list entry of the slot he picked. So the two together
//! tell it. Which shop he opened at all needs only the keeper's Bool.

use std::collections::BTreeSet;

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart, Value};
use ounce_romfs::Romfs;

use super::{Counts, Slot, dealt};
use crate::flows::{self, EQUAL, GAME_DATA, GREATER, IS_BOOL, IS_INT, LESS, Model, param, string};
use crate::known::{entry, field, flag, flow};

/// Each shop's dealt slots, by the Bool its keeper talks by.
pub(super) struct Picks<'a>(Vec<(String, Vec<&'a Slot>)>);

impl<'a> Picks<'a> {
    pub(super) fn of(romfs: &Romfs, slots: &'a [Slot], counts: Counts) -> Result<Self> {
        let mut shops: Vec<(String, Vec<&Slot>)> = Vec::new();
        for slot in dealt(slots, counts) {
            match shops.iter_mut().find(|(_, s)| s[0].shop == slot.shop) {
                Some((_, s)) => s.push(slot),
                None => shops.push((talking(romfs, &slot.keepers)?, vec![slot])),
            }
        }
        Ok(Self(shops))
    }

    /// Push the questions which slot is picked: which keeper is talking,
    /// then which entry of his. A dealt slot goes to what `to` pushes for
    /// it, any other to `other`. Returns the first.
    pub(super) fn ask(
        &self,
        flow: &mut Flowchart,
        other: u16,
        mut to: impl FnMut(&mut Flowchart, &Slot) -> Result<u16>,
    ) -> Result<u16> {
        let is_bool = Model::first(flow, IS_BOOL)?;
        let mut head = other;
        for (talking, slots) in self.0.iter().rev() {
            let mut which = other;
            for slot in slots.iter().rev() {
                let picked = to(flow, slot)?;
                let mut params = is_bool.params.clone();
                flows::set(&mut params, GAME_DATA, string(flag::SHOP_SELECT_ITEM_INDEX))?;
                params.push((field::VALUE.to_string(), Value::Int(vec![slot.goods_index])));
                let (actor, query) = flow.query(&is_bool.actor, IS_INT.1);
                let cases = vec![(LESS, which), (EQUAL, picked), (GREATER, which)];
                which = flow.push(EventKind::Switch {
                    actor,
                    query,
                    params,
                    cases,
                });
            }
            head = is_bool.ask(flow, [(GAME_DATA, string(talking))], which, head)?;
        }
        Ok(head)
    }

    /// Push the questions which shop Link just opened: each of its dealt
    /// slots goes to what `to` marks for it, each on what the one before
    /// it marked, and any other keeper to `other`. Returns the first.
    pub(super) fn open(
        &self,
        flow: &mut Flowchart,
        other: u16,
        mut to: impl FnMut(&mut Flowchart, &Slot, u16) -> Result<u16>,
    ) -> Result<u16> {
        let is_bool = Model::first(flow, IS_BOOL)?;
        let mut head = other;
        for (talking, slots) in self.0.iter().rev() {
            let mut marks = other;
            for slot in slots.iter().rev() {
                marks = to(flow, slot, marks)?;
            }
            head = is_bool.ask(flow, [(GAME_DATA, string(talking))], marks, head)?;
        }
        Ok(head)
    }
}

/// The Bool set while Link shops with one of `keepers`.
fn talking(romfs: &Romfs, keepers: &[String]) -> Result<String> {
    let mut found = BTreeSet::new();
    // Not every actor near a shelf has a flow of its own.
    let own = keepers.iter().filter(|k| romfs.has(&flows::rel(k)));
    for keeper in own {
        let Some(flow) = flows::load(romfs, keeper)? else {
            continue;
        };
        for e in &flow.events {
            if let EventKind::SubFlow {
                flowchart,
                entry_point,
                params,
                ..
            } = &e.kind
                && flowchart == flow::DISPLAY_SHOP.get()
                && entry_point == entry::ROOT_BUY.get()
            {
                found.extend(param(params, GAME_DATA).map(str::to_owned));
            }
        }
    }
    let what = format_args!("Bools of {found:?} that keepers {keepers:?} shop by");
    flows::single(&found, what).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::shops::slots;

    #[test]
    fn each_shop_is_known_by_one_keeper_bool() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let mut seen = BTreeSet::new();
        for shop in super::super::SHOPS {
            let slot = slots.iter().find(|s| s.shop == shop).unwrap();
            assert!(
                seen.insert(talking(&romfs, &slot.keepers).unwrap()),
                "{shop}"
            );
        }
        assert_eq!(seen.len(), 8);
    }
}
