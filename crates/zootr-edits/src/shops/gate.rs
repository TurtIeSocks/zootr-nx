//! Gate Shop Shields & Tunics: a shop's own Deku Shield, Hylian Shield,
//! Goron Tunic and Zora Tunic stay off sale until Link holds that item
//! from somewhere else. Each goods entry's `Release` names a BoolExp on
//! the item's `IsGet`, so the gate is seed data, as in Ship.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::{Slot, slots};
use crate::gamedata::Op;
use crate::known::{ItemName, entry, field, item};
use crate::shows::owned;

/// Each gated goods actor and the item whose `IsGet` opens it.
const GATED: [(&ItemName, &ItemName); 4] = [
    (item::SHOP_WEAPON_SHIELD_DEKU, item::WEAPON_SHIELD_DEKU),
    (item::SHOP_WEAPON_SHIELD_HYLIAN, item::WEAPON_SHIELD_HYLIAN),
    (item::SHOP_ARMOR_GORON, item::ARMOR_ADULT_GORON),
    (item::SHOP_ARMOR_ZORA, item::ARMOR_ADULT_ZORA),
];

/// The BoolExp that opens goods selling `item`.
fn exp(item: &str) -> String {
    format!("ZootrShopGate.{item}")
}

/// Each gate's BoolExp: true once Link holds its item.
pub fn exps() -> Vec<(String, Vec<Op>)> {
    (GATED.iter())
        .map(|(_, item)| (exp(item.get()), owned(item.get())))
        .collect()
}

/// Gate every shield and tunic entry in every keeper's goods. A check
/// slot (`sold`) is left alone: it sells its own item once.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, sold: &[&Slot]) -> Result<()> {
    let mut keepers: BTreeMap<String, BTreeSet<i32>> = BTreeMap::new();
    for slot in slots(romfs)? {
        for keeper in &slot.keepers {
            keepers.entry(keeper.clone()).or_default();
        }
    }
    for slot in sold {
        for keeper in &slot.keepers {
            (keepers.entry(keeper.clone()).or_default()).insert(slot.goods_index);
        }
    }
    let suffix = format!(".game__component__{}.bgyml", field::SHOP_PARAM);
    for (keeper, dealt) in keepers {
        let pack = ActorPack::load(romfs, &keeper)?;
        for param in pack.files().into_iter().filter(|f| f.ends_with(&suffix)) {
            let data = pack.raw(&param).context("a listed file")?;
            if gated(data, &dealt)?.is_none() {
                continue;
            }
            builder
                .edit_param(&[&keeper], &param, |data| {
                    Ok(gated(data, &dealt)?.unwrap_or_else(|| data.to_vec()))
                })
                .with_context(|| format!("{keeper}'s gated goods"))?;
        }
    }
    Ok(())
}

/// A shop param with each shield and tunic entry, past the `dealt`
/// indices, released by its item's BoolExp. `None` when it sells none.
fn gated(data: &[u8], dealt: &BTreeSet<i32>) -> Result<Option<Vec<u8>>> {
    let mut doc = BymlDoc::parse(data)?;
    let root = doc.root.as_mut_map()?;
    let list = (root.get_mut(field::GOODS_LIST.get()))
        .context("a shop param without goods")?
        .as_mut_array()?;
    let mut any = false;
    for (index, entry) in list.iter_mut().enumerate() {
        if i32::try_from(index).is_ok_and(|i| dealt.contains(&i)) {
            continue;
        }
        let entry = entry.as_mut_map()?;
        let goods = (entry.get(field::ACTOR.get()))
            .and_then(|a| a.as_string().ok())
            .map(|a| a.to_string());
        let item = GATED.iter().find(|(shop, _)| {
            goods.as_deref().is_some_and(|a| {
                a.ends_with(&format!("/{}.engine__actor__ActorParam.gyml", shop.get()))
            })
        });
        let Some((_, item)) = item else { continue };
        let mut release = BymlMap::default();
        release.insert(
            field::IS_CHECK_RELEASE_GAME_DATA.to_string().into(),
            Byml::Bool(true),
        );
        release.insert(
            field::RELEASE_GAME_DATA.to_string().into(),
            Byml::String(exp(item.get()).into()),
        );
        entry.insert(entry::RELEASE.to_string().into(), Byml::Map(release));
        any = true;
    }
    Ok(any.then(|| doc.to_binary()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::Name;

    /// Every shield and tunic a keeper sells waits on its BoolExp, and a
    /// dealt index keeps selling its check.
    #[test]
    fn shields_and_tunics_wait_on_their_item_but_a_check_slot_does_not() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let slots = slots(&romfs).unwrap();
        let mut seen = BTreeSet::new();
        for slot in &slots {
            let Some((_, item)) = GATED.iter().find(|(shop, _)| slot.goods == shop.get()) else {
                continue;
            };
            let suffix = format!(".game__component__{}.bgyml", field::SHOP_PARAM);
            let index = slot.goods_index as usize;
            let entry = |data: &[u8], key: &Name| {
                let doc = BymlDoc::parse(data).unwrap();
                let list = doc.root.as_map().unwrap()[field::GOODS_LIST.get()].clone();
                let entry = list.as_array().unwrap().get(index).cloned()?;
                entry.as_map().unwrap().get(key.get()).cloned()
            };
            let sells = |data: &[u8]| {
                let actor = entry(data, field::ACTOR);
                actor.is_some_and(|a| {
                    a.as_string()
                        .unwrap()
                        .contains(&format!("/{}.", slot.goods))
                })
            };
            // A keeper's param that sells the slot's goods at its index.
            let mut params = Vec::new();
            for keeper in &slot.keepers {
                let pack = ActorPack::load(&romfs, keeper).unwrap();
                for file in pack.files().into_iter().filter(|f| f.ends_with(&suffix)) {
                    params.push(pack.raw(&file).unwrap().to_vec());
                }
            }
            let data = params.into_iter().find(|d| sells(d)).unwrap();
            let release = |dealt: &BTreeSet<i32>| {
                let new = gated(&data, dealt).unwrap().unwrap_or_else(|| data.clone());
                let release = entry(&new, entry::RELEASE)?;
                let release = release.as_map().unwrap();
                release.get(field::RELEASE_GAME_DATA.get()).cloned()
            };
            let name = Byml::String(exp(item.get()).into());
            assert_eq!(release(&BTreeSet::new()), Some(name), "{}", slot.goods);
            let dealt = BTreeSet::from([slot.goods_index]);
            assert_eq!(release(&dealt), None, "{} dealt", slot.goods);
            seen.insert(slot.goods.clone());
        }
        assert_eq!(seen.len(), GATED.len(), "{seen:?}");
    }
}
