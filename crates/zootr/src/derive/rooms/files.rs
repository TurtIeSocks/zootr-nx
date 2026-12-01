//! A scope's room files as derive writes them, and the committed ones
//! checked against a fresh derive.

use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use super::{Derived, Scope, derive};
use crate::rules::Book;
use crate::rules::rooms::folder;

/// `scope`'s room files as derive would write them, under the logic
/// folder `dir`'s rules, without writing them.
pub fn report(romfs: &Romfs, game: &Path, scope: &Scope, dir: &Path) -> Result<Derived> {
    let book = Book::load_from(dir)?;
    let flagmap = crate::flagmap::Graph::build(romfs)?;
    derive(romfs, game, scope, &book, &flagmap)
}

/// Writes `scope`'s baseline room files under the logic folder `dir`,
/// first clearing the old ones, so a renamed room leaves no stale file.
pub fn write(romfs: &Romfs, game: &Path, scope: &Scope, dir: &Path) -> Result<Derived> {
    let derived = report(romfs, game, scope, dir)?;
    let folder = dir.join("baseline").join(folder(&scope.node));
    if folder.exists() {
        for entry in std::fs::read_dir(&folder)? {
            let path = entry?.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let room = name.starts_with("room-") || name.starts_with("map-");
            if room && name.ends_with(".toml") {
                std::fs::remove_file(&path)?;
            }
        }
    }
    for (rel, text) in &derived.files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().context("a room file's folder")?)?;
        std::fs::write(&path, text)?;
    }
    Ok(derived)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::rooms;

    /// The committed room files of `id`, a dungeon or an area, against a
    /// fresh derive, which it returns.
    fn fresh(id: &str) -> Option<Derived> {
        let romfs = crate::game::dev_dump()?;
        let game = Path::new("../../dump/oot.nup");
        let book = crate::rules::Book::load().unwrap();
        let flagmap = crate::flagmap::Graph::dev()?;
        let scope = Scope::of(&romfs, id).unwrap();
        let fresh = derive(&romfs, game, &scope, &book, flagmap).unwrap();
        let folder = format!("baseline/{}/", folder(&scope.node));
        let committed: Vec<(String, String)> = (rooms::FILES.iter())
            .filter(|(path, _)| path.starts_with(&folder))
            .map(|&(p, t)| (p.to_owned(), t.to_owned()))
            .collect();
        assert!(
            fresh.files == committed,
            "{id} room files are stale: run `zootr logic derive {id}`"
        );
        Some(fresh)
    }

    /// One test a dungeon, side by side. Not LIVE: ignored, run with `--ignored`.
    macro_rules! fresh {
        ($($(#[$m:meta])* $test:ident: $id:literal,)*) => {$(
            #[test]
            $(#[$m])*
            fn $test() {
                needs_names!();
                fresh($id);
            }
        )*};
    }

    fresh! {
        dodongos_cavern_rooms_match_a_fresh_derive: "dodongos-cavern",
        jabu_jabu_rooms_match_a_fresh_derive: "jabu-jabu",
        forest_temple_rooms_match_a_fresh_derive: "forest-temple",
        fire_temple_rooms_match_a_fresh_derive: "fire-temple",
        water_temple_rooms_match_a_fresh_derive: "water-temple",
        shadow_temple_rooms_match_a_fresh_derive: "shadow-temple",
        spirit_temple_rooms_match_a_fresh_derive: "spirit-temple",
        bottom_of_the_well_rooms_match_a_fresh_derive: "bottom-of-the-well",
        ice_cavern_rooms_match_a_fresh_derive: "ice-cavern",
        gerudo_training_ground_rooms_match_a_fresh_derive: "gerudo-training-ground",
        ganons_castle_rooms_match_a_fresh_derive: "ganons-castle",
    }

    /// Each live area's map files match a fresh derive. An area that isn't
    /// live has none committed.
    #[test]
    fn live_areas_maps_match_a_fresh_derive() {
        needs_names!();
        for area in rooms::areas::LIVE {
            fresh(area);
        }
    }

    /// The committed Deku Tree room files match a fresh derive.
    #[test]
    fn the_committed_deku_tree_rooms_match_a_fresh_derive() {
        needs_names!();
        if !crate::game::after_merge() {
            return;
        }
        let Some(fresh) = fresh("deku-tree") else {
            return;
        };
        // Every room the game numbers has floor but the Skulltula alcove,
        // whose Skulltulas hang on a wall, and every check has a room.
        // Its gold skulltula is hit from the floor nearest it.
        assert_eq!(fresh.floorless, [11]);
        assert!(fresh.roomless.is_empty(), "{:?}", fresh.roomless);
        assert!(fresh.exitless.is_empty(), "{:?}", fresh.exitless);
        let all: String = fresh.files.iter().map(|(_, t)| t.as_str()).collect();
        assert!(
            all.contains("needs = \"flag:#"),
            "a shutter waits on its flag"
        );
        // The navmesh also covers the tree's outer shell and pockets behind
        // walls, which the solid walls keep out of every room: about a third
        // of its faces (2,346, 2026-11-22).
        assert!(
            fresh.unplaced * 2 < fresh.faces,
            "{} of {}",
            fresh.unplaced,
            fresh.faces
        );
    }
}
