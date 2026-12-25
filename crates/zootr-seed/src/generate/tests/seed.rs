use oot_api::SageOfSpirit;

use crate::{
    events::Flows,
    generate::{Extras, Rolled, generate, write::opening},
    known::{flow, scene},
    progress::Run,
    settings::Settings,
};

#[test]
fn a_seed_with_only_quest_steps_still_counts_as_a_test() {
    assert!(Extras::default().is_empty());
    let extras = Extras {
        progress: vec![crate::steps::line(SageOfSpirit::Step02)],
        ..Default::default()
    };
    assert!(!extras.is_empty());
    let json = serde_json::to_string(&extras).unwrap();
    assert_eq!(serde_json::from_str::<Extras>(&json).unwrap(), extras);
    assert_eq!(serde_json::to_string(&Extras::default()).unwrap(), "{}");
}

#[test]
fn every_seed_gets_the_dev_branches() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let all = Flows::shared(&romfs).unwrap();
    let banc = crate::flows::rel(scene::SY_BANC_CHANGE_GO);
    let (rewrites, _) = opening(&romfs, &all, &Rolled::default(), &[]).unwrap();
    let give = zootr_hook::ARG_GIVE;
    assert!(
        rewrites[&banc].windows(give.len()).any(|w| w == give),
        "every seed checks the card there"
    );
}

#[test]
fn a_bad_quest_step_stops_the_seed_before_anything_is_written() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let dir = scratch::dir("steps-bad");
    let extras = Extras {
        progress: vec![format!("{}=Step99", flow::SAGE_OF_SPIRIT)],
        ..Default::default()
    };
    let err = generate(&romfs, &dir, 7, &Settings::new(), &extras, &Run::silent()).unwrap_err();
    assert!(
        err.to_string()
            .contains(&format!("{}=Step99", flow::SAGE_OF_SPIRIT)),
        "{err:#}"
    );
    assert!(!dir.exists());
}
