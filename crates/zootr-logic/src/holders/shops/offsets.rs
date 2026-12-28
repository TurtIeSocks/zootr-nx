//! What a keeper takes off a goods' own price in his list: the Goron Shop's
//! five bombs and the Zora Shop's fish ask less there than anywhere else.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use anyhow::Result;
use ounce_formats::{Byml, BymlDoc, Fields};
use ounce_romfs::{ActorPack, Romfs};

use super::Slot;
use crate::actors::pouch_actor;
use crate::known::field;

/// Whether `file` in a keeper's pack is a shop param.
pub fn is_shop_param(file: &str) -> bool {
    file.ends_with(&format!(".game__component__{}.bgyml", field::SHOP_PARAM))
}

/// Every keeper's goods lists, each pack read once.
#[derive(Default)]
pub struct Offsets(HashMap<String, Vec<Byml>>);

impl Offsets {
    /// What `slot`'s keepers always add to its goods' price: 0 for most.
    pub fn of(&mut self, romfs: &Romfs, slot: &Slot) -> Result<i32> {
        for keeper in &slot.keepers {
            let mut lists = self.lists(romfs, keeper)?.iter();
            if let Some(offset) = lists.find_map(|list| offset(list, slot)) {
                return Ok(offset);
            }
        }
        Ok(0)
    }

    fn lists(&mut self, romfs: &Romfs, keeper: &str) -> Result<&[Byml]> {
        Ok(match self.0.entry(keeper.to_owned()) {
            Entry::Occupied(kept) => kept.into_mut(),
            Entry::Vacant(new) => {
                let pack = ActorPack::load(romfs, keeper)?;
                let params = pack.files().into_iter().filter(|f| is_shop_param(f));
                let lists = params
                    .filter_map(|f| pack.raw(&f))
                    .map(|data| Ok(BymlDoc::parse(data)?.root));
                new.insert(lists.collect::<Result<_>>()?)
            }
        })
    }
}

/// The offset in the shop param `list` at `slot`'s entry, if it sells its
/// goods there and has one.
fn offset(list: &Byml, slot: &Slot) -> Option<i32> {
    let goods = list.look(field::GOODS_LIST)?.as_array().ok()?;
    let entry = goods.get(usize::try_from(slot.goods_index).ok()?)?;
    (entry.look(field::ACTOR)? == &pouch_actor(&slot.goods)).then_some(())?;
    entry.look(field::PRICE_OFFSET)?.as_int().ok()
}
