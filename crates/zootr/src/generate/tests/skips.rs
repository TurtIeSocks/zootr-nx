//! A skip-all seed's flows: no skipped scene leaves its caller's fade
//! behind (`wrapper`), and the Great Fairies' fountains are trimmed only
//! with their area (`fountain`).

use std::collections::HashMap;

use ounce_formats::{EventKind, Flowchart};

use crate::cutscenes::transition;
use crate::events::Flows;
use crate::generate::write::flows_alone;
use crate::known::{flow, scene};
use crate::settings::{NewGame, Skips};
use crate::{flows, fountain, wrapper};

#[test]
fn a_skipped_scene_leaves_no_fade_behind() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let all = Flows::shared(&romfs).unwrap();
    let new_game = NewGame {
        skips: Skips::every(),
        ..Default::default()
    };
    let (rewrites, _) = flows_alone(&romfs, &all, &new_game.into(), &HashMap::new()).unwrap();
    let mut swapped = Vec::new();
    for (rel, data) in &rewrites {
        let (Some(name), Some(vanilla)) = (
            flows::name_of(rel),
            flows::name_of(rel).and_then(|n| all.charts.get(n)),
        ) else {
            continue;
        };
        let f = Flowchart::parse(data).unwrap().unwrap();
        for (at, e) in (0u16..).zip(&vanilla.events) {
            let Some(played) = transition(vanilla, &e.kind) else {
                continue;
            };
            if !wrapper::swapped(&f, at, played) {
                continue;
            }
            assert!(
                !wrapper::wrapped(&f, at),
                "{name} #{at} ({played}) still fades"
            );
            swapped.push((name, played, at, f.events[at as usize].kind.clone()));
        }
    }
    let sites = [
        (flow::GET_STONE_OF_FIRE, scene::GORON_0020),
        (flow::GET_STONE_OF_FIRE, scene::GORON_0030),
        (flow::DOOR_OF_TIME, scene::TIME_TEMPLE_0010),
        (flow::GOTO_HYRULE_CASTLE, scene::HRL_CASTLE_0030),
        (flow::GOTO_HYRULE_CASTLE, scene::HRL_CASTLE_0060),
    ];
    for (caller, played) in sites {
        let found = swapped
            .iter()
            .any(|s| s.0 == caller.get() && s.1 == played.get());
        assert!(found, "{caller} doesn't skip {played}");
    }
    // The sages' scenes before their last one still play: the fade-in
    // after its flag is the way back from them, and stays.
    let sages = swapped
        .iter()
        .filter(|s| s.0 == flow::ALL_SAGE.get() && s.1 == scene::TIME_TEMPLE_0130.get());
    let f = Flowchart::parse(&rewrites[&flows::rel(flow::ALL_SAGE)])
        .unwrap()
        .unwrap();
    let mut any = false;
    for (_, _, _, kind) in sages {
        let EventKind::Action {
            next: Some(next), ..
        } = kind
        else {
            panic!("the sages' flag runs nothing");
        };
        assert!(
            wrapper::fades_in(&f, *next),
            "the fade back from the sages' scenes went"
        );
        any = true;
    }
    assert!(
        any,
        "{} doesn't skip {}",
        flow::ALL_SAGE,
        scene::TIME_TEMPLE_0130
    );
}

#[test]
fn the_fountains_are_trimmed_only_with_their_area() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let all = Flows::shared(&romfs).unwrap();
    let area = crate::cutscenes::area(fountain::FOUNTAINS[0]).unwrap();
    let mut without = Skips::every();
    without.areas.remove(&area);
    for (skips, trimmed) in [(Skips::every(), true), (without, false)] {
        let new_game = NewGame {
            skips,
            // Magic apart edits Din's fountain on its own.
            shuffle_magic_meter: false,
            ..Default::default()
        };
        let (rewrites, _) = flows_alone(&romfs, &all, &new_game.into(), &HashMap::new()).unwrap();
        for name in fountain::FOUNTAINS {
            let rewritten = rewrites.contains_key(&flows::rel(name));
            assert_eq!(
                rewritten, trimmed,
                "{name} with its area skipped: {trimmed}"
            );
        }
    }
}
