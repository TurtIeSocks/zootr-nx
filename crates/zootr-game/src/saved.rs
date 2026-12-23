//! The saved data's entries our code goes by id for, each with its type:
//! the hook's list ([`zootr_hook::saved`]), held here to the dump.

pub use zootr_hook::saved::*;

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use ounce_formats::murmur3;

    use super::*;
    use crate::gamedata::GameData;
    use crate::known::flag;
    use crate::known::guard::{each_line, files};

    fn gamedata() -> Option<GameData> {
        Some(GameData::load(&crate::game::dev_dump()?).unwrap())
    }

    #[test]
    fn a_saved_id_is_an_entry_of_its_type() {
        let Some(gd) = gamedata() else {
            return;
        };
        let wrong: Vec<_> = (GAMES.iter())
            .map(|row| (row, gd.kind(row.id)))
            .filter(|(row, kind)| *kind != Some(row.kind))
            .collect();
        assert!(wrong.is_empty(), "what the dump says of each: {wrong:#?}");
    }

    /// What a flow or a map names is in `known::flag`, what we read by its id
    /// here, and these are both.
    #[test]
    fn a_flag_with_an_id_here_is_the_same_entry() {
        needs_names!();
        for (name, id) in [
            (
                flag::GORON_LARGE_POT_IS_GET_HEART_PIECE,
                POT_PRIZE_TAKEN.id(),
            ),
            (flag::FIRE_TEMPLE_DROP_PILLAR_03, FIRE_TEMPLE_PILLAR.id()),
            (
                flag::INSIDE_THE_DEKU_TREE_ROOM_A_CLEARED,
                DEKU_TREE_ROOM_A_CLEARED.id(),
            ),
            (
                flag::PLAYER_STATUS_ANOTHER_ERA_EQUIP_SHIELD,
                OTHER_SHIELD.id(),
            ),
            (
                flag::PLAYER_STATUS_ANOTHER_ERA_EQUIP_WEAPON,
                OTHER_SWORD.id(),
            ),
            (flag::PLAYER_STATUS_CURRENT_RUPEE, RUPEES.id()),
            (flag::PLAYER_STATUS_EQUIP_SHIELD, SHIELD.id()),
            (flag::PLAYER_STATUS_EQUIP_WEAPON, SWORD.id()),
            (flag::PLAYER_STATUS_MP_MAX, MAX_MAGIC.id()),
            (flag::SEQUENCE_CURRENT_BANC, MAP.id()),
            (flag::SEQUENCE_IS_CHILDHOOD, CHILDHOOD.id()),
            (flag::SEQUENCE_IS_LOADING_BANC, LOADING.id()),
            (
                flag::WATER_TEMPLE_ROOM00_WATER_LEVEL,
                WATER_TEMPLE_LEVEL.id(),
            ),
        ] {
            assert_eq!(murmur3(name), id, "{name}");
        }
    }

    #[test]
    fn our_entries_are_not_the_games() {
        let Some(gd) = gamedata() else {
            return;
        };
        for (row, name) in OURS {
            assert_eq!(gd.kind(row.id), None, "{name}");
        }
    }

    #[test]
    fn the_hook_hashes_a_name_as_we_do() {
        for (row, name) in OURS {
            assert_eq!(row.id, murmur3(name), "{name}");
        }
    }

    /// The ids `line` writes: a number (`0x`, its digits in any groups) or
    /// text (`#` and eight digits).
    fn ids_in(line: &str) -> Vec<u32> {
        let after = |mark: &str| {
            (line.split(mark).skip(1))
                .map(|rest| {
                    let digit = |c: &char| c.is_ascii_hexdigit() || *c == '_';
                    let digits = rest.chars().take_while(digit).filter(|c| *c != '_');
                    digits.collect::<String>()
                })
                .filter_map(|digits| u32::from_str_radix(&digits, 16).ok())
                .collect::<Vec<_>>()
        };
        [after("0x"), after("#")].concat()
    }

    #[test]
    fn an_id_is_found_as_a_number_or_as_text() {
        assert_eq!(ids_in("(0x1234_abcd, 0x5)"), [0x1234_abcd, 5]);
        assert_eq!(ids_in("\"#1234ABCD\""), [0x1234_abcd]);
        assert!(ids_in("no 1234_abcd").is_empty());
    }

    /// Where the crates write one of `ids`, but for the list itself.
    fn written(ids: BTreeSet<u32>) -> Vec<String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut paths = vec![];
        files(&root, "rs", &mut paths);
        let texts: Vec<_> = (paths.into_iter())
            .filter(|p| !p.ends_with("zootr-hook/src/saved.rs"))
            .map(|p| {
                (
                    p.display().to_string(),
                    std::fs::read_to_string(&p).unwrap(),
                )
            })
            .collect();
        assert!(!texts.is_empty(), "nothing read under {}", root.display());
        each_line(&texts, |line| {
            let listed = ids_in(line).into_iter().filter(|id| ids.contains(id));
            listed.map(|id| format!("{id:08x}")).collect()
        })
    }

    #[test]
    fn an_id_is_in_the_list() {
        let ours = OURS.iter().map(|(row, _)| row.id);
        let found = written(GAMES.iter().map(|row| row.id).chain(ours).collect());
        assert!(
            found.is_empty(),
            "ids written out. Use the row in `saved`:\n{}",
            found.join("\n")
        );
    }
}
