//! A scope's derived files as derive writes them, at its place's leaves,
//! and the committed ones checked against a fresh derive.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::{Context, Result};
use ounce_formats::{Romfs, par_few, par_map};

use super::{Derived, Scope, derive};
use crate::rules::Book;
use crate::rules::rooms::tree;

/// Each of `scopes` derived under the data folder `dir`'s rules, in
/// their order, a written scope's files put in its place. The rules and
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
        let mut derived = derive_one(romfs, game, scope, &book, built)?;
        derived.written = scope.written(&book.places);
        if derived.written {
            put(dir, &derived)?;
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

/// `scope`'s derived files: from zones where its place says so, else
/// today's.
fn derive_one<G: std::borrow::Borrow<crate::flagmap::Graph> + Send>(
    romfs: &Romfs,
    game: &Path,
    scope: &Scope,
    book: &Book,
    flagmap: impl FnOnce() -> Result<G> + Send,
) -> Result<Derived> {
    match crate::derive::zones::writes(scope, &book.places) {
        true => {
            let flagmap = flagmap()?;
            crate::derive::zones::derive(romfs, game, scope, book, flagmap.borrow())
        }
        false => derive(romfs, game, scope, book, flagmap),
    }
}

/// Puts `derived`'s files under the data folder `dir`, first clearing
/// every derived file under its place but its kept leaves', so a renamed
/// room leaves none stale. Your files stay, and a folder left empty goes.
pub(in crate::derive) fn put(dir: &Path, derived: &Derived) -> Result<()> {
    let place = dir.join(&derived.place);
    let kept: Vec<PathBuf> = derived.kept.iter().map(|l| dir.join(l)).collect();
    if place.exists() {
        clear(&place, &kept)?;
    }
    for (rel, text) in &derived.files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().context("a derived file's folder")?)?;
        std::fs::write(&path, text)?;
    }
    Ok(())
}

/// Removes every derived file under `folder` but its keys file and those
/// right in a `kept` folder, and each folder that leaves empty below it.
fn clear(folder: &Path, kept: &[PathBuf]) -> Result<()> {
    let keep = kept.iter().any(|k| k == folder);
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if path.is_dir() {
            clear(&path, kept)?;
            if std::fs::read_dir(&path)?.next().is_none() {
                std::fs::remove_dir(&path)?;
            }
        } else if name.ends_with(tree::DERIVED) && !tree::is_derived_keys(name) && !keep {
            std::fs::remove_file(&path)?;
        }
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
        let fresh = derive_one(&romfs, game, &scope, &book, || Ok(flagmap)).unwrap();
        let place = format!("{}/", scope.place_path(&book.places));
        let committed: Vec<(String, String)> = (crate::rules::data::BUILT_IN.iter())
            .filter(|(path, _)| path.starts_with(&place) && path.ends_with(tree::DERIVED))
            .filter(|(path, _)| !tree::is_derived_keys(path))
            .filter(|(path, _)| {
                let leaf = Path::new(path).parent().and_then(|p| p.to_str());
                !leaf.is_some_and(|l| fresh.kept.iter().any(|k| k == l))
            })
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

    /// Each derived area's map files match a fresh derive. An area that
    /// isn't derived has its files committed, kept fresh by nothing, and a
    /// drawn one's are the maintainer's drawing.
    #[test]
    fn derived_areas_maps_match_a_fresh_derive() {
        needs_names!();
        let book = crate::rules::Book::load().unwrap();
        let areas: Vec<_> = (book.places.iter())
            .filter(|p| p.derives() && p.rooms.is_none())
            // An area's derive id is its scope's folder, the game's spelling.
            .map(|p| rooms::areas::area(&p.maps[0].1))
            .collect();
        // Two at a time: on 8 cores 199 s against 247 s one at a time,
        // peaking at 9.1 GB against 7.9 (2 glibc arenas, as the dump suite
        // runs). Three went no faster.
        par_few(&areas, 2, |id| fresh(id));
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

    /// The paths of the files under `dir`, sorted.
    fn names_in(dir: &Path) -> Vec<String> {
        let files = crate::rules::data::read(dir).unwrap();
        files.into_iter().map(|(p, _)| p).collect()
    }

    /// The keys file is `zootr logic keys`'s, not the room derive's.
    #[test]
    fn putting_a_scopes_files_clears_its_derived_files_alone() {
        let dir = scratch::dir("zootr-test-derive-put");
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("areas/fake-hall");
        for old in [
            "place.toml",
            "keys.derived.toml",
            "room-01-old/links.derived.toml",
            "room-01-old/spots.derived.toml",
            "room-02-new/checks.derived.toml",
            "room-02-new/checks.toml",
        ] {
            std::fs::create_dir_all(place.join(old).parent().unwrap()).unwrap();
            std::fs::write(place.join(old), "old").unwrap();
        }
        let new = (
            "areas/fake-hall/room-02-new/spots.derived.toml".to_owned(),
            "new".to_owned(),
        );
        let derived = Derived {
            place: "areas/fake-hall".into(),
            files: vec![new],
            ..Derived::default()
        };
        put(&dir, &derived).unwrap();
        assert_eq!(
            names_in(&place),
            [
                "keys.derived.toml",
                "place.toml",
                "room-02-new/checks.toml",
                "room-02-new/spots.derived.toml"
            ]
        );
        assert!(!place.join("room-01-old").exists());
        let written =
            std::fs::read_to_string(place.join("room-02-new/spots.derived.toml")).unwrap();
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
        std::fs::write(dir.join("areas/fake-hall"), "in the way").unwrap();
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
        // The keys file stays: it's `zootr logic keys`'s.
        let derived = (names_in(&dir.join(&written.place)).into_iter())
            .filter(|p| p.ends_with(tree::DERIVED) && !tree::is_derived_keys(p))
            .count();
        assert_eq!(derived, written.files.len());
        assert!(!reported.files.is_empty());
        assert!(
            reported
                .files
                .iter()
                .all(|(rel, _)| !dir.join(rel).exists())
        );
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
