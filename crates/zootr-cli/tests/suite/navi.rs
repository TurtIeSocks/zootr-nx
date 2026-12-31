//! Quiet Navi over the whole dump: every entry point that makes Navi talk is
//! one the setting steps over, or one it keeps on purpose. A new nag anywhere
//! in the game fails here instead of in someone's playthrough.

use std::collections::BTreeSet;

use zootr_edits::cutscenes::Catalogue;
use zootr_edits::navi::{ASKED, ASKED_FLOW, ASKED_PREFIX, FORCED, nagging};
use zootr_game::events::Flows;
use zootr_game::game::dev_dump;

/// Every (flow, entry) a list holds.
fn pairs<'a>(
    list: &[(
        &'a zootr_game::known::FlowName,
        &'a [&'a zootr_game::known::EntryName],
    )],
) -> BTreeSet<(&'a str, &'a str)> {
    list.iter()
        .flat_map(|(f, es)| es.iter().map(move |e| (f.get(), e.get())))
        .collect()
}

/// Every flow that reaches a Navi talk is either quieted, kept by name or by
/// what it's called, or one of the game's own cutscenes, whose lines Quiet
/// leaves alone.
#[test]
fn every_navi_talk_is_quieted_or_kept() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let all = Flows::shared(&romfs).unwrap();
    let cutscenes = Catalogue::load_with(&romfs, &all).unwrap();
    let scenes: BTreeSet<&str> = cutscenes.0.iter().map(|c| c.name.as_str()).collect();
    let kept_flow: BTreeSet<&str> = ASKED_FLOW.iter().map(|f| f.get()).collect();
    let (quieted, kept) = (pairs(&FORCED), pairs(&ASKED));
    for (name, flow) in &all.charts {
        // The update ships a twin of some flows; a seed writes the rewrite to
        // both, so only the one the sweep reads needs a decision.
        if name.ends_with(".110")
            || scenes.contains(name.as_str())
            || kept_flow.contains(name.as_str())
            || ASKED_PREFIX.iter().any(|p| name.starts_with(p))
        {
            continue;
        }
        for entry in nagging(flow) {
            let pair = (name.as_str(), entry.as_str());
            assert!(
                quieted.contains(&pair) || kept.contains(&pair),
                "{name}::{entry} makes Navi talk, and is neither quieted nor kept"
            );
        }
    }
}

/// What's kept is kept for a talk that's really there: a row nobody reaches is
/// a stale one, not a decision.
#[test]
fn every_kept_entry_still_makes_navi_talk() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let all = Flows::shared(&romfs).unwrap();
    for (name, entry) in pairs(&ASKED) {
        let flow = all
            .charts
            .get(name)
            .unwrap_or_else(|| panic!("{name} is no flow"));
        assert!(
            nagging(flow).iter().any(|e| e == entry),
            "{name}::{entry} is kept, but reaches no Navi talk"
        );
    }
}
