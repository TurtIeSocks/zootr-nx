//! Gate Shop Shields & Tunics: a shop's own Deku Shield, Hylian Shield,
//! Goron Tunic and Zora Tunic stay off sale until Link holds that item
//! from somewhere else. Each goods entry's `Release` names a BoolExp on
//! the item's `IsGet`, so the gate is seed data, as in Ship.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::slots;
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
fn exp(item: &ItemName) -> String {
    format!("ZootrShopGate.{item}")
}

/// Each gate's BoolExp: true once Link holds its item.
pub fn exps() -> Vec<(String, Vec<Op>)> {
    (GATED.iter())
        .map(|(_, item)| (exp(item), owned(item.get())))
        .collect()
}

/// Gate every shield and tunic entry in every keeper's goods. A check slot
/// is left alone: `shops::write`, which runs first, has its entry name its
/// stand-in. Fails when the keepers no longer sell one of [`GATED`].
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let slots = slots(romfs)?;
    let keepers: BTreeSet<&String> = slots.iter().flat_map(|s| &s.keepers).collect();
    let suffix = format!(".game__component__{}.bgyml", field::SHOP_PARAM);
    let mut found: BTreeSet<&ItemName> = BTreeSet::new();
    for keeper in keepers {
        let pack = ActorPack::load(romfs, keeper)?;
        for param in pack.files().into_iter().filter(|f| f.ends_with(&suffix)) {
            let data = pack.raw(&param).context("a listed file")?;
            let Some((_, sold)) = gated(data)? else {
                continue;
            };
            found.extend(sold);
            builder
                .edit_param(&[keeper], &param, |data| {
                    Ok(gated(data)?.map_or_else(|| data.to_vec(), |(new, _)| new))
                })
                .with_context(|| format!("{keeper}'s gated goods"))?;
        }
    }
    let missing: Vec<_> = (GATED.iter())
        .filter(|(shop, _)| !found.contains(shop))
        .collect();
    ensure!(missing.is_empty(), "no keeper sells {missing:?} to gate");
    Ok(())
}

/// A shop param with each shield and tunic entry released by its item's
/// BoolExp, and the goods so released. `None` when it sells none.
fn gated(data: &[u8]) -> Result<Option<(Vec<u8>, Vec<&'static ItemName>)>> {
    let mut doc = BymlDoc::parse(data)?;
    let root = doc.root.as_mut_map()?;
    let list = (root.get_mut(field::GOODS_LIST.get()))
        .context("a shop param without goods")?
        .as_mut_array()?;
    let mut sold = Vec::new();
    for entry in list {
        let entry = entry.as_mut_map()?;
        let goods = (entry.get(field::ACTOR.get()))
            .and_then(|a| a.as_string().ok())
            .map(|a| a.to_string());
        let item = GATED
            .iter()
            .find(|(shop, _)| goods.as_deref().and_then(ounce_romfs::actor_of) == Some(shop.get()));
        let Some(&(shop, item)) = item else { continue };
        let mut release = BymlMap::default();
        release.insert(
            field::IS_CHECK_RELEASE_GAME_DATA.to_string().into(),
            Byml::Bool(true),
        );
        release.insert(
            field::RELEASE_GAME_DATA.to_string().into(),
            Byml::String(exp(item).into()),
        );
        entry.insert(entry::RELEASE.to_string().into(), Byml::Map(release));
        sold.push(shop);
    }
    Ok((!sold.is_empty()).then(|| (doc.to_binary(), sold)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::pouch_actor;
    use crate::game::{dev_dump, read_built};
    use crate::shops::Slot;
    use ounce_romfs::pack_file;
    use roead::sarc::Sarc;
    use std::path::Path;

    /// What each of `slot`'s keepers sells at its index, and what releases
    /// it, in the mod at `dir`.
    fn sells(romfs: &Romfs, dir: &Path, slot: &Slot) -> Vec<(Byml, Option<Byml>)> {
        let suffix = format!(".game__component__{}.bgyml", field::SHOP_PARAM);
        let mut out = Vec::new();
        for keeper in &slot.keepers {
            let packed = pack_file(keeper);
            // A keeper with nothing to gate has no pack in the mod.
            let data = match dir.join("romfs").join(&packed).exists() {
                true => read_built(romfs, dir, &packed),
                false => romfs.read(&packed).unwrap(),
            };
            let pack = Sarc::new(data).unwrap();
            for file in pack
                .files()
                .filter(|f| f.name.is_some_and(|n| n.ends_with(&suffix)))
            {
                let doc = BymlDoc::parse(file.data).unwrap();
                let list = &doc.root.as_map().unwrap()[field::GOODS_LIST.get()];
                let list = list.as_array().unwrap();
                let Some(entry) = list.get(slot.goods_index as usize) else {
                    continue;
                };
                let entry = entry.as_map().unwrap();
                let release = (entry.get(entry::RELEASE.get()))
                    .map(|r| r.as_map().unwrap()[field::RELEASE_GAME_DATA.get()].clone());
                out.push((entry[field::ACTOR.get()].clone(), release));
            }
        }
        out
    }

    /// Every shield and tunic a keeper sells waits on its BoolExp. One dealt
    /// a check sells its stand-in, as `stock_once` left it.
    #[test]
    fn shields_and_tunics_wait_on_their_item_but_a_check_slot_does_not() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let gated: Vec<_> = (slots.iter())
            .filter_map(|s| {
                let (_, item) = GATED.iter().find(|(shop, _)| s.goods == shop.get())?;
                Some((s, Some(Byml::String(exp(item).into()))))
            })
            .collect();
        let sold: BTreeSet<_> = gated.iter().map(|(s, _)| &s.goods).collect();
        assert_eq!(sold.len(), GATED.len(), "{sold:?}");
        for dealt in [None, Some(gated[0].0)] {
            let dir = scratch::dir("zootr-shop-gate");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            crate::shops::stock_once(&romfs, &mut builder, dealt.into_iter()).unwrap();
            write(&romfs, &mut builder).unwrap();
            builder.finish().unwrap();
            for (slot, gate) in &gated {
                let entry = match dealt.is_some_and(|d| d.hash() == slot.hash()) {
                    true => (pouch_actor(&slot.actor()), None),
                    false => (pouch_actor(&slot.goods), gate.clone()),
                };
                let sells = sells(&romfs, &dir, slot);
                assert!(sells.contains(&entry), "{}: {sells:?}", slot.holder());
                let open = (pouch_actor(&slot.goods), None);
                assert!(!sells.contains(&open), "{} ungated", slot.holder());
            }
        }
    }
}
