//! Shopsanity: shelf slots as checks. Each check slot gets an actor of its
//! own, built from its vanilla goods' pack and the seed's item, that sells
//! the item once at a price rolled from the seed. The slots themselves are
//! `holders::shops`.

pub mod bags;
mod boards;
mod captions;
pub mod cursors;
pub mod discount;
pub mod forest;
mod gaps;
pub mod gate;
mod picks;
pub mod refusals;
pub mod rupees;
mod signs;
pub mod sold;
mod steps;
mod tags;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Flowchart};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};
use zootr_hook::Cursor;

use crate::actors::{Tables, pouch_actor};
use crate::checks::{self, Dropped, GYAML};
use crate::flows::{IS_STRING, Model};
use crate::heights;
use crate::known::{FlagName, ItemName, Name, entry, field, flag};
use crate::made::Items;
use crate::standins::{Stand, StandIn};

pub use crate::holders::shops::*;
pub use boards::facing;
pub use captions::captions;
pub use gaps::gaps;
pub use steps::Shelves;

/// The goods' name under the browse cursor.
const SELECTED: &FlagName = flag::SHOP_SELECT_ITEM_NAME;

/// Push the questions which of `goods` is under the cursor onto the shop's
/// `flow`: each goes to its event, any other to `other`. Returns the first.
fn selected<'a>(
    flow: &mut Flowchart,
    goods: impl IntoIterator<Item = (&'a ItemName, u16), IntoIter: DoubleEndedIterator>,
    other: u16,
) -> Result<u16> {
    let goods = goods.into_iter().map(|(item, to)| (item.get(), to));
    Model::first(flow, IS_STRING)?.match_string(flow, SELECTED, goods, other)
}

/// The items the first `count` slots of each shop sell, by slot.
fn sells<'a>(
    slots: &'a [Slot],
    counts: Counts,
    drops: &'a HashMap<u64, Dropped>,
) -> impl Iterator<Item = (&'a Slot, &'a ItemName)> {
    let open = dealt(slots, counts);
    open.map(|s| (s, checks::item_at(drops, s.hash(), s.vanilla())))
}

/// Build each check slot's actor and its RSDB rows, and return the
/// placement fields, as `HASH.PATH=VALUE`, that shelve it, and each
/// stand-in's cursor entry ([`cursors`]).
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    shelves: &Shelves,
    items: &Items,
) -> Result<(Vec<String>, Vec<Cursor>)> {
    let (mut fields, mut entries) = (Vec::new(), Vec::new());
    stock_once(romfs, builder, shelves.sold.iter().copied())?;
    let gaps = match shelves.stands.is_empty() {
        true => HashMap::new(),
        false => gaps(romfs, tables, &slots(romfs)?)?,
    };
    let counts = shelves.stands.iter().filter_map(|s| s.several);
    tags::write(romfs, builder, tables, counts.collect())?;
    for stand in &shelves.stands {
        let (slot, item, name) = (stand.slot, stand.item, &stand.actor);
        let sale = StandIn {
            name,
            template: builder.pack(&slot.goods)?,
            item: items.pack(romfs, item)?,
            glint: None,
            price: Some(
                items
                    .asking(items.prices.shops)
                    .of(slot.hash(), slot.vanilla),
            ),
            stand: Stand::Shelf {
                turn: slot.rotate.unwrap_or_default(),
                gap: gaps.get(&slot.hash()).copied(),
                plank: heights::plank(slot.hash()),
            },
            display: false,
        };
        let placed = (sale.build(builder, tables))
            .with_context(|| format!("{} selling {item}", slot.holder()))?;
        for h in &stand.placements {
            fields.push(format!("{h}.{GYAML}={name}"));
            fields.extend(placed.fields(*h));
        }
        if let Some(middle) = placed.middle {
            entries.push(cursors::entry(slot.pos, placed.rise, middle));
        }
        if let Some(count) = stand.several {
            let tag = count.sign();
            fields.extend(stand.signs.iter().map(|h| format!("{h}.{GYAML}={tag}")));
        }
    }
    Ok((fields, entries))
}

/// A check slot's entry in a keeper's goods list: its index, the vanilla
/// goods it named, and the stand-in it names now.
struct Kept<'a> {
    index: i32,
    goods: &'a ItemName,
    actor: String,
}

impl<'a> Kept<'a> {
    fn of(slot: &'a Slot) -> Self {
        let (index, goods, actor) = (slot.goods_index, &slot.goods, slot.actor());
        Self {
            index,
            goods,
            actor,
        }
    }
}

/// Each of `slots`' entries in its keepers' goods lists names its stand-in,
/// whose price the game asks, with a stock of one, so the game sells it
/// once, then shows it sold out. Every vanilla slot's stock is endless. A
/// slot in no keeper's list fails the seed.
fn stock_once<'a>(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    slots: impl Iterator<Item = &'a Slot>,
) -> Result<()> {
    let slots: Vec<&Slot> = slots.collect();
    let mut by_keeper: HashMap<&str, Vec<Kept>> = HashMap::new();
    for slot in &slots {
        for keeper in &slot.keepers {
            by_keeper.entry(keeper).or_default().push(Kept::of(slot));
        }
    }
    let mut keepers: Vec<_> = by_keeper.into_iter().collect();
    keepers.sort_by_key(|(keeper, _)| *keeper);
    let listed = RefCell::new(HashSet::new());
    for (keeper, goods) in keepers {
        let pack = ActorPack::load(romfs, keeper)?;
        for param in pack.files().into_iter().filter(|f| is_shop_param(f)) {
            builder
                .edit_param(&[keeper], &param, |data| {
                    limited(data, &goods, &mut listed.borrow_mut())
                })
                .with_context(|| format!("{keeper}'s goods"))?;
        }
    }
    let listed = listed.into_inner();
    for slot in slots {
        let holder = slot.holder();
        ensure!(
            listed.contains(&slot.actor()),
            "no keeper lists {holder} for sale"
        );
    }
    Ok(())
}

/// The goods entry at `index` of a shop param, if it has one.
#[cfg(test)]
fn entry_at(data: &[u8], index: i32) -> Option<ounce_formats::BymlMap> {
    let doc = BymlDoc::parse(data).unwrap();
    let list = &doc.root.as_map().unwrap()[field::GOODS_LIST.get()];
    let entry = list.as_array().unwrap().get(index as usize)?;
    Some(entry.as_map().unwrap().clone())
}

/// What a goods entry adds to its price: always, and while a flag is set.
const OFFSETS: [&Name; 2] = [field::PRICE_OFFSET, field::CONDITIONAL_PRICE_OFFSET_LIST];

/// A shop param with each of `goods` naming its stand-in, stocked once,
/// and that stand-in added to `listed`. A stand-in sells from the start,
/// so no flag holds it back: the game's own goods can wait for one, or show
/// sold out until one. An entry selling other goods at
/// that index is left alone: that keeper doesn't keep the slot. What he
/// takes off his own goods goes: the shelf's price is what Link pays.
fn limited(data: &[u8], goods: &[Kept], listed: &mut HashSet<String>) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(data)?;
    let root = doc.root.as_mut_map()?;
    let list = (root.get_mut(field::GOODS_LIST.get()))
        .context("a shop param without goods")?
        .as_mut_array()?;
    for kept in goods {
        let at = usize::try_from(kept.index).ok();
        let Some(entry) = at.and_then(|i| list.get_mut(i)) else {
            continue;
        };
        let entry = entry.as_mut_map()?;
        if entry.get(field::ACTOR.get()) == Some(&pouch_actor(kept.goods)) {
            // The game asks the price of the entry's actor, not the shelf's.
            entry.insert(field::ACTOR.to_string().into(), pouch_actor(&kept.actor));
            entry.insert(field::STOCK_NUM.to_string().into(), Byml::I32(1));
            entry.remove(entry::RELEASE.get());
            for off in OFFSETS {
                entry.remove(off.get());
            }
            listed.insert(kept.actor.clone());
        }
    }
    Ok(doc.to_binary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::*;
    use crate::game::dev_dump;
    use crate::gamedata::GameData;
    use crate::known::{ItemName, item};
    use crate::settings::NewGame;
    use crate::settings::{DungeonKeys, KeyRings};
    use crate::standins::*;
    use ounce_formats::BymlMap;
    use ounce_romfs::pack_path;
    use roead::sarc::Sarc;
    use std::collections::BTreeSet;

    #[test]
    fn a_shield_stands_up_on_a_shelf_and_a_medallion_stays_as_its_vertices_say() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let span = |item: &ItemName| {
            let pack = ActorPack::load(&romfs, item).unwrap();
            let pose = given_pose(&tables.actor, &pack).unwrap();
            let shown = heights::shown(&pack, &pack, heights::Role::Shelf, Some(&pose)).unwrap();
            shown
                .hull(&tables.actor, item)
                .unwrap()
                .span(&heights::UPRIGHT)
        };
        // Posed in their own shop poses, they stand on their rims at the
        // placement, which sits on its plank's collision to 3 cm.
        for shield in [item::T_BOX_SHIELD_DEKU, item::T_BOX_SHIELD_HYLIAN] {
            let (lo, _) = span(shield);
            assert!(lo.abs() < 0.03, "{shield:?}: {lo}");
        }
        // The token's pose leaves a medallion centred on its origin.
        let (lo, hi) = span(item::MEDAL_FIRE);
        assert!(lo < -0.05 && (lo + hi).abs() < 0.02, "{lo} {hi}");
    }

    #[test]
    fn every_slot_is_kept_and_a_check_slot_sells_its_stand_in_once() {
        let Some(romfs) = dev_dump() else { return };
        let params = |keeper: &str| {
            let pack = ActorPack::load(&romfs, keeper).unwrap();
            (pack.files().into_iter())
                .filter(|f| is_shop_param(f))
                .map(|f| pack.raw(&f).unwrap().to_vec())
                .collect::<Vec<_>>()
        };
        let stock = |data: &[u8], index: i32| {
            let entry = entry_at(data, index).unwrap();
            let actor = entry[field::ACTOR.get()].as_string().unwrap().to_string();
            let stock = entry.get(field::STOCK_NUM.get());
            (actor, stock.map(|s| s.as_int::<i32>().unwrap()))
        };
        let held = |data: &[u8], index| {
            let entry = entry_at(data, index).unwrap();
            let Some(release) = entry.get(entry::RELEASE.get()) else {
                return false;
            };
            (release.as_map().unwrap().values()).any(|asks| matches!(asks, Byml::Bool(true)))
        };
        let offset = |data: &[u8], index| {
            let entry = entry_at(data, index).unwrap();
            OFFSETS.iter().any(|off| match entry.get(off.get()) {
                Some(Byml::I32(rupees)) => *rupees != 0,
                Some(Byml::Array(when)) => !when.is_empty(),
                _ => false,
            })
        };
        let (mut freed, mut cheaper) = (BTreeSet::new(), BTreeSet::new());
        for slot in slots(&romfs).unwrap() {
            let index = slot.goods_index;
            let goods = [Kept::of(&slot)];
            let mut kept = 0;
            for data in slot.keepers.iter().flat_map(|k| params(k)) {
                let (actor, before) = stock(&data, index);
                let sold = limited(&data, &goods, &mut HashSet::new()).unwrap();
                let (names, after) = stock(&sold, index);
                if Byml::String(actor.clone().into()) == pouch_actor(&slot.goods) {
                    kept += 1;
                    // Mostly endless. The keeper before the Deku Tree sells some
                    // goods once already, and leaves the shield's out.
                    assert!(matches!(before, None | Some(-1 | 1)), "{}", slot.holder());
                    assert_eq!(after, Some(1), "{}", slot.holder());
                    if held(&data, index) {
                        freed.insert(slot.holder());
                    }
                    assert!(!held(&sold, index), "{}", slot.holder());
                    if offset(&data, index) {
                        cheaper.insert(slot.holder());
                    }
                    assert!(!offset(&sold, index), "{}", slot.holder());
                    // Its stand-in, so the shelf asks the stand-in's price.
                    let names = Byml::String(names.into());
                    assert_eq!(names, pouch_actor(&slot.actor()), "{}", slot.holder());
                } else {
                    assert_eq!((names, after), (actor, before), "{}", slot.holder());
                }
            }
            assert!(kept > 0, "{} has no keeper", slot.holder());
        }
        // The bombs of both bazaars and the Blue Fire of both potion shops,
        // and the five the Kokiri Shop has once Mido lets Link by.
        assert_eq!(freed.len(), 4 + 5, "{freed:?}");
        // The Hylian Shield, the five bombs and the fish. Kakariko's keeper
        // asks the shield's full price: his own list, which has no discount,
        // stands over the Market's in his pack.
        let want = [
            "Goron Shop 2",
            "Kakariko Bazaar 6",
            "Market Bazaar 6",
            "Zora Shop 3",
        ];
        assert_eq!(cheaper, want.map(str::to_owned).into());
    }

    /// Its shelf would show the stand-in while the keeper sold the vanilla
    /// goods, endlessly.
    #[test]
    fn a_check_slot_no_keeper_lists_fails_the_seed() {
        let Some(romfs) = dev_dump() else { return };
        let mut lost = slots(&romfs).unwrap().swap_remove(0);
        lost.goods_index = i32::MAX;
        let dir = scratch::dir("zootr-shop-lost");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let err = stock_once(&romfs, &mut builder, [&lost].into_iter()).unwrap_err();
        assert!(err.to_string().contains(&lost.holder()), "{err:#}");
    }

    #[test]
    fn a_slot_sells_the_seed_item_from_a_pack_of_its_own() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let goron = slots.iter().find(|s| s.shop == "Goron Shop").unwrap();
        // Every first slot sells the plain item: one left out would sell its
        // own goods, which may have steps.
        let drops: HashMap<_, _> = (slots.iter().filter(|s| s.number == 1))
            .map(|s| (s.hash(), Dropped::from(item::HOOKSHOT)))
            .collect();
        let dir = scratch::dir("zootr-shops");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::One),
            seed: 7,
            keys: DungeonKeys::Anywhere,
            key_rings: KeyRings::On,
            ..NewGame::default()
        };
        let gd = GameData::load(&romfs).unwrap();
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
        let stepped = shelves.exps.iter().any(|(n, _)| n.starts_with("ZootrStep"));
        assert!(!stepped, "a plain item has no steps");
        let (fields, cursors) = write(
            &romfs,
            &mut builder,
            &mut tables,
            &shelves,
            &Items::new(&new_game, &[]),
        )
        .unwrap();
        tables.write(&mut builder).unwrap();
        builder.finish().unwrap();

        let name = goron.actor();
        let placed = |s: &Slot| (s.number == 1) as usize * s.placements.len();
        let placed: usize = slots.iter().map(placed).sum();
        assert!(fields.contains(&format!("{}.Gyaml={name}", goron.hash())));
        // The Hookshot rises so its lowest point meets its plank.
        let raised = format!("{}.Translate.1+=", goron.hash());
        let rise: f32 = (fields.iter())
            .find_map(|f| f.strip_prefix(&raised))
            .unwrap()
            .parse()
            .unwrap();
        let fit = crate::standins::fit(
            &tables,
            &ActorPack::load(&romfs, &goron.goods).unwrap(),
            &ActorPack::load(&romfs, item::HOOKSHOT).unwrap(),
            goron.rotate.unwrap_or_default(),
            gaps(&romfs, &tables, &slots)
                .unwrap()
                .get(&goron.hash())
                .copied(),
            heights::plank(goron.hash()),
        )
        .unwrap();
        assert_eq!(rise, fit.rise);
        // Its cursor entry stands where it does, risen, and moves the
        // cursor onto its middle, straight down: the shelf's spin is
        // about up.
        assert_eq!(cursors.len(), shelves.stands.len());
        let [x, y, z] = goron.pos;
        let entry = cursors::entry([x, y, z], rise, fit.middle);
        assert!(cursors.contains(&entry), "{entry:?} in {cursors:?}");
        let lift = (cursors::LIFT * 1000.0) as i16;
        let [bx, by, bz] = entry.by;
        assert!((bx, bz) == (0, 0) && by != -lift, "{:?}", entry.by);
        let placing = |f: &&String| ["+=", ".Rotate.", ".Scale."].iter().any(|p| f.contains(p));
        assert_eq!(fields.len() - fields.iter().filter(placing).count(), placed);
        // One Hookshot: no sign names a count, so no sign is renamed. Each
        // stands gated off, which `steps.rs` reads.
        assert!(!goron.signs.is_empty());
        let named: Vec<_> = (slots.iter())
            .flat_map(|s| s.signs.values())
            .map(|sign| format!("{sign}.{GYAML}="))
            .filter(|f| (fields.iter()).any(|field| field.starts_with(f)))
            .collect();
        assert!(named.is_empty(), "{named:?}");

        let rel = ounce_romfs::pack_file(&name);
        let data = crate::game::read_built(&romfs, &dir, &rel);
        let sarc = Sarc::new(data).unwrap();
        let param = |path: &str| -> BymlMap {
            let pack_file = pack_path(path);
            let data = sarc
                .get_data(&pack_file)
                .unwrap_or_else(|| panic!("no {pack_file}"));
            Byml::from_binary(data).unwrap().as_map().unwrap().clone()
        };
        let actor = param(&actor_path(&name));
        let refs = |key: &str| component(&actor, key).unwrap();
        assert_eq!(
            refs(MODEL),
            format!(
                "?{}",
                crate::actors::param_path(
                    "Component",
                    field::MODEL_INFO,
                    "engine__component",
                    item::HOOKSHOT
                )
            )
        );
        assert_eq!(refs(RESPAWN), NO_RESPAWN);
        param(&refs(MODEL));
        // It spins when selected, in the pose the game gives it.
        let animations = param(&refs(ANIMATION));
        let archives: Vec<String> = animations[field::ANIMATION_RESOURCES.get()]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                a.as_map().unwrap()[field::MODEL_PROJECT_NAME.get()]
                    .as_string()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(
            archives,
            [
                field::ITEM_COMMON_ANIMATION.to_string(),
                crate::actors::own_pose(item::HOOKSHOT)
            ]
        );
        let pouch = param(&refs(POUCH));
        assert_eq!(
            pouch
                .get(POUCH_ACTOR.get())
                .unwrap()
                .as_string()
                .unwrap()
                .as_str(),
            ounce_romfs::actor_ref(item::HOOKSHOT)
        );
        let table = param(&refs(TABLE));
        let parent = table.get(PARENT).unwrap().as_string().unwrap();
        assert_eq!(
            parent.as_str(),
            format!(
                "Work/{}/{}/{}.engine__actor__GameParameterTable.gyml",
                field::GAME_PARAMETER,
                field::GAME_PARAMETER_TABLE,
                item::HOOKSHOT
            )
        );
        let parts: Vec<&str> = table[COMPONENTS]
            .as_map()
            .unwrap()
            .keys()
            .map(|k| k.as_str())
            .collect();
        assert_eq!(parts.len(), 2, "flat: {parts:?}");
        assert!(
            parts
                .iter()
                .all(|p| [PRICE, PUT_IN_POUCH].iter().any(|n| p == n)),
            "{parts:?}"
        );
        param(parent);
        let price_param = param(&component(&table, PRICE).unwrap());
        assert_eq!(
            price_param.get(BUYING.get()),
            Some(&Byml::I32(
                new_game
                    .asking(new_game.prices.shops)
                    .of(goron.hash(), goron.vanilla)
            ))
        );
        assert!(component(&table, PUT_IN_POUCH).is_some());

        let restbl = ounce_formats::Restbl::parse(
            &romfs
                .dicts()
                .decompress(
                    &romfs.restbl_rel().unwrap(),
                    &std::fs::read(dir.join("romfs").join(romfs.restbl_rel().unwrap())).unwrap(),
                )
                .unwrap(),
        )
        .unwrap();
        assert!(restbl.get(&rel).is_some());
        assert!(restbl.get(&pack_path(&refs(POUCH))).is_some());

        for table in [ACTOR_INFO, GAME_ACTOR_INFO, POUCH_ACTOR_INFO] {
            let doc = BymlDoc::parse(&crate::game::read_built(&romfs, &dir, table)).unwrap();
            let ids: Vec<&str> = doc.root.as_array().unwrap().iter().map(row_id).collect();
            assert!(ids.windows(2).all(|w| w[0] < w[1]), "{table} out of order");
            assert_eq!(
                ids.iter().filter(|i| i.starts_with(NEW)).count(),
                8,
                "{table}"
            );
        }
    }

    #[test]
    fn a_counted_sale_renames_its_sign_to_the_count() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let slot = slots.iter().find(|s| !s.signs.is_empty()).unwrap();
        let &sign = slot.signs.values().next().unwrap();
        let drops = HashMap::from([(slot.hash(), Dropped::from(item::T_BOX_RUPEE_RED))]);
        let dir = scratch::dir("zootr-signs");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let gd = GameData::load(&romfs).unwrap();
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Eight),
            seed: 7,
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
        let (fields, _) = write(
            &romfs,
            &mut builder,
            &mut tables,
            &shelves,
            &Items::new(&new_game, &[]),
        )
        .unwrap();
        builder.finish().unwrap();
        let prefix = format!("{sign}.{GYAML}=");
        let named: Vec<&str> = (fields.iter())
            .map(String::as_str)
            .filter(|f| f.starts_with(&prefix))
            .collect();
        assert_eq!(named, [format!("{prefix}{}20", signs::COUNTED).as_str()]);
    }

    #[test]
    fn a_stand_in_drops_the_effect_of_the_goods_it_replaces() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let burns = |tables: &Tables, actor: &str| {
            let row = row(&tables.actor, actor).unwrap();
            row.contains_key(field::E_LINK_USER_NAME.get())
        };
        let slot = slots.iter().find(|s| burns(&tables, &s.goods)).unwrap();
        let dir = scratch::dir("zootr-shelf-effects");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let sale = StandIn {
            name: "Shop_Rando_00",
            template: ActorPack::load(&romfs, &slot.goods).unwrap(),
            item: ActorPack::load(&romfs, item::HOOKSHOT).unwrap(),
            glint: None,
            price: Some(1),
            stand: Stand::Body,
            display: false,
        };
        assert!(component(&sale.template.param().unwrap(), field::E_LINK_REF).is_some());
        sale.build(&mut builder, &mut tables).unwrap();
        builder.finish().unwrap();
        assert!(!burns(&tables, sale.name));
        let rel = ounce_romfs::pack_file(sale.name);
        let sarc = Sarc::new(crate::game::read_built(&romfs, &dir, &rel)).unwrap();
        let actor = sarc.get_data(&actor_path(sale.name)).unwrap();
        let actor = Byml::from_binary(actor).unwrap();
        assert!(component(actor.as_map().unwrap(), field::E_LINK_REF).is_none());
    }
}
