//! Magic Beans: with Beans shuffled, the bean seller's first sale is a
//! check and the pool's bean is a pack of ten. With either value, his
//! stock counts the beans Link starts with. Plant Beans plants every soft
//! soil once Link has a bean.

use anyhow::{Result, ensure};
use ounce_formats::{Byml, BymlMap, murmur3};

use crate::copies::{POUCH_TEXT, TEXT_PARTS};
use crate::gamedata;
use crate::known::{field, flag, item};
use crate::rsdb;
use crate::settings::{Beans, MAGIC_BEANS};
use crate::standins::Tables;
use crate::starting::Start;
use crate::text::{Copies, CopyLine, Piece, Says};

/// The beans in the pack, and all the seller has: his count of beans
/// sold ([`flag::GET_MAGIC_BEANS`]) reads sold out here.
pub const PACK: i32 = 10;

/// The pack's get line, which names the ten. The bean's name already
/// says "Magic Beans".
const GOT: &str = "You got ten magic beans!";

/// With Beans shuffled, the bean's pouch row gives the pack's ten. A bean
/// is in the pool only then, and the seller's check is its one sale, so
/// nothing else hands one over. Before the stand-ins, so one holding the
/// bean copies the row.
pub fn write(tables: &mut Tables, beans: Beans) -> Result<()> {
    if beans == Beans::Vanilla {
        return Ok(());
    }
    let rows = tables.edit_pouch(|row| {
        let bean = is_bean(row);
        if bean {
            row.insert(field::BUNDLE_ACTOR_NUM.get().into(), Byml::I32(PACK));
        }
        bean
    })?;
    ensure!(rows == 1, "{rows} pouch rows are the Magic Bean's, not one");
    Ok(())
}

/// Whether pouch row `row` is the Magic Bean's.
fn is_bean(row: &BymlMap) -> bool {
    (row.get(rsdb::ROW_ID))
        .and_then(|v| v.as_string().ok())
        .is_some_and(|id| id.as_str() == item::MAGIC_BEAN.get())
}

/// The pack's get line, with Beans shuffled.
pub fn captions(beans: Beans) -> Copies<'static> {
    let label = format!("{}{}", item::MAGIC_BEAN, TEXT_PARTS[1]);
    let new = (beans == Beans::Shuffled).then(|| CopyLine {
        sources: vec![label.clone()],
        label,
        says: Says::Tagged(&[Piece::Words(GOT)]),
    });
    Copies {
        file: POUCH_TEXT,
        new: new.into_iter().collect(),
    }
}

/// The seller's count of beans sold starts at the beans Link starts with,
/// so he has that many fewer. With Beans shuffled it starts at none
/// whatever Link holds: his check is his first sale. With `plant`, starting
/// beans plant Zora River's soil too, which only changes his lines.
pub fn defaults(beans: Beans, plant: bool, start: &Start) -> Vec<String> {
    let held = start.0.get(MAGIC_BEANS).copied().unwrap_or(0);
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
    let planted = murmur3(flag::IS_PLANTED_MAGIC_BEAN_SMALL_FARM.get().as_bytes());
    let soils = gamedata::point_members(root, planted, got_a_bean())?;
    ensure!(soils == SOILS, "{soils} soils, not {SOILS}");
    Ok(())
}

/// The bean's `IsGet` entry.
fn got_a_bean() -> u32 {
    murmur3(format!("{}.{}", gamedata::IS_GET, item::MAGIC_BEAN).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(beans: i32) -> Start {
        Start([(MAGIC_BEANS.to_owned(), beans)].into())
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
        assert_eq!(defaults(Beans::Shuffled, true, &start(1)), std::slice::from_ref(&river));
        assert!(defaults(Beans::Vanilla, true, &start(2)).contains(&river));
        assert!(defaults(Beans::Shuffled, true, &start(0)).is_empty());
    }

    #[test]
    fn planting_points_every_soil_at_the_bean() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = ounce_formats::BymlDoc::parse(&romfs.read(gamedata::PATH).unwrap()).unwrap();
        plant(&mut doc.root).unwrap();
        let after = gamedata::GameData::parse(&doc.to_binary()).unwrap();
        let planted = murmur3(flag::IS_PLANTED_MAGIC_BEAN_SMALL_FARM.get().as_bytes());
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
    fn the_pack_gives_ten() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        write(&mut tables, Beans::Vanilla).unwrap();
        write(&mut tables, Beans::Shuffled).unwrap();
        let mut counts = vec![];
        tables
            .edit_pouch(|row| {
                if is_bean(row) {
                    counts.push(row.get(field::BUNDLE_ACTOR_NUM.get()).cloned());
                }
                false
            })
            .unwrap();
        assert_eq!(counts, [Some(Byml::I32(PACK))]);
    }
}
