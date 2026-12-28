//! Magic Beans: with Beans shuffled, the bean seller's first sale is a
//! check and the pool's bean is a pack of ten. With either value, his
//! stock counts the beans Link starts with. Plant Beans plants every soft
//! soil once Link has a bean.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Fields, murmur3};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{
    self, CopyFile, Tables, actor_path, clone_pack, pouch_actor, raw, write_clone,
};
use crate::copies::TEXT_PARTS;
use crate::gamedata::got_key;
use crate::gamedata::{self, GameData};
use crate::known::{ItemName, field, flag, item, ours};
use crate::made::Made;
use crate::rsdb;
use crate::settings::Beans;
use crate::starting::Start;
use crate::text::{Copies, CopyLine, Piece, Says};
use crate::vocab::Item;

/// The beans in the pack, and all the seller has: his count of beans
/// sold ([`flag::GET_MAGIC_BEANS`]) reads sold out here.
pub const PACK: i32 = 10;

/// The pack's get line, which names the ten. The bean's name already
/// says "Magic Beans".
const GOT: &str = "You got ten magic beans!";

/// The pack: the bean's pack and rows under a name of its own, its pouch
/// row a bundle of ten beans as the sticks' bundle is of sticks. A count
/// on the bean's own row is ignored, and pointing it at itself crashed the
/// game. The pool keeps the bean: a placed bean drops the pack, and a bean
/// from Archipelago gives it.
pub const PACK_ACTOR: &ItemName = ours::name::MAGIC_BEANS;

/// The vanilla bundle whose pouch row the pack's copies.
const BUNDLE: &ItemName = item::DEKU_STICK_BUNDLE_SMALL;

/// The actor a placed or received `item` is given as: the pack for the
/// bean.
pub fn given(item: &ItemName) -> &ItemName {
    match item == item::MAGIC_BEAN {
        true => PACK_ACTOR,
        false => item,
    }
}

/// The item the deal places for `given`: the bean for its pack.
/// [`given()`] undone.
pub fn dealt(given: &ItemName) -> &ItemName {
    match given == PACK_ACTOR {
        true => item::MAGIC_BEAN,
        false => given,
    }
}

/// Whether the seed writes the pack: with Beans shuffled, where a bean
/// can come from Archipelago, or when a drop is the pack.
fn made(beans: Beans, items: &[ItemName]) -> bool {
    beans == Beans::Shuffled || items.contains(PACK_ACTOR)
}

/// The pack's pack, if `item` is it, built as [`write()`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    if item != PACK_ACTOR {
        return Ok(None);
    }
    let (template, files) = files(romfs)?;
    clone_pack(&template, PACK_ACTOR, files).map(Some)
}

/// The bean's pack and its ActorParam, renamed the pack's.
fn files(romfs: &Romfs) -> Result<(ActorPack, [CopyFile; 1])> {
    let template = ActorPack::load(romfs, item::MAGIC_BEAN.get())?;
    let like = actor_path(&template.name);
    let param = BymlDoc::parse(&raw(&template, &like)?)?;
    let file = CopyFile {
        path: actor_path(PACK_ACTOR),
        doc: param,
        like,
    };
    Ok((template, [file]))
}

/// Writes the pack, and its rows: the bean's, but a bundle's pouch row.
/// Before the stand-ins, so one holding the pack copies its rows.
fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let (template, files) = files(romfs)?;
    write_clone(builder, &template, PACK_ACTOR, files)?;
    tables.copy(PACK_ACTOR, &template.name)?;
    tables.copy_pouch(PACK_ACTOR, BUNDLE)?;
    let (bean, guide) = (item::MAGIC_BEAN.get(), field::ACTION_GUIDE_TYPE.get());
    let guided = (actors::row(&tables.pouch, bean)?.get(guide))
        .context("the bean has no action guide")?
        .clone();
    let rows = tables.edit_pouch(|row| {
        let pack = row.text(rsdb::ROW_ID) == Some(PACK_ACTOR.get());
        if pack {
            row.insert(field::BUNDLE_ACTOR.get().into(), pouch_actor(bean));
            row.insert(field::BUNDLE_ACTOR_NUM.get().into(), Byml::I32(PACK));
            row.insert(guide.into(), guided.clone());
        }
        pack
    })?;
    ensure!(rows == 1, "{rows} pouch rows are the pack's, not one");
    Ok(())
}

/// The pack's `IsGet`, as the bean's.
fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::join_structs(root, item::MAGIC_BEAN, &[*PACK_ACTOR])
}

/// The pack's get line, with Beans shuffled.
fn captions(beans: Beans) -> Copies<'static> {
    let label = format!("{}{}", item::MAGIC_BEAN, TEXT_PARTS[1]);
    let new = (beans == Beans::Shuffled).then(|| CopyLine {
        sources: vec![label.clone()],
        label,
        says: Says::Tagged(&[Piece::Words(GOT)]),
    });
    Copies::of_items(new)
}

/// The seller's count of beans sold starts at the beans Link starts with,
/// so he has that many fewer. With Beans shuffled it starts at none
/// whatever Link holds: his check is his first sale. With `plant`, starting
/// beans plant Zora River's soil too, which only changes his lines.
pub fn defaults(beans: Beans, plant: bool, start: &Start) -> Vec<String> {
    let held = start.count(Item::MagicBeans);
    let sold = (beans == Beans::Vanilla && held > 0)
        .then(|| format!("{}={}", flag::GET_MAGIC_BEANS, held.min(PACK)));
    let river =
        (plant && held > 0).then(|| format!("{}=true", flag::GIMMICK_MAGIC_BEAN_SOIL_ZORA_RIVER));
    sold.into_iter().chain(river).collect()
}

/// The soft soils, each a member of the Struct saving whether it's planted.
pub const SOILS: usize = 11;

/// Every soil reads as planted once Link has ever held a bean: each of the
/// planted Struct's members points at the bean's `IsGet`, which the pack's
/// get and starting beans set. Seed data, the same patch for every seed.
pub fn plant(root: &mut Byml) -> Result<()> {
    let planted = murmur3(flag::IS_PLANTED_MAGIC_BEAN_SMALL_FARM);
    let soils = gamedata::point_members(root, planted, got_a_bean())?;
    ensure!(soils == SOILS, "{soils} soils, not {SOILS}");
    Ok(())
}

/// The save value that says `soil` is planted: its member of the planted
/// Struct, named by the soil's placement hash written out. With `plant`
/// it's the bean's `IsGet`, where [`plant`] points every member, which
/// `gd`, the game as it ships, doesn't show.
pub fn planted(gd: &GameData, soil: u64, plant: bool) -> Result<u32> {
    if plant {
        return Ok(got_a_bean());
    }
    let all = murmur3(flag::IS_PLANTED_MAGIC_BEAN_SMALL_FARM);
    let member = murmur3(soil.to_string());
    (gd.members(all)?.into_iter())
        .find_map(|(m, v)| (m == member).then_some(v))
        .with_context(|| format!("soil {soil} has no planted Bool"))
}

/// The bean's `IsGet` entry.
fn got_a_bean() -> u32 {
    got_key(item::MAGIC_BEAN.get())
}

/// The pack of beans, where a check can give it.
pub static OURS: Made = Made {
    items: || vec![*PACK_ACTOR],
    in_seed: |new_game, items| {
        let on = made(new_game.beans, items);
        on.then_some(*PACK_ACTOR).into_iter().collect()
    },
    pack: |romfs, item, _| copy_pack(romfs, item),
    write: |romfs, builder, tables, _| write(romfs, builder, tables),
    game_data: Some(|root, _| game_data(root)),
    captions: Some(|new_game, _| captions(new_game.beans)),
    icon: None,
    models: None,
    looks: &[],
};

#[cfg(test)]
mod tests {
    use super::*;

    fn start(beans: i32) -> Start {
        let mut start = Start::default();
        start.add(Item::MagicBeans, beans).unwrap();
        start
    }

    #[test]
    fn the_seller_counts_starting_beans_only_while_vanilla() {
        let count = |n| format!("{}={n}", flag::GET_MAGIC_BEANS);
        assert_eq!(defaults(Beans::Vanilla, false, &start(3)), [count(3)]);
        assert_eq!(defaults(Beans::Vanilla, false, &start(10)), [count(10)]);
        assert!(defaults(Beans::Vanilla, false, &start(0)).is_empty());
        assert!(defaults(Beans::Shuffled, false, &start(3)).is_empty());
    }

    #[test]
    fn starting_beans_planted_plant_zora_river_too() {
        let river = format!("{}=true", flag::GIMMICK_MAGIC_BEAN_SOIL_ZORA_RIVER);
        assert_eq!(
            defaults(Beans::Shuffled, true, &start(1)),
            std::slice::from_ref(&river)
        );
        assert!(defaults(Beans::Vanilla, true, &start(2)).contains(&river));
        assert!(defaults(Beans::Shuffled, true, &start(0)).is_empty());
    }

    #[test]
    fn planting_points_every_soil_at_the_bean() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let after = gamedata::GameData::edited(&romfs, plant).unwrap();
        let planted = murmur3(flag::IS_PLANTED_MAGIC_BEAN_SMALL_FARM);
        let members = after.members(planted).unwrap();
        assert_eq!(members.len(), SOILS);
        assert!(
            members.iter().all(|&(_, at)| at == got_a_bean()),
            "{members:x?}"
        );
        assert!(
            after.entry(got_a_bean()).is_some(),
            "the bean's IsGet is an entry"
        );
    }

    #[test]
    fn only_shuffled_beans_name_the_ten() {
        assert!(captions(Beans::Vanilla).new.is_empty());
        let [line] = &captions(Beans::Shuffled).new[..] else {
            panic!("one line");
        };
        assert!(line.label.ends_with(TEXT_PARTS[1]), "{}", line.label);
        assert_eq!(line.sources, std::slice::from_ref(&line.label));
    }

    #[test]
    fn the_pack_bundles_ten_beans_and_leaves_the_bean_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-beans");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables).unwrap();
        let (count, actor) = (field::BUNDLE_ACTOR_NUM.get(), field::BUNDLE_ACTOR.get());
        let bean = item::MAGIC_BEAN.get();
        let mut rows = vec![];
        tables
            .edit_pouch(|row| {
                if let Some(id) = row
                    .text(rsdb::ROW_ID)
                    .filter(|&id| id == bean || id == PACK_ACTOR.get())
                {
                    rows.push((
                        id.to_owned(),
                        row.get(count).cloned(),
                        row.get(actor).cloned(),
                    ));
                }
                false
            })
            .unwrap();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(rows[0], (bean.into(), Some(Byml::I32(1)), None));
        let pack = (
            PACK_ACTOR.to_string(),
            Some(Byml::I32(PACK)),
            Some(pouch_actor(bean)),
        );
        assert_eq!(rows[1], pack);
        assert!(copy_pack(&romfs, PACK_ACTOR).unwrap().is_some());
        assert!(copy_pack(&romfs, item::HOOKSHOT).unwrap().is_none());
    }

    /// A pack with no action guide was written with no error.
    #[test]
    fn a_bean_without_its_guide_is_refused() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-beans-guide");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let bean = item::MAGIC_BEAN.get();
        tables
            .edit_pouch(|row| {
                let found = row.text(rsdb::ROW_ID) == Some(bean);
                if found {
                    row.remove(field::ACTION_GUIDE_TYPE.get());
                }
                found
            })
            .unwrap();
        assert!(write(&romfs, &mut builder, &mut tables).is_err());
    }

    #[test]
    fn a_bean_is_given_as_the_pack_and_written_when_it_can_come() {
        assert_eq!(given(item::MAGIC_BEAN), PACK_ACTOR);
        assert_eq!(given(item::BOMB), item::BOMB);
        assert!(made(Beans::Shuffled, &[]));
        assert!(made(Beans::Vanilla, &[*PACK_ACTOR]));
        assert!(!made(Beans::Vanilla, &[*item::BOMB]));
    }
}
