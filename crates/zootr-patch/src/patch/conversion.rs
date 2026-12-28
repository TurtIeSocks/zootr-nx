//! What the Mac's game makes of each build: it converts `main` ahead of
//! time and rewrites some words, which a cheat can't write over. These
//! checks hold our rooms to that conversion, for every build it has.

use super::Hook;
use crate::game::Release;

/// Where the Mac's game converts each build, beside the others.
const PC_BUILDS: &str = "../../dump/0400486024DEC000_build";

/// The Mac's game's conversion of `release`: its `main` and the logs
/// of what it rewrote.
fn pc_build(release: Release) -> std::path::PathBuf {
    let version = release.package().1;
    std::path::Path::new(PC_BUILDS).join(format!("patched_v{version}"))
}

/// `release`'s `main` as the Mac's game runs it, or `None` without its
/// conversion: the dump's, but for the words it rewrote, which its
/// cheats can't write over. A word that holds the dump's original here
/// is one it left alone.
pub(super) fn pc_main(release: Release) -> Option<Vec<u8>> {
    let read = std::fs::read(pc_build(release).join("main.patched.bin"));
    read.ok().or_else(|| crate::game::skipped("Mac main"))
}

/// `release`'s rooms are as the dump has them in the Mac's game, so
/// it rewrote none of their words, and the word at `far_end` is one
/// it rewrote, so the far code's room is all it can be.
fn rooms_are_the_dumps(release: Release) {
    let Some(pc) = pc_main(release) else { return };
    let Some((_, dumped)) = crate::game::dumped_main(release) else {
        return;
    };
    let r = &Hook::of(release).build.regions;
    let rooms = (r.rooms().into_iter())
        .map(|r| (r.name, r.at..r.end))
        .chain([("table", r.table..r.table_end)])
        .chain([("layout", r.layout()..r.layout() + 4)]);
    for (name, room) in rooms {
        let room = room.start as usize..room.end as usize;
        assert!(pc[room.clone()] == dumped[room], "{name}");
    }
    let word = |main: &[u8]| main[r.far_end as usize..][..4].to_vec();
    assert_ne!(word(&pc), word(dumped), "far_end");
}

#[test]
fn the_mac_game_rewrites_no_word_in_our_1_0_0_rooms() {
    rooms_are_the_dumps(Release::V100);
}

#[test]
fn the_mac_game_rewrites_no_word_in_our_1_1_1_rooms() {
    rooms_are_the_dumps(Release::V111);
}

/// The Mac's game's conversion of each build is of that build, and
/// lays `main` out as its regions say: data starts at the table's
/// room's end, text ends at `text_end`, and the pages it adds sit
/// past the list's.
#[test]
fn the_mac_game_lays_out_main_as_the_regions_say() {
    for h in Hook::all() {
        let file = pc_build(h.release).join("main.fixups.tsv");
        let Ok(text) = std::fs::read_to_string(file) else {
            crate::game::skipped::<()>("Mac main");
            continue;
        };
        let fixup = |key: &str| {
            (text.lines())
                .find_map(|l| l.strip_prefix("# ")?.strip_prefix(key)?.strip_prefix('\t'))
                .unwrap_or_else(|| panic!("no {key}"))
        };
        let at = |key: &str| u32::from_str_radix(&fixup(key)[2..], 16).unwrap();
        let (r, build) = (&h.build.regions, h.release.name());
        let id = ounce_formats::hex(&h.id[..16]);
        assert_eq!(fixup("BUILD_ID"), id, "{build}");
        assert_eq!(at("DATA_OFF"), r.table_end, "{build}");
        assert_eq!(at("TEXT_END"), r.text_end, "{build}");
        assert!(at("KEY_PAGE_OFF") >= r.list_end, "{build}");
        assert!(at("PATCH_OFF") >= r.list_end, "{build}");
    }
}
