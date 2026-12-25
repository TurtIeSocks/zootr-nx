//! What the tests of a feature that moves a door or a start read them with.

use std::sync::OnceLock;

use ounce_romfs::Romfs;

use super::{BLOCK, Entrances, SpawnPool, Spawns, Start, Table, door_of_actor, rewrite};
use crate::checks::{self, actors, load_banc, str_field};
use crate::known::MapName;
use crate::rules::Book;
use crate::world::node_of;

/// Every start a roll picks from, read once for every test.
pub fn pool(romfs: &Romfs) -> &'static SpawnPool {
    static POOL: OnceLock<SpawnPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let table = Table::read(romfs).unwrap();
        SpawnPool::read(romfs, &table, Book::built_in().unwrap()).unwrap()
    })
}

/// Made-up rolled starts: the child's an exit's arrival, the adult's a
/// warp's.
pub fn rolled() -> Spawns {
    let start = |map: &str, spot: &str, warp, name: &str| Start {
        map: map.into(),
        spot: spot.into(),
        warp,
        name: name.into(),
    };
    Spawns {
        child: start("FakeLake_Child", "FakeShore", false, "Fake Lake"),
        adult: start("FakeHill_Adult", "FakePad", true, "Fake Hill"),
    }
}

/// Each Banc file of `map`.
pub(super) fn files(romfs: &Romfs, map: &MapName) -> Vec<String> {
    (checks::banc_files(romfs).unwrap().into_iter())
        .filter(|f| node_of(f).0 == *map)
        .collect()
}

/// The doors in `map` after `entrances` rewrites them: each
/// one's [`BLOCK`] fields, `-` for one it lacks.
pub fn doors_in(
    romfs: &Romfs,
    map: &MapName,
    entrances: &Entrances,
    table: &Table,
) -> Vec<[String; BLOCK.len()]> {
    let mut out = Vec::new();
    for file in files(romfs, map) {
        let mut doc = load_banc(romfs, &file).unwrap();
        rewrite(&file, &mut doc.root, entrances, table).unwrap();
        for d in actors(&doc.root).unwrap().iter().filter_map(door_of_actor) {
            out.push(std::array::from_fn(|i| {
                str_field(d, BLOCK[i]).unwrap_or("-").to_owned()
            }));
        }
    }
    out
}
