//! The count the ammo counter shows for a soul or a building's key: how many
//! of its kind Link holds out of those the seed shuffles. The people's
//! souls, the enemies', the bosses' (Ganon's among them) and the dogs' count
//! apart, and so do the keys ([`Kind`]).

use anyhow::Result;
use zootr_hook::counted::{Counted, Kind};

use crate::actors::Tables;
use crate::gamedata::got_key;
use crate::known::ItemName;
use crate::saved::Saved;
use crate::settings::{NewGame, Setting};
use crate::{door_keys, living, npcs, souls};

/// The items `new_game` shuffles that count by kind, each with its own.
fn counted(new_game: &NewGame) -> impl Iterator<Item = (&'static ItemName, Kind)> + use<'_> {
    let living = living::waiting(new_game).map(|s| {
        let kind = match s.setting {
            Setting::DogSouls => Kind::Dog,
            id if npcs::SETTINGS.contains(&id) => Kind::Npc,
            _ => Kind::Enemy,
        };
        (s.actor, kind)
    });
    souls::pooled(new_game)
        .map(|soul| (soul, Kind::Boss))
        .chain(living)
        .chain(door_keys::pooled(new_game).map(|key| (key, Kind::Key)))
}

/// Each item counts to all the seed shuffles of its kind. For after the
/// items' rows are written, and before a stand-in copies one.
pub fn write(tables: &mut Tables, new_game: &NewGame) -> Result<()> {
    counted(new_game).try_for_each(|(item, kind)| {
        let total = counted(new_game).filter(|(_, k)| *k == kind).count();
        tables.count_to(item, total as i32)
    })
}

/// The GameData UInt64s the hook counts them by, by hash.
pub fn entries(new_game: &NewGame) -> Vec<(u32, u64)> {
    (0..)
        .zip(counted(new_game))
        .map(|(i, (item, kind))| {
            let has = Saved::at(got_key(item));
            let counted = Counted::new(item, has, kind);
            (Counted::key(i).id(), counted.word())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use zootr_hook::counted::held;

    use super::*;
    use crate::buildings;
    use crate::keys::SMALL;
    use crate::known::field;
    use crate::known::ours::name;
    use crate::settings::Settings;

    fn game(on: &[Setting]) -> NewGame {
        let settings: Settings = (on.iter()).map(|&id| (id, true.into())).collect();
        NewGame::from_settings(&settings).unwrap()
    }

    /// How many of `item`'s kind the hook counts with `has` found.
    fn count(new_game: &NewGame, item: &ItemName, has: &[&ItemName]) -> Option<i32> {
        let listed = entries(new_game);
        let read = listed.iter().map(|(_, word)| Counted::from_word(*word));
        let has: Vec<u32> = has.iter().map(got_key).collect();
        held(read, item.as_bytes(), |flag| has.contains(&flag.id()))
    }

    #[test]
    fn an_item_counts_the_shuffled_ones_of_its_kind() {
        needs_names!();
        let has = [
            name::SOUL_GOHMA,
            name::SOUL_GANON,
            name::SOUL_NABOORU,
            name::SOUL_KEESE,
            name::KEY_STABLES,
            name::KEY_MIDOS_HOUSE,
        ];
        let bosses = game(&[Setting::ShuffleBossSouls, Setting::EnemySoulsSmall]);
        assert_eq!(count(&bosses, name::SOUL_GOHMA, &has), Some(1));
        assert_eq!(count(&bosses, name::SOUL_GUAY, &has), Some(1));
        assert_eq!(count(&bosses, name::SOUL_NABOORU, &has), None);
        let ganon = game(&[Setting::ShuffleBossSouls, Setting::ShuffleGanonsSoul]);
        assert_eq!(count(&ganon, name::SOUL_GOHMA, &has), Some(2));
        let doors = game(&[Setting::LockOverworldDoors, Setting::ShuffleBossSouls]);
        assert_eq!(count(&doors, name::KEY_WINDMILL, &has), Some(2));
        assert_eq!(count(&doors, name::SOUL_GOHMA, &has), Some(1));
        assert_eq!(count(&bosses, name::KEY_WINDMILL, &has), None);
        assert!(entries(&game(&[])).is_empty());
    }

    #[test]
    fn an_item_counts_to_all_the_seed_shuffles_of_its_kind() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let every: Vec<Setting> = (living::settings())
            .chain([Setting::ShuffleBossSouls, Setting::ShuffleGanonsSoul])
            .chain([Setting::LockOverworldDoors])
            .collect();
        for (on, totals) in [
            (&every[..], [9, 108, 46, buildings::COUNT as i32, 12]),
            (&[Setting::ShuffleGanonsSoul][..], [1, 0, 0, 0, 0]),
            (&[Setting::EnemySoulsSmall][..], [0, 0, 22, 0, 0]),
            (&[Setting::DogSouls][..], [0, 0, 0, 0, 12]),
        ] {
            let new_game = game(on);
            let mut tables = Tables::load(&romfs).unwrap();
            for (item, _) in counted(&new_game) {
                tables.copy_pouch(item, SMALL).unwrap();
            }
            write(&mut tables, &new_game).unwrap();
            let [boss, npc, enemy, key, dog] = totals;
            for (item, kind) in counted(&new_game) {
                let total = match kind {
                    Kind::Boss => boss,
                    Kind::Npc => npc,
                    Kind::Enemy => enemy,
                    Kind::Key => key,
                    Kind::Dog => dog,
                };
                let row = crate::rsdb::row(&tables.pouch, item).unwrap();
                let cap = row.get(field::FIXED_MAX_NUM.get()).unwrap();
                assert_eq!(cap.as_i32().unwrap(), total, "{item}");
            }
            assert_eq!(
                counted(&new_game).count() as i32,
                boss + npc + enemy + key + dog
            );
        }
    }
}
