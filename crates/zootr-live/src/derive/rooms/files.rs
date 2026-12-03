//! A scope's room files as derive writes them, and the committed ones
//! checked against a fresh derive.

use std::path::Path;
use std::sync::LazyLock;

use anyhow::{Context, Result};
use ounce_formats::{Romfs, par_few, par_map};

use super::{Derived, Scope, derive};
use crate::rules::Book;
use crate::rules::rooms::folder;

/// Each of `scopes` derived under the logic folder `dir`'s rules, in
/// their order, a written scope's files put in its folder. The rules and
/// the flag map are read once for them all. Dungeons, which hold little
/// each, share the cores. Overworld areas, which hold gigabytes each, go
/// `at_once` at a time. A scope that fails takes no other with it.
pub fn each(
    romfs: &Romfs,
    game: &Path,
    scopes: &[Scope],
    dir: &Path,
    at_once: usize,
) -> Result<Vec<Result<Derived>>> {
    let book = Book::load_from(dir)?;
    // The first derive to ask builds the flag map, and the rest wait for it.
    let flagmap = LazyLock::new(|| crate::flagmap::Graph::build(romfs));
    let built = || {
        let flagmap = LazyLock::force(&flagmap).as_ref();
        flagmap.map_err(|e| anyhow::anyhow!("{e:#}"))
    };
    let one = |scope: &&Scope| -> Result<Derived> {
        let derived = derive(romfs, game, scope, &book, built)?;
        if scope.written() {
            put(dir, scope, &derived.files)?;
        }
        Ok(derived)
    };
    let (areas, dungeons): (Vec<&Scope>, Vec<&Scope>) = scopes.iter().partition(|s| s.is_area());
    let mut dungeons = par_map(&dungeons, one).into_iter();
    let mut areas = par_few(&areas, at_once, one).into_iter();
    let derived = (scopes.iter()).filter_map(|s| match s.is_area() {
        true => areas.next(),
        false => dungeons.next(),
    });
    Ok(derived.collect())
}

/// Puts `files` under the logic folder `dir` as `scope`'s room files,
/// first clearing its old ones, so a renamed room leaves no stale file.
fn put(dir: &Path, scope: &Scope, files: &[(String, String)]) -> Result<()> {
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
    for (rel, text) in files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().context("a room file's folder")?)?;
        std::fs::write(&path, text)?;
    }
    Ok(())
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
        let fresh = derive(&romfs, game, &scope, &book, || Ok(flagmap)).unwrap();
        let folder = format!("baseline/{}/", folder(&scope.node));
        let committed: Vec<(String, String)> = (crate::rules::data::BUILT_IN.iter())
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

    /// A made-up dungeon, of one map the game lacks: its derive is empty.
    fn fake_hall() -> Scope {
        Scope {
            node: "FakeHall".into(),
            label: "Fake Hall".into(),
            maps: vec![("FakeHall_Child".into(), None)],
            boss: None,
        }
    }

    /// The names of the files in `folder`, sorted.
    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = (std::fs::read_dir(folder).unwrap())
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn putting_a_scopes_files_clears_its_old_rooms_and_maps_alone() {
        let dir = scratch::dir("zootr-test-derive-put");
        let folder = dir.join("baseline/fake-hall");
        std::fs::create_dir_all(&folder).unwrap();
        for old in ["room-01-old.toml", "map-fake-old.toml", "notes.toml"] {
            std::fs::write(folder.join(old), "old").unwrap();
        }
        let new = (
            "baseline/fake-hall/room-02-new.toml".to_owned(),
            "new".to_owned(),
        );
        put(&dir, &fake_hall(), &[new]).unwrap();
        assert_eq!(names_in(&folder), ["notes.toml", "room-02-new.toml"]);
        let written = std::fs::read_to_string(folder.join("room-02-new.toml")).unwrap();
        assert_eq!(written, "new");
    }

    /// Scopes derived in one call each leave what their own derive leaves,
    /// in the order asked: a written one's files in its folder, a reported
    /// one's nowhere, and one that fails (a file stands where its folder
    /// goes) takes no other with it.
    #[test]
    fn scopes_derived_together_each_leave_their_own() {
        needs_names!();
        let Some(romfs) = crate::game::dev_dump().filter(|_| crate::game::after_merge()) else {
            return;
        };
        let game = Path::new("../../dump/oot.nup");
        let dir = rooms::write::scratch("derive-each");
        let written = Scope::of(&romfs, "gerudo-training-ground").unwrap();
        let reported = Scope::of(&romfs, "sage-room").unwrap();
        let alone = each(&romfs, game, std::slice::from_ref(&written), &dir, 2).unwrap();
        let alone = alone.into_iter().next().unwrap().unwrap();
        std::fs::write(dir.join("baseline/fake-hall"), "in the way").unwrap();
        let scopes = [fake_hall(), reported, written];
        let mut got = each(&romfs, game, &scopes, &dir, 2).unwrap();
        let (written, reported) = (got.pop().unwrap().unwrap(), got.pop().unwrap().unwrap());
        assert!(got.pop().unwrap().is_err());
        assert!(written.files == alone.files);
        for (rel, text) in &written.files {
            assert!(
                std::fs::read_to_string(dir.join(rel)).unwrap() == *text,
                "{rel}"
            );
        }
        let folder = dir.join("baseline").join(folder(&scopes[2].node));
        assert_eq!(names_in(&folder).len(), written.files.len());
        assert_eq!(reported.files.len(), 1);
        assert!(!dir.join(&reported.files[0].0).exists());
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
