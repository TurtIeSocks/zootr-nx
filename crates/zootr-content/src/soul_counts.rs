//! The count each soul's ammo counter shows: how many of its kind Link holds
//! out of those the seed shuffles. The people's, the enemies' and the bosses'
//! (Ganon's among them) count apart ([`Kind`]).

use anyhow::Result;
use zootr_hook::souls::{Kind, Soul};

use crate::actors::Tables;
use crate::gamedata::got_key;
use crate::known::ItemName;
use crate::saved::Saved;
use crate::settings::NewGame;
use crate::{living, npcs, souls};

/// The souls `new_game` shuffles, each with its kind.
fn counted(new_game: &NewGame) -> impl Iterator<Item = (&'static ItemName, Kind)> + use<'_> {
    let living = living::waiting(new_game).map(|s| {
        let kind = match npcs::SETTINGS.contains(&s.setting) {
            true => Kind::Npc,
            false => Kind::Enemy,
        };
        (s.actor, kind)
    });
    souls::pooled(new_game)
        .map(|soul| (soul, Kind::Boss))
        .chain(living)
}

/// Each soul counts to all the seed shuffles of its kind. For after the
/// souls' rows are written, and before a stand-in copies one.
pub fn write(tables: &mut Tables, new_game: &NewGame) -> Result<()> {
    counted(new_game).try_for_each(|(soul, kind)| {
        let total = counted(new_game).filter(|(_, k)| *k == kind).count();
        tables.count_to(soul, total as i32)
    })
}

/// The GameData UInt64s the hook counts them by, by hash.
pub fn entries(new_game: &NewGame) -> Vec<(u32, u64)> {
    (0..)
        .zip(counted(new_game))
        .map(|(i, (soul, kind))| {
            let has = Saved::at(got_key(soul));
            (Soul::key(i).id(), Soul::new(soul, has, kind).word())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use zootr_hook::souls::held;

    use super::*;
    use crate::keys::SMALL;
    use crate::known::field;
    use crate::known::ours::name;
    use crate::settings::{Setting, Settings};

    fn game(on: &[Setting]) -> NewGame {
        let settings: Settings = (on.iter()).map(|&id| (id, true.into())).collect();
        NewGame::from_settings(&settings).unwrap()
    }

    /// How many of `soul`'s kind the hook counts with `has` found.
    fn count(new_game: &NewGame, soul: &ItemName, has: &[&ItemName]) -> Option<i32> {
        let listed = entries(new_game);
        let read = listed.iter().map(|(_, word)| Soul::from_word(*word));
        let has: Vec<u32> = has.iter().map(got_key).collect();
        held(read, soul.as_bytes(), |flag| has.contains(&flag.id()))
    }

    #[test]
    fn a_soul_counts_the_shuffled_ones_of_its_kind() {
        needs_names!();
        let has = [
            name::SOUL_GOHMA,
            name::SOUL_GANON,
            name::SOUL_NABOORU,
            name::SOUL_KEESE,
        ];
        let bosses = game(&[Setting::ShuffleBossSouls, Setting::EnemySoulsSmall]);
        assert_eq!(count(&bosses, name::SOUL_GOHMA, &has), Some(1));
        assert_eq!(count(&bosses, name::SOUL_GUAY, &has), Some(1));
        assert_eq!(count(&bosses, name::SOUL_NABOORU, &has), None);
        let ganon = game(&[Setting::ShuffleBossSouls, Setting::ShuffleGanonsSoul]);
        assert_eq!(count(&ganon, name::SOUL_GOHMA, &has), Some(2));
        assert!(entries(&game(&[])).is_empty());
    }

    #[test]
    fn a_soul_counts_to_all_the_seed_shuffles_of_its_kind() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let every: Vec<Setting> = (living::settings())
            .chain([Setting::ShuffleBossSouls, Setting::ShuffleGanonsSoul])
            .collect();
        for (on, totals) in [
            (&every[..], [9, 64, 46]),
            (&[Setting::ShuffleGanonsSoul][..], [1, 0, 0]),
            (&[Setting::EnemySoulsSmall][..], [0, 0, 22]),
        ] {
            let new_game = game(on);
            let mut tables = Tables::load(&romfs).unwrap();
            for (soul, _) in counted(&new_game) {
                tables.copy_pouch(soul, SMALL).unwrap();
            }
            write(&mut tables, &new_game).unwrap();
            let [boss, npc, enemy] = totals;
            for (soul, kind) in counted(&new_game) {
                let total = match kind {
                    Kind::Boss => boss,
                    Kind::Npc => npc,
                    Kind::Enemy => enemy,
                };
                let row = crate::rsdb::row(&tables.pouch, soul).unwrap();
                let cap = row.get(field::FIXED_MAX_NUM.get()).unwrap();
                assert_eq!(cap.as_i32().unwrap(), total, "{soul}");
            }
            assert_eq!(counted(&new_game).count() as i32, boss + npc + enemy);
        }
    }
}
