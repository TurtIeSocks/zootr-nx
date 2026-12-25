//! 1.1.1's offsets carried to 1.0.0, over the whole `main` of both.

use std::path::Path;

use zootr_game::game::{Release, dumped_main};
use zootr_hook::{V65536, V131072};
use zootr_patch::patch::needs;
use zootr_patch::port::{
    COMMAND, CONFIRMED, Confidence, Image, LIKE, Method, Port, SOLE_CALLS, TABLE_FILE, base_source,
    hand, liked, likeness, names, port, sole_calls, usual,
};

use crate::written::Shared;

/// `release`'s `main`, read for matching.
fn image(release: Release) -> Option<Image<'static>> {
    let (nso, bytes) = dumped_main(release)?;
    Some(Image::new(nso, bytes).unwrap())
}

fn update() -> Option<&'static Image<'static>> {
    static IMAGE: Shared<Image<'static>> = Shared::new();
    IMAGE.get(|| image(Release::V111))
}

fn base() -> Option<&'static Image<'static>> {
    static IMAGE: Shared<Image<'static>> = Shared::new();
    IMAGE.get(|| image(Release::V100))
}

/// 1.1.1's table mapped into 1.0.0.
fn to_base() -> Option<&'static Port> {
    static PORT: Shared<Port> = Shared::new();
    PORT.get(|| {
        let usual = usual(Release::V111, Release::V100);
        Some(port(update()?, &V131072, base()?, usual, needs()))
    })
}

#[test]
fn the_1_0_0_table_is_what_the_port_writes() {
    let Some(p) = to_base() else { return };
    let file = std::fs::read_to_string(Path::new("../..").join(TABLE_FILE)).unwrap();
    let written = base_source(&p.build(&hand()).unwrap());
    assert_eq!(file, written, "run `{COMMAND}` again");
}

#[test]
fn every_offset_found_in_1_0_0_maps_back() {
    let (Some(there), Some(base), Some(update)) = (to_base(), base(), update()) else {
        return;
    };
    let usual = usual(Release::V100, Release::V111);
    let back = port(base, &V65536, update, usual, needs());
    let mut wrong = Vec::new();
    // `there` was mapped from what `back` should find.
    let rows = names().zip(&there.found).zip(&back.found).zip(&there.from);
    for (((name, there), back), want) in rows {
        // A row whose own window matched nowhere, its code changed, may
        // not come back: 1.1.1 may hold a twin of its 1.0.0 code as
        // well. It mustn't come back wrong.
        let changed = there.as_ref().is_ok_and(|f| f.method == Method::Callers)
            || hand().iter().any(|c| c.0 == name);
        match back {
            Ok(f) if f.value == *want => {}
            Err(_) if changed => {}
            Ok(f) if changed && f.confidence == Confidence::Low => {}
            _ => wrong.push(format!("{name}: {back:x?}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_row_confirmed_by_hand_is_like_its_1_1_1_code() {
    let (Some(update), Some(base)) = (update(), base()) else {
        return;
    };
    let liked = liked(update, &V131072, base, CONFIRMED);
    let mut wrong = Vec::new();
    for (&(name, there, why), &l) in CONFIRMED.iter().zip(&liked) {
        if l < LIKE || !why.contains(&format!("likeness {l:.3}")) {
            wrong.push(format!("{name} at {there:#x}: {l:.3}, {why}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // The scale: a row callers match, and an unrelated function.
    let granted = V131072.entries.granted;
    let unrelated = likeness(update, granted, base, 0x6b_5900);
    let granted = likeness(update, granted, base, 0x113_78f0);
    assert!(
        granted > 0.9 && unrelated < 0.1,
        "{granted:.3}, {unrelated:.3}"
    );
}

#[test]
fn every_sole_call_confirmed_by_hand_holds() {
    let (Some(p), Some(update), Some(base)) = (to_base(), update(), base()) else {
        return;
    };
    let sole = sole_calls(update, &V131072, base, p);
    assert!(sole.iter().all(|&h| h), "{SOLE_CALLS:?}: {sole:?}");
}
