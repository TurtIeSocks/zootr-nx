//! The skips by name: the intro, Saria's scenes, the owl's and the Great
//! Deku Tree's, each skipped whatever it changes, and the flow rewrites
//! the owl's and Saria's skips make.

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Romfs};

use super::{BANC_CHANGE, FIELD_ARRIVAL, played_flag, played_set, transition};
use crate::arrivals;
use crate::flows::{self, Rewrites};
use crate::gifts;
use crate::known::{Name, field, flag, flow, map, scene};
use crate::prune;

/// The opening movie and Navi waking Link, both timelines in `OpeningEvent`.
pub(super) const INTRO: [&Name; 2] = [scene::KOKIRI_0000, scene::KOKIRI_0030];
/// Leaving Link's house the first time: the forest pan, which the door's
/// actor pack plays, Saria running up, and her talk at the foot of the
/// ladder. Their warps only pose Link for the shot.
pub(super) const SARIA: [&Name; 3] = [scene::KOKIRI_0045, scene::KOKIRI_0050, scene::KOKIRI_0060];
/// Set with Saria's played flags: her "come down" balloon otherwise.
pub(super) const SARIA_FLAGS: [&Name; 1] = [scene::KOKIRI_0050_AFTER_NEAR_END];
/// Saria's farewell on the bridge out of the forest: her wave, a timeline,
/// then her gift. Both start from `BRIDGE`.
pub(super) const SARIA_WAVE: &Name = scene::KOKIRI_0150;
pub(super) const SARIA_GIFT: &Name = scene::KOKIRI_0155;
pub(super) const BRIDGE: &Name = flow::GOTO_HYRULE_CASTLE;
/// Every cutscene Kaepora Gaebora talks in that his skip steps over. Songs he
/// only shows up for are left out, and so is the landing that carries Link
/// ([`OWL_RIDES`]).
pub(super) const OWL: [&Name; 14] = [
    scene::DEATH_MT_TRAIL_0030,
    scene::DEATH_MT_TRAIL_0035,
    scene::HRL_CASTLE_0000,
    scene::HRL_FIELD_0010,
    scene::HRL_FIELD_0030,
    scene::HRL_FIELD_0040,
    scene::HRL_FIELD_0050,
    scene::HRL_FIELD_0080,
    scene::LAKE_HRL_0010,
    scene::LOST_WOOD_0000,
    scene::LOST_WOOD_0010,
    scene::ZORA_RIVER_0000,
    scene::ZORA_RIVER_0005,
    scene::LAKE_HRL_0003,
];
/// The owl's landing, which carried Link to the other end of the lake ride
/// and released the sound ducking his flow asks for. Stepped over, the ride
/// left him where he was and every World SE stayed ducked for the rest of
/// the run (#921): his skip makes it a map change instead ([`lake_ride`]),
/// and leaves the generic cut off it.
pub(super) const OWL_RIDES: [&Name; 1] = [scene::LAKE_HRL_0011];
/// Where the lake ride lands: the field's own start beside the landing's
/// mark, booting the arrival that only sets the camera behind Link.
const LAKE_RIDE_TO: [(&Name, &Name); 3] = [
    (field::NEXT_BANC, map::HYRULE_FIELD_CHILD),
    (field::NEXT_START_POS, field::HYRULE_FIELD_FROM_LAKE_HYLIA),
    (
        field::BOOT_EVENT_NAME,
        scene::SY_BANC_CHANGE_ARRIVE_HYRULE_FIELD_03_LAND,
    ),
];
const DUCKING: (&Name, &Name) = (field::SOUND_SYSTEM_ACTOR, flow::EVENT_SOUND_REQUEST_DUCKING);
/// Set with the owl's played flags: he waits for Link to talk otherwise.
pub(super) const OWL_FLAGS: [&Name; 1] = [flag::NPC_LAKE_HRL_0010_JUST_BEFORE_TALK];
/// Each owl's flow and the line he says after Link says yes, which his skip
/// steps over: "Hoo-hooo! Off we go!" at the lake, "come near, and grab hold
/// of my talons" on the summit. The offer carries the yes/no prompt itself,
/// so the choice runs straight into the fade to black.
pub(super) fn owl_yes() -> [(&'static Name, String); 2] {
    let line = |file: &Name, label: &Name| format!("{}/{file}:{label}", field::EVENT_FLOW_MSG);
    [
        (
            flow::NPC_KAEPORA_LAKE_HYLIA,
            line(scene::LAKE_HRL_0010, field::LAKE_HRL_0010_0006),
        ),
        (
            flow::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL,
            line(flow::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL, field::TALK_05),
        ),
    ]
}
/// Meeting the Great Deku Tree: his talk, then his mouth opening, which
/// moves the forest quest on. An event spot in front of him starts both,
/// until its own played flag is set. These are what the meeting leaves.
pub(super) const GREAT_DEKU: [&Name; 2] = [scene::KOKIRI_0070, scene::KOKIRI_0075];
pub(super) fn great_deku_flags() -> [String; 6] {
    [
        played_set(field::KOKIRI_FOREST_MEET_DEKU_TREE_MEET_DEKU_TREE_01),
        played_set(scene::KOKIRI_0070),
        played_set(scene::KOKIRI_0075),
        format!(
            "{}=true",
            field::KOKIRI_FOREST_MEET_DEKU_TREE_OPEN_DEKU_TREE_MOUTH
        ),
        crate::steps::at(flow::MEET_DEKU_TREE, "Complete"),
        crate::steps::at(flow::GET_STONE_OF_FOREST, field::GO_INSIDE),
    ]
}
/// Saria's farewell, cut: her wave and her gift each set their played flag
/// where they played, and the gift's grant follows its flag on the bridge
/// (`gifts`), a plain get window for whatever the seed put there (#910).
/// Its flag is set there, not at a new game, so the gift counts as found
/// only on the bridge. The fades to black the bridge ran into the wave and
/// between the two go too: with no scene to cut to, they only blacked the
/// screen out. Nothing fades back in after the wave, so the wrapper pass
/// leaves its fade-out.
pub(super) fn bridge(romfs: &Romfs, out: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, out, BRIDGE, |f| {
        arrivals::swap(f, SARIA_WAVE, &played_flag(SARIA_WAVE))?;
        let [wave] = gifts::scene_marks(f, SARIA_WAVE).1[..] else {
            bail!("{BRIDGE} doesn't set {SARIA_WAVE}'s flag once");
        };
        let before = fades_before(f, wave);
        ensure!(!before.is_empty(), "{BRIDGE} never fades into the wave");
        for at in before {
            prune::remove(f, at)?;
        }
        let fades = fades_into(f, SARIA_GIFT);
        ensure!(
            !fades.is_empty(),
            "{BRIDGE} never fades out into {SARIA_GIFT}"
        );
        for at in fades {
            flows::step_over(f, at)?;
        }
        arrivals::swap(f, SARIA_GIFT, &played_flag(SARIA_GIFT))
    })
}

/// The fade-outs the entry that runs event `at` runs before it.
fn fades_before(f: &Flowchart, at: u16) -> Vec<u16> {
    let after = flows::reachable_from(f, Some(at));
    let runs = (f.entry_points.iter())
        .map(|e| flows::reachable_from(f, e.main))
        .find(|runs| runs.contains(&at))
        .unwrap_or_default();
    flows::running(f, (field::UI_SYSTEM_ACTOR, flow::EVENT_EVENT_FADE_OUT))
        .into_iter()
        .filter(|e| runs.contains(e) && !after.contains(e))
        .collect()
}

/// The Master Sword's discovery, walking up to the pedestal as child: an
/// area starts it until its scene's played flag is set, and all it leaves
/// is that flag and the light shaft over the pedestal gone. Both set at a
/// new game, it never starts, so Link isn't stopped for it (#910).
pub(super) const SWORD: &Name = scene::TIME_TEMPLE_0020;
pub(super) fn sword_flags() -> [String; 2] {
    [
        played_set(SWORD),
        format!(
            "{}=true",
            field::MARKET_CHILD_TIME_TEMPLE_DELETE_LIGHT_SHAFT_FIRST_TIME_00
        ),
    ]
}

/// The field's first arrival sets the clock where its scene played: in
/// sight once the scene is skipped, the sky snapped from the bridge's
/// evening to the morning (#910). The map change off the bridge, and only
/// it, boots an arrival of its own, run under the loading fade. A copy of
/// the clock's events, from the time set to the sky's rebuild, starts it,
/// so the field opens on the morning sky and the copy left in `caller`
/// changes nothing.
pub(super) fn field_clock(romfs: &Romfs, out: &mut Rewrites, caller: &str) -> Result<()> {
    let vanilla = flows::load(romfs, caller)?.with_context(|| format!("no {caller}"))?;
    let [mut at] = gifts::scene_marks(&vanilla, FIELD_ARRIVAL).0[..] else {
        bail!("{caller} doesn't play {FIELD_ARRIVAL} once");
    };
    let from = flows::current(romfs, out, caller)?;
    let mut clock = Vec::new();
    loop {
        let EventKind::Action {
            actor,
            action,
            params,
            next,
        } = &from.events[at as usize].kind
        else {
            bail!("{caller} event {at} isn't an action");
        };
        let actor = from.actor_of(*actor);
        let action = &actor.actions[*action as usize];
        clock.push((actor.clone(), action.clone(), params.clone()));
        if action == flow::EVENT_REBUILD_CONDITION_ENV_TIME_PALETTE {
            break;
        }
        ensure!(clock.len() < CLOCK, "{caller} never rebuilds the sky");
        at = next.with_context(|| format!("{caller} ends before it rebuilds the sky"))?;
    }
    flows::edit(romfs, out, FIELD_CLOCK.0, |f| {
        let entry = (f.entry_points.iter())
            .position(|e| e.name == FIELD_CLOCK.1.get())
            .with_context(|| format!("{} has no {}", FIELD_CLOCK.0, FIELD_CLOCK.1))?;
        let mut next = f.entry_points[entry].main;
        for (actor, action, params) in clock.into_iter().rev() {
            let (actor, action) = f.action(&actor, &action);
            next = Some(f.push(EventKind::Action {
                next,
                actor,
                action,
                params,
            }));
        }
        f.entry_points[entry].main = next;
        Ok(())
    })
}

/// The bridge's arrival in the field: its flow and entry.
const FIELD_CLOCK: (&Name, &Name) = (
    scene::SY_BANC_CHANGE_ARRIVE,
    scene::SY_BANC_CHANGE_ARRIVE_HYRULE_FIELD,
);
/// How many events the field's clock may run to.
const CLOCK: usize = 8;

/// How far on from a fade-out the transition it fades into may stand.
const INTO: usize = 4;

/// The fade-outs of `f` whose next events run into `scene`'s transition,
/// past nothing but other actions.
pub(super) fn fades_into(f: &Flowchart, scene: &str) -> Vec<u16> {
    let next = |e: u16| match f.events[e as usize].kind {
        EventKind::Action { next, .. } => next,
        _ => None,
    };
    flows::running(f, (field::UI_SYSTEM_ACTOR, flow::EVENT_EVENT_FADE_OUT))
        .into_iter()
        .filter(|&out| {
            std::iter::successors(next(out), |&e| next(e))
                .take(INTO)
                .any(|e| transition(f, &f.events[e as usize].kind) == Some(scene))
        })
        .collect()
}

/// The lake owl's ride, flown as a map change the way the summit owl's is:
/// his landing's transition becomes a copy of the summit's change, aimed at
/// the field's start where the landing set Link down ([`LAKE_RIDE_TO`]),
/// and the ducking only the landing released is never asked for (#910).
pub(super) fn lake_ride(romfs: &Romfs, out: &mut Rewrites) -> Result<()> {
    let summit = flows::current(romfs, out, flow::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL)?;
    let [banc] = flows::running(&summit, BANC_CHANGE)[..] else {
        bail!("{} doesn't change the map once", summit.name);
    };
    let model = flows::model(&summit, BANC_CHANGE, banc)?;
    let mut params = model.params.clone();
    for (key, to) in LAKE_RIDE_TO {
        flows::set(&mut params, key, flows::string(to))?;
    }
    flows::edit(romfs, out, flow::NPC_KAEPORA_LAKE_HYLIA, |f| {
        let lands: Vec<u16> = (0u16..)
            .zip(&f.events)
            .filter(|(_, e)| transition(f, &e.kind) == Some(&**OWL_RIDES[0]))
            .map(|(i, _)| i)
            .collect();
        let [at] = lands[..] else {
            bail!("{} doesn't land once", f.name);
        };
        let EventKind::Action { next, .. } = f.events[at as usize].kind else {
            bail!("{} event {at} isn't an action", f.name);
        };
        let (actor, action) = f.action(&model.actor, model.name);
        f.events[at as usize].kind = EventKind::Action {
            next,
            actor,
            action,
            params,
        };
        for at in flows::running(f, DUCKING) {
            flows::step_over(f, at)?;
        }
        Ok(())
    })
}

/// Each owl's flow, with the line he says after Link says yes stepped over:
/// the offer carries the yes/no prompt, so the choice runs straight into the
/// fade to black.
pub(super) fn silent_yes(romfs: &Romfs, out: &mut Rewrites) -> Result<()> {
    for (name, line) in owl_yes() {
        flows::edit(romfs, out, name, |f| {
            let said: Vec<u16> = (0u16..)
                .zip(&f.events)
                .filter(|(_, e)| match &e.kind {
                    EventKind::Action { params, .. } => {
                        flows::param(params, field::MESSAGE_ID) == Some(line.as_str())
                    }
                    _ => false,
                })
                .map(|(i, _)| i)
                .collect();
            ensure!(!said.is_empty(), "{name} never says {line}");
            for at in said {
                flows::step_over(f, at)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cutscenes::{PLAYED, Skips, skip};
    use crate::events::Flows;
    use crate::known::map;
    use ounce_formats::Flowchart;

    /// The bridge's arrival in the field starts on the clock the field's
    /// own arrival sets, under the loading fade, so the sky doesn't snap
    /// once Link can see it (#910).
    #[test]
    fn the_bridges_arrival_sets_the_fields_clock_first() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (out, _) = skip(&romfs, &Flows::load(&romfs).unwrap(), &Skips::every()).unwrap();
        let (name, entry) = FIELD_CLOCK;
        let f = Flowchart::parse(&out[&flows::rel(name)]).unwrap().unwrap();
        let vanilla = flows::load(&romfs, name).unwrap().unwrap();
        let main = |f: &Flowchart| {
            f.entry_points
                .iter()
                .find(|e| e.name == entry.get())
                .unwrap()
                .main
        };
        let mut at = main(&f);
        let mut ran = Vec::new();
        while at != main(&vanilla) {
            let e = at.expect("the clock runs into the arrival");
            let EventKind::Action {
                actor,
                action,
                next,
                ..
            } = &f.events[e as usize].kind
            else {
                panic!("#{e} isn't an action");
            };
            ran.push(f.actor_of(*actor).actions[*action as usize].clone());
            at = *next;
        }
        assert_eq!(
            ran.first().map(|a| a.as_str()),
            Some(flow::EVENT_TRIGGER_SET_TIME.get())
        );
        assert_eq!(
            ran.last().map(|a| a.as_str()),
            Some(flow::EVENT_REBUILD_CONDITION_ENV_TIME_PALETTE.get())
        );
    }

    /// The sword's discovery never starts: its played flag and the light
    /// shaft's are set at a new game.
    #[test]
    fn the_swords_discovery_is_flagged_at_new_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (_, flags) = skip(&romfs, &Flows::load(&romfs).unwrap(), &Skips::every()).unwrap();
        for flag in sword_flags() {
            assert!(flags.contains(&flag), "{flag} not in {flags:?}");
        }
        let (_, flags) = skip(&romfs, &Flows::load(&romfs).unwrap(), &Skips::default()).unwrap();
        assert!(!flags.iter().any(|f| f.contains(&**SWORD)));
    }

    #[test]
    fn the_owls_rides_land_by_map_change_and_his_line_after_yes_is_stepped_over() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let skips = Skips {
            owl: true,
            ..Default::default()
        };
        let (out, flags) = skip(&romfs, &Flows::load(&romfs).unwrap(), &skips).unwrap();
        let parsed = |name: &Name| Flowchart::parse(&out[&flows::rel(name)]).unwrap().unwrap();
        // A scene the skip steps over keeps its transition event in the
        // flow; nothing leads to it any more.
        let runs = |f: &Flowchart, name: &Name| {
            (0u16..).zip(&f.events).any(|(i, e)| {
                transition(f, &e.kind) == Some(name.get()) && !f.links_to(i).is_empty()
            })
        };
        // Neither the flight nor the landing plays: the lake's ride ends on
        // a reachable change of map to the field's start where the landing
        // set Link down, and asks for no ducking it would never release
        // (#910, #921).
        let lake = parsed(flow::NPC_KAEPORA_LAKE_HYLIA);
        assert!(!runs(&lake, scene::LAKE_HRL_0010));
        assert!(!runs(&lake, scene::LAKE_HRL_0011));
        let lands = |(i, p): &(u16, &ounce_formats::Params)| {
            !lake.links_to(*i).is_empty()
                && LAKE_RIDE_TO
                    .iter()
                    .all(|(k, v)| flows::param(p, k) == Some(v.get()))
        };
        assert!(flows::events(&lake, BANC_CHANGE).iter().any(lands));
        assert!(
            flows::running(&lake, DUCKING)
                .iter()
                .all(|&i| lake.links_to(i).is_empty())
        );
        assert!(
            !flags.iter().any(|f| f.contains(&**scene::LAKE_HRL_0011)),
            "{flags:?}"
        );
        // The summit's ride moves Link through his flow's own map change,
        // which the relink leaves reachable.
        let summit = parsed(flow::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL);
        let to_kakariko = flows::events(&summit, BANC_CHANGE)
            .into_iter()
            .find(|(_, p)| {
                flows::param(p, field::NEXT_BANC) == Some(map::KAKARIKO_VILLAGE_CHILD.get())
            });
        assert!(
            to_kakariko.is_some_and(|(i, _)| !summit.links_to(i).is_empty()),
            "the summit's owl no longer flies Link to Kakariko"
        );
        // Neither owl says a line after Link picks yes: nothing leads to it.
        for (name, line) in owl_yes() {
            let f = parsed(name);
            let said: Vec<u16> = (0u16..)
                .zip(&f.events)
                .filter(|(_, e)| match &e.kind {
                    EventKind::Action { params, .. } => {
                        flows::param(params, field::MESSAGE_ID) == Some(line.as_str())
                    }
                    _ => false,
                })
                .map(|(i, _)| i)
                .collect();
            assert!(!said.is_empty(), "{name} never says {line}");
            for at in said {
                assert!(f.links_to(at).is_empty(), "{name} still runs event {at}");
            }
        }
    }

    #[test]
    fn saria_waves_and_gives_off_screen_and_her_gift_still_counts_on_the_bridge() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let skips = Skips {
            saria: true,
            ..Default::default()
        };
        let (out, flags) = skip(&romfs, &Flows::load(&romfs).unwrap(), &skips).unwrap();
        let bridge = Flowchart::parse(&out[&flows::rel(BRIDGE)])
            .unwrap()
            .unwrap();
        let bridge = flows::render(&bridge);
        // Neither scene plays: each sets its played flag on the bridge, the
        // gift's grant after its own (`gifts` tests the grant).
        for scene in [SARIA_WAVE, SARIA_GIFT] {
            assert!(!bridge.contains(&format!(r#"{}="{scene}""#, flow::EVENT_NAME)));
            assert!(bridge.contains(&format!(
                r#"{}="{PLAYED}.{scene}" Index=-1 Value=true"#,
                field::GAME_DATA_NAME
            )));
        }
        // Nothing fades the screen out into her wave or her gift any more.
        let written = Flowchart::parse(&out[&flows::rel(BRIDGE)])
            .unwrap()
            .unwrap();
        let vanilla = flows::load(&romfs, BRIDGE).unwrap().unwrap();
        let [wave] = gifts::scene_marks(&vanilla, SARIA_WAVE).0[..] else {
            panic!("the bridge plays her wave other than once");
        };
        let into_wave = fades_before(&vanilla, wave);
        assert!(!into_wave.is_empty() && !fades_into(&vanilla, SARIA_GIFT).is_empty());
        for at in into_wave
            .into_iter()
            .chain(fades_into(&vanilla, SARIA_GIFT))
        {
            assert!(
                written.links_to(at).is_empty(),
                "the bridge still fades out at #{at}"
            );
        }
        assert!(!out.contains_key(&flows::rel(SARIA_GIFT)));
        assert!(!flags.iter().any(|f| f.contains(&**SARIA_GIFT)));
    }
}
