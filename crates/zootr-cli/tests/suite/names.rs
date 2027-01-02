//! What our source writes of the game's names and its saved entries: read
//! from the checkout whole, and held to the dump.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::LazyLock;

use zootr_game::game::{Release, dev_dump};
use zootr_game::known::catalog::{self, Entry};
use zootr_game::known::guard::{self, Found};
use zootr_game::known::is_dump_name;
use zootr_game::saved;

/// This checkout's workspace root.
const ROOT: &str = "../..";

/// Both scans of the checkout. The dump's finds nothing without the dump.
static FOUND: LazyLock<Found> = LazyLock::new(|| {
    dev_dump();
    guard::scan(Path::new(ROOT), is_dump_name).unwrap()
});

#[test]
fn no_game_name_is_written_as_text() {
    let found = &FOUND.shaped;
    assert!(
        found.is_empty(),
        "game names written as text. Use a `known::*` const, a logic \
         vocabulary word, a glyph in the app, or a made-up name like \
         `Item_A` in a test:\n{}",
        found.join("\n")
    );
}

#[test]
fn no_dump_name_is_written_as_text() {
    let found = &FOUND.in_dump;
    assert!(
        found.is_empty(),
        "names from the game's data written as text. Use a `known::*` const, \
         say it in words in a comment, or a made-up name like `Map_A` in a \
         test:\n{}",
        found.join("\n")
    );
}

/// The game has a flow named for an actor, and an entry point for a flag. Our
/// source uses a name as one of them.
#[test]
fn a_name_sits_in_one_list() {
    // A drop table named for its actor is that actor's name too. A flow and
    // an entry point are spelled like a GameData field our source already
    // reads, and each names the only entry its flow has to step over.
    const OWN: [&str; 3] = [
        "drop_table::OBJ_GERUDO_COW_BONE_DECORATION_A_01",
        "entry::ROLL_ATTACK",
        "flow::FARORE_WIND",
    ];
    let mut lists: HashMap<u64, Vec<Entry>> = HashMap::new();
    for entry in catalog::all() {
        if !OWN.contains(&entry.path().as_str()) {
            lists.entry(entry.hash).or_default().push(entry);
        }
    }
    lists.retain(|_, at| match &at[..] {
        // A dungeon is one map and one area, by one name, and under one
        // constant too, so neither list can call it another way.
        [a, b] => {
            let places = matches!((&*a.list, &*b.list), ("area", "map") | ("map", "area"));
            !places || a.ident != b.ident
        }
        at => at.len() > 1,
    });
    assert!(lists.is_empty(), "{lists:#?}");
}

/// `field` takes what fits none of the game's lists, so a name that does
/// fit one goes by that list.
#[test]
fn a_field_fits_no_list() {
    let wrong = catalog::misfiled().unwrap_or_default();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_dump_has_every_name_in_the_catalog() {
    let lost = catalog::lost(Release::V111).unwrap_or_default();
    assert!(lost.is_empty(), "not in the dump: {lost:?}");
}

/// Making a seed for 1.0.0 stops at a name only 1.1.1 has. Ask one listed
/// here by `ActorName::within`, and do without where it's `None`.
#[test]
fn the_first_build_lacks_only_these_names() {
    let Some(lost) = catalog::lost(Release::V100) else {
        return;
    };
    let only = ["actor::FLD_OBJ_AIR_WALL_PLAYER_GENERATE_NAV_MESH_DYNAMIC"];
    assert_eq!(lost, only);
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

/// An id of the saved data is written once, in `saved`'s list.
#[test]
fn an_id_is_in_the_list() {
    let ours = saved::OURS.iter().map(|(row, _)| row.id);
    let ids: BTreeSet<u32> = saved::GAMES.iter().map(|row| row.id).chain(ours).collect();
    let sources = guard::source(Path::new(ROOT), "crates", "rs").unwrap();
    let texts: Vec<_> = (sources.into_iter())
        .filter(|(rel, _)| !rel.ends_with("zootr-hook/src/saved.rs"))
        .map(|(rel, path)| (rel, std::fs::read_to_string(path).unwrap()))
        .collect();
    assert!(!texts.is_empty(), "nothing read under {ROOT}");
    let found = guard::each_line(&texts, |line| {
        let listed = ids_in(line).into_iter().filter(|id| ids.contains(id));
        listed.map(|id| format!("{id:08x}")).collect()
    });
    assert!(
        found.is_empty(),
        "ids written out. Use the row in `saved`:\n{}",
        found.join("\n")
    );
}
