//! What the tests of a feature that moves a door read the doors with.

use ounce_romfs::Romfs;

use super::{BLOCK, Entrances, Table, door_of_actor, rewrite};
use crate::checks::{self, actors, load_banc, str_field};
use crate::world::node_of;

/// Each Banc file of `node`'s maps.
pub(super) fn files(romfs: &Romfs, node: &str) -> Vec<String> {
    (checks::banc_files(romfs).unwrap().into_iter())
        .filter(|f| node_of(f).0 == node)
        .collect()
}

/// The doors in `node`'s maps after `entrances` rewrites them: each
/// one's [`BLOCK`] fields, `-` for one it lacks.
pub(crate) fn doors_in(
    romfs: &Romfs,
    node: &str,
    entrances: &Entrances,
    table: &Table,
) -> Vec<[String; BLOCK.len()]> {
    let mut out = Vec::new();
    for file in files(romfs, node) {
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
