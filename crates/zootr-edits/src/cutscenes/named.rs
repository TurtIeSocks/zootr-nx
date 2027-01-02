//! The skips by name: the intro, Saria's scenes, the owl's and the Great
//! Deku Tree's, each skipped whatever it changes, and the flow rewrites
//! the owl's and Saria's skips make.

use anyhow::{Context, Result, bail, ensure};
use oot_api::Placement;
use ounce_formats::{EventKind, Flowchart, Link, Value};

use super::{BANC_CHANGE, FIELD_ARRIVAL, TRANSITION, played_set, transition};
use crate::arrivals;
use crate::cut::Effect;
use crate::entrances::Table;
use crate::events::Flows;
use crate::flags::played_flag;
use crate::flows::{self, Rewrites};
use crate::gifts;
use crate::known::{
    ActorName, AreaName, EntryName, FlagName, FlowName, Name, actor, area, entry, field, flag,
    flow, map, scene,
};

/// The opening movie and Navi waking Link, both timelines in `OpeningEvent`.
pub(super) const INTRO: [&FlowName; 2] = [scene::KOKIRI_0000, scene::KOKIRI_0030];
/// Leaving Link's house the first time: the forest pan, which the door's
/// actor pack plays, Saria running up, and her talk at the foot of the
/// ladder. Their warps only pose Link for the shot.
pub(super) const SARIA: [&FlowName; 3] =
    [scene::KOKIRI_0045, scene::KOKIRI_0050, scene::KOKIRI_0060];
/// Set with Saria's played flags: her "come down" balloon otherwise.
pub(super) const SARIA_FLAGS: [&FlagName; 1] = [flag::DEMO_KOKIRI_0050_AFTER_NEAR_END];
/// Saria's farewell on the bridge out of the forest: her wave, a timeline,
/// then her gift. Both start from `BRIDGE`.
pub(super) const SARIA_WAVE: &FlowName = scene::KOKIRI_0150;
pub(super) const SARIA_GIFT: &FlowName = scene::KOKIRI_0155;
pub(super) const BRIDGE: &FlowName = flow::GOTO_HYRULE_CASTLE;
/// Every cutscene Kaepora Gaebora talks in that his skip steps over. Songs he
/// only shows up for are left out, and so is the landing that carries Link
/// ([`OWL_RIDES`]).
pub(super) const OWL: [&FlowName; 14] = [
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
pub(super) const OWL_RIDES: [&FlowName; 1] = [scene::LAKE_HRL_0011];
/// Where the lake ride lands: the field's own start beside the landing's
/// mark, booting the arrival that only sets the camera behind Link.
const LAKE_RIDE_TO: [(&Name, &Name); 3] = [
    (field::NEXT_BANC, map::HYRULE_FIELD_CHILD.name()),
    (field::NEXT_START_POS, field::HYRULE_FIELD_FROM_LAKE_HYLIA),
    (
        field::BOOT_EVENT_NAME,
        scene::SY_BANC_CHANGE_ARRIVE_HYRULE_FIELD_03_LAND.name(),
    ),
];
const DUCKING: (&ActorName, &EntryName) = (
    actor::SOUND_SYSTEM_ACTOR,
    entry::EVENT_SOUND_REQUEST_DUCKING,
);
/// Set with the owl's played flags: he waits for Link to talk otherwise.
pub(super) const OWL_FLAGS: [&FlagName; 1] = [flag::NPC_LAKE_HRL_0010_JUST_BEFORE_TALK];
/// Each owl's flow and the line he says after Link says yes, which his skip
/// steps over: "Hoo-hooo! Off we go!" at the lake, "come near, and grab hold
/// of my talons" on the summit. The offer carries the yes/no prompt itself,
/// so the choice runs straight into the fade to black.
pub(super) fn owl_yes() -> [(&'static Name, String); 2] {
    let line = |file: &Name, label: &Name| format!("{}/{file}:{label}", field::EVENT_FLOW_MSG);
    [
        (
            actor::NPC_KAEPORA_LAKE_HYLIA.flow(),
            line(scene::LAKE_HRL_0010, field::LAKE_HRL_0010_0006),
        ),
        (
            actor::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL.flow(),
            line(
                actor::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL.flow(),
                field::TALK_05,
            ),
        ),
    ]
}
/// Meeting the Great Deku Tree: his talk, then his mouth opening, which
/// moves the forest quest on. An event spot in front of him starts both
/// through `GREAT_DEKU_FLOW`, once Mido has let Link by.
pub(super) const GREAT_DEKU: [&FlowName; 2] = [scene::KOKIRI_0070, scene::KOKIRI_0075];
const GREAT_DEKU_FLOW: &FlowName = flow::MEET_DEKU_TREE;
/// What the spot does around the scenes, each with how often: it stops
/// Link, fades out, puts his sword away and stops the music, then fades
/// out again between the two, all for scenes that no longer play. The
/// scenes fade back in as they end, so `wrapper` finds no fade-in to pair
/// these fades with and leaves them.
const GREAT_DEKU_WRAPPER: [(&ActorName, &EntryName, usize); 4] = [
    (actor::PLAYER_EVENT, entry::EVENT_PLAYER_SLOW_WALK_STOP, 1),
    (actor::UI_SYSTEM_ACTOR, entry::EVENT_EVENT_FADE_OUT, 2),
    (actor::PLAYER_EVENT, entry::EVENT_PLAYER_UNEQUIP, 1),
    (
        actor::SOUND_SYSTEM_ACTOR,
        entry::EVENT_TRIGGER_STOP_IN_GAME_BGM,
        1,
    ),
];

/// The meeting is cut where the spot plays it: each scene becomes its
/// played flag, then what it leaves (the open mouth and both quests'
/// steps), and its wrapper goes. Until Link walks up, the quest stays
/// where Mido moves it, so Mido still asks for the sword and shield.
pub(super) fn great_deku(all: &Flows, out: &mut Rewrites) -> Result<()> {
    let copies = (GREAT_DEKU.iter())
        .map(|s| crate::cut::copies(all, s, &[]).map_err(|why| anyhow::anyhow!("{s} {why}")))
        .collect::<Result<Vec<_>>>()?;
    out.edit(GREAT_DEKU_FLOW, |f| {
        for (scene, copies) in GREAT_DEKU.iter().zip(&copies) {
            crate::cut::swap(f, scene, copies)?;
        }
        for (actor, action, times) in GREAT_DEKU_WRAPPER {
            let at: Vec<u16> = (flows::events(f, (actor, action)).into_iter())
                .map(|e| e.0)
                .collect();
            ensure!(
                at.len() == times,
                "{GREAT_DEKU_FLOW} runs {action} {} times, not {times}",
                at.len()
            );
            for e in at {
                crate::prune::remove(f, e)?;
            }
        }
        Ok(())
    })
}

/// Saria's farewell, cut whole (Saria's gift spec, 2026-12-12): crossing
/// the bridge either way gives the gift in a get window, and Link walks on.
/// The entry keeps its event start, then sets the wave's and the gift's
/// played flags where the scenes played, and the gift's grant follows its
/// flag (`gifts`, #910). Its music stop, Link's stop, Saria, her fairy and
/// Navi warped in beside him, the ducking, the fades and the map change
/// never run: the map change threw Link back into the field when he
/// crossed from there. The field's first arrival it booted comes through
/// the forest's own door instead ([`bridge_door`]). The evening sky that
/// arrival's scene plays under is still asked for, but only while the
/// field's first entry hasn't run, so a crossing from the field never
/// leaves it set.
pub(super) fn bridge(out: &mut Rewrites) -> Result<()> {
    out.edit(BRIDGE, |f| {
        let wave = swapped(f, SARIA_WAVE)?;
        let gift = swapped(f, SARIA_GIFT)?;
        let sky = (flows::reachable_from(f, Some(gift)).into_iter())
            .filter(|&e| sets(f, e, flag::HYRULE_FIELD_CHANGE_ENV))
            .collect::<Vec<_>>();
        let [sky] = sky[..] else {
            bail!("{BRIDGE} doesn't set the field's evening sky once after the gift");
        };
        let start = event_start(f, wave)?;
        f.link(Link::Next(start), Some(wave))?;
        f.link(Link::Next(wave), Some(gift))?;
        f.link(Link::Next(sky), None)?;
        let mut clear = f.events[sky as usize].kind.clone();
        flows::set(
            flows::params_mut(&mut clear),
            field::VALUE,
            Value::Bool(vec![false]),
        )?;
        let clear = f.push(clear);
        let bools = flows::Bools::load(f)?;
        let entered = flows::string(flag::HYRULE_FIELD_ARRIVE_ENTRANCE);
        let ask = bools.ask(f, entered, clear, sky)?;
        f.link(Link::Next(gift), Some(ask))
    })
}

/// Swap `scene`'s one transition on the bridge for its played flag, and
/// return the set.
fn swapped(f: &mut Flowchart, scene: &FlowName) -> Result<u16> {
    arrivals::swap(f, scene, &played_flag(scene))?;
    match gifts::scene_marks(f, scene).1[..] {
        [at] => Ok(at),
        _ => bail!("{BRIDGE} doesn't set {scene}'s flag once"),
    }
}

/// Whether event `e` sets GameData `name`.
fn sets(f: &Flowchart, e: u16, name: &FlagName) -> bool {
    flows::running(f, flows::SET_BOOL).contains(&e)
        && flows::params_of(&f.events[e as usize].kind)
            .and_then(|p| flows::param(p, flows::GAME_DATA))
            == Some(name.get())
}

/// The actions that start Link's part in the bridge's event, which the
/// entry runs first.
const STARTS: [&EntryName; 2] = [
    entry::EVENT_TRIGGER_PLAYER_EVENT_START_WITH_DRAWN,
    entry::EVENT_TRIGGER_PLAYER_EVENT_START_WITH_ROLLING,
];

/// The last of the event starts the entry that runs event `at` opens on.
fn event_start(f: &Flowchart, at: u16) -> Result<u16> {
    let main = (f.entry_points.iter())
        .map(|e| e.main)
        .find(|&m| flows::reachable_from(f, m).contains(&at))
        .flatten()
        .with_context(|| format!("no entry of {BRIDGE} runs #{at}"))?;
    let mut last = None;
    let mut e = Some(main);
    while let Some(i) = e {
        let EventKind::Action {
            actor,
            action,
            next,
            ..
        } = &f.events[i as usize].kind
        else {
            break;
        };
        let actor = f.actor_of(*actor);
        let starts = actor.name == actor::PLAYER_EVENT.get()
            && STARTS
                .iter()
                .any(|s| actor.actions[*action as usize] == **s);
        if !starts {
            break;
        }
        (last, e) = (Some(i), *next);
    }
    last.with_context(|| format!("{BRIDGE}'s farewell doesn't start Link's part first"))
}

/// The forest's door into the field, its child copy: the placement, its
/// area and its name.
const BRIDGE_DOOR: (Placement, &AreaName, &Name) = (
    Placement::LWBridgeToFieldChildDoor,
    area::KOKIRI_FOREST,
    field::LOST_WOOD_BRIDGE_FRONT_OF_HYRULE_FIELD,
);

/// The Saria skip's edits to the forest's door into the field: its first
/// use boots the field's arrival the bridge's map change did, with its
/// first-visit setup, Navi's ocarina guide and the field skip's copy
/// ([`field_entry`]), and its plain arrival after.
pub(super) fn bridge_door() -> Vec<String> {
    arrivals::first(BRIDGE_DOOR.0.hash(), FIELD_ARRIVE.1)
}

/// [`bridge_door`] in the door table, so a shuffled door that leads to
/// the field's bridge landing boots that arrival the first time instead.
pub(super) fn bridge_landing(table: &mut Table) -> Result<()> {
    let (_, from, name) = BRIDGE_DOOR;
    let i = (table.door_named(from, name))
        .with_context(|| format!("no door {from}/{name} in the table"))?;
    table.first_arrival(i, FIELD_ARRIVE.1);
    Ok(())
}

/// The Master Sword's discovery, walking up to the pedestal as child: an
/// area starts it until its scene's played flag is set, and all it leaves
/// is that flag and the light shaft over the pedestal gone. Both set at a
/// new game, it never starts, so Link isn't stopped for it (#910).
pub(super) const SWORD: &FlowName = scene::TIME_TEMPLE_0020;
pub(super) fn sword_flags() -> [String; 2] {
    [
        played_set(SWORD),
        format!(
            "{}=true",
            flag::MARKET_CHILD_TIME_TEMPLE_DELETE_LIGHT_SHAFT_FIRST_TIME_00
        ),
    ]
}

/// The Master Sword's first pull as child: the scene that raises the sword and
/// opens its get window. Nothing reads its played flag and the pull goes on
/// without it, so it's swapped for the flag where it played. The gifts show
/// the window as Link wakes instead (`gifts::pedestal`).
pub(super) const SWORD_DRAW: &FlowName = scene::TIME_TEMPLE_0030;

/// Death Mountain erupting on the way up the trail, the child's scene then
/// the adult's two. The map starts each and listens to it for when to drop
/// its first rock, so none is cut. Their flags and [`ROCKS`] all set at a
/// new game, no scene starts, and the rocks and the sky over them are as
/// they'd be after it (#1813).
pub(super) const ERUPTIONS: [&FlowName; 3] = [
    scene::DEATH_MT_TRAIL_0005,
    scene::DEATH_MT_TRAIL_0006,
    scene::DEATH_MT_TRAIL_0007,
];
/// What the maps set as an eruption plays: it started, its first rock fell,
/// and for the adult, it ended.
const ROCKS: [&FlagName; 5] = [
    flag::MOUNTAIN_TRAIL_CHILD_FALLING_ROCK_DEMO_ACTIVATED,
    flag::MOUNTAIN_TRAIL_CHILD_DROP_FIRST_FALLING_ROCK,
    flag::MOUNTAIN_TRAIL_ADULT_FALLING_ROCK_DEMO_ACTIVATED,
    flag::MOUNTAIN_TRAIL_ADULT_DROP_FIRST_FALLING_ROCK,
    flag::MOUNTAIN_TRAIL_ADULT_FALLING_ROCK_DEMO_ENDED,
];
/// [`ROCKS`], set. The scenes' own flags are set as any skipped scene's.
pub(super) fn rock_flags() -> impl Iterator<Item = String> {
    ROCKS.iter().map(|f| format!("{f}=true"))
}

/// The field's first entry, which a line past the bridge starts until the
/// owl's scene there is played. It sets the clock where the field's
/// arrival scene played: in sight once the scene is skipped, the sky
/// snapped from the bridge's evening to the morning, and the line's event
/// stopped Link for a moment as he crossed it (#910).
///
/// The map change off the bridge, and only it, boots an arrival of its
/// own. With the arrival scene skipped, that arrival starts with a copy of
/// the entry's events up to the sky's rebuild, run under the loading fade.
/// With the owl's scene skipped too (`whole`), the rest follows before the
/// arrival's autosave: the owl's played flag among them, so the line never
/// starts the entry, and its quest step, Navi's line and guide screen come
/// with the arrival. Without the owl's skip the copy stops at the sky,
/// and with a scene still playing before the sky there's nothing to copy.
/// What `caller` keeps changes nothing.
pub(super) fn field_entry(out: &mut Rewrites, caller: &str, whole: bool) -> Result<()> {
    let vanilla = flows::load(out.romfs(), caller)?.with_context(|| format!("no {caller}"))?;
    let [arrives] = gifts::scene_marks(&vanilla, FIELD_ARRIVAL).0[..] else {
        bail!("{caller} doesn't play {FIELD_ARRIVAL} once");
    };
    let from = out.flow(caller)?;
    let main = (from.entry_points.iter())
        .map(|e| e.main)
        .find(|&m| flows::reachable_from(&from, m).contains(&arrives))
        .flatten()
        .with_context(|| format!("no entry of {caller} plays {FIELD_ARRIVAL}"))?;
    let (mut clock, mut rest, mut sky) = (Vec::new(), Vec::new(), false);
    let mut at = Some(main);
    while let Some(e) = at {
        ensure!(
            clock.len() + rest.len() < ENTRY_LEN,
            "{caller} runs on past #{e}"
        );
        let kind = &from.events[e as usize].kind;
        let copy = match kind {
            EventKind::Action {
                actor,
                action,
                params,
                next,
            } => {
                at = *next;
                let actor = from.actor_of(*actor);
                let action = &actor.actions[*action as usize];
                if action == TRANSITION {
                    // A scene still plays before the sky's rebuild (the
                    // field's own scenes left on): the field's clock is set
                    // out of sight already.
                    ensure!(!sky, "{caller} still plays a scene at #{e}");
                    return Ok(());
                }
                let rebuilds = action == entry::EVENT_REBUILD_CONDITION_ENV_TIME_PALETTE;
                let kept = !LEFT.iter().any(|a| actor.name == a.get());
                let copy = kept.then(|| Effect::Action {
                    actor: actor.clone(),
                    action: action.clone(),
                    params: params.clone(),
                });
                if rebuilds {
                    clock.extend(copy);
                    sky = true;
                    if !whole {
                        break;
                    }
                    continue;
                }
                copy
            }
            EventKind::SubFlow {
                next,
                params,
                flowchart,
                entry_point,
            } if !flowchart.is_empty() => {
                at = *next;
                Some(Effect::Call {
                    flowchart: flowchart.clone(),
                    entry_point: entry_point.clone(),
                    params: params.clone(),
                })
            }
            EventKind::Fork { join, .. } => {
                at = Some(*join);
                None
            }
            EventKind::Join { next } => {
                at = *next;
                None
            }
            _ => bail!("{caller} branches or calls itself at #{e}"),
        };
        if sky {
            rest.extend(copy)
        } else {
            clock.extend(copy)
        }
    }
    ensure!(sky, "{caller} never rebuilds the sky");
    out.edit(FIELD_ARRIVE.0, |f| {
        let main = Some(f.start(FIELD_ARRIVE.1)?);
        if whole {
            // Its own chain's save, after the loading fade has lifted, not
            // the one in the entry it calls first.
            let saves = flows::running(f, SAVE);
            let mut at = main;
            let save = loop {
                let e = at.with_context(|| format!("{} never saves", FIELD_ARRIVE.1))?;
                if saves.contains(&e) {
                    break e;
                }
                at = flows::next_of(&f.events[e as usize].kind)
                    .with_context(|| format!("{} branches at #{e}", FIELD_ARRIVE.1))?;
            };
            let links = f.links_to(save);
            let first = crate::cut::chain(f, &rest, Some(save), |f, e| e.event(f));
            f.link_all(links, first)?;
        }
        let first = crate::cut::chain(f, &clock, main, |f, e| e.event(f));
        f.set_start(FIELD_ARRIVE.1, first)
    })
}

/// The bridge's arrival in the field: its flow and entry.
const FIELD_ARRIVE: (&FlowName, &FlowName) = (
    scene::SY_BANC_CHANGE_ARRIVE,
    scene::SY_BANC_CHANGE_ARRIVE_HYRULE_FIELD,
);
/// The actors whose events the copy leaves behind: Link's and the camera's,
/// which the arrival holds itself, and the music's, which the field's map
/// plays.
const LEFT: [&ActorName; 3] = [
    actor::PLAYER_EVENT,
    actor::EVENT_CAMERA,
    actor::SOUND_SYSTEM_ACTOR,
];
const SAVE: (&ActorName, &EntryName) = (
    actor::GAME_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_REQUEST_AUTO_SAVE,
);
/// How many events the field's first entry may run to.
const ENTRY_LEN: usize = 40;

/// The lake owl's ride, flown as a map change the way the summit owl's is:
/// his landing's transition becomes a copy of the summit's change, aimed at
/// the field's start where the landing set Link down ([`LAKE_RIDE_TO`]),
/// and the ducking only the landing released is never asked for (#910).
pub(crate) fn lake_ride(out: &mut Rewrites) -> Result<()> {
    let summit = out.flow(actor::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL.flow())?;
    let banc = flows::only(&summit, BANC_CHANGE)?;
    let model = flows::model(&summit, BANC_CHANGE, banc)?;
    let mut params = model.params.clone();
    for (key, to) in LAKE_RIDE_TO {
        flows::set(&mut params, key, flows::string(to))?;
    }
    out.edit(actor::NPC_KAEPORA_LAKE_HYLIA.flow(), |f| {
        let lands = f.matching(|e| transition(f, e) == Some(&**OWL_RIDES[0]));
        let at = flows::one(f, lands, "landings")?;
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
pub(super) fn silent_yes(out: &mut Rewrites) -> Result<()> {
    for (name, line) in owl_yes() {
        out.edit(name, |f| {
            let said = flows::talking(f, |id| id == line);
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
    use crate::cutscenes::skip;
    use crate::events::Flows;
    use crate::flags::PLAYED;
    use ounce_romfs::Romfs;

    use crate::settings::{NewGame, Setting, Skip, Skips, Words};
    use oot_api::{GetStoneOfForest, MeetDekuTree};
    use ounce_formats::Flowchart;
    use std::collections::BTreeSet;

    /// The bridge's arrival in the field starts on the clock the field's
    /// first entry sets, under the loading fade, so the sky doesn't snap
    /// once Link can see it, and ends on the rest of that entry before its
    /// save, the owl's flag among it, so the line past the bridge never
    /// stops Link to run it (#910).
    #[test]
    fn the_bridges_arrival_runs_the_fields_first_entry() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (out, _) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &Skips::every()).unwrap();
        let (name, entry) = FIELD_ARRIVE;
        let f = Flowchart::parse(&out[&flows::rel(name)]).unwrap().unwrap();
        let vanilla = flows::load(&romfs, name).unwrap().unwrap();
        let main = |f: &Flowchart| f.entry(entry).unwrap().main;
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
        assert!(ran.iter().any(|a| a == entry::EVENT_TRIGGER_SET_TIME.get()));
        assert_eq!(
            ran.last().map(|a| a.as_str()),
            Some(entry::EVENT_REBUILD_CONDITION_ENV_TIME_PALETTE.get())
        );
        // The rest: added before the arrival's own save, Link's, the
        // camera's and the music's events left behind.
        let added = &f.events[vanilla.events.len()..];
        let actions: Vec<&str> = (added.iter())
            .filter_map(|e| match &e.kind {
                EventKind::Action { actor, action, .. } => {
                    let actor = f.actor_of(*actor);
                    assert!(
                        !LEFT.iter().any(|a| actor.name == a.get()),
                        "{}",
                        actor.name
                    );
                    Some(actor.actions[*action as usize].as_str())
                }
                _ => None,
            })
            .collect();
        assert!(actions.contains(&entry::EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP.get()));
        let owl = format!(
            r#"{}="{PLAYED}.{}" Index=-1 Value=true"#,
            field::GAME_DATA_NAME,
            scene::HRL_FIELD_0010
        );
        let render = flows::render(&f);
        let set: usize = (render.lines())
            .find(|l| l.starts_with('#') && l.contains(&owl))
            .and_then(|l| l[1..].split(' ').next()?.parse().ok())
            .expect("the arrival sets the owl's flag");
        let saves = flows::running(&f, SAVE);
        let EventKind::Action { next, .. } = f.events[set].kind else {
            panic!("the owl's flag isn't an action");
        };
        let mut at = next;
        while let Some(e) = at.filter(|e| !saves.contains(e)) {
            at = flows::next_of(&f.events[e as usize].kind)
                .unwrap_or_else(|| panic!("#{e} branches before the save"));
        }
        assert!(
            at.is_some_and(|e| saves.contains(&e)),
            "the owl's flag runs into the arrival's save"
        );
        // Without the owl's skip the line still runs his scene, and with
        // the field's own scenes left on the arrival is left alone.
        let owl_left = Skips {
            owl: false,
            ..Skips::every()
        };
        let only = Skips {
            arrivals: true,
            ..Default::default()
        };
        for skips in [owl_left, only] {
            let flows = Flows::shared(&romfs).unwrap();
            let (out, _) = skip(&romfs, &flows, &skips).unwrap();
            if let Some(bytes) = out.get(&flows::rel(name)) {
                let f = Flowchart::parse(bytes).unwrap().unwrap();
                assert!(!flows::render(&f).contains(&owl), "{skips:?}");
            }
        }
    }

    /// The sword's discovery never starts: its played flag and the light
    /// shaft's are set at a new game.
    #[test]
    fn the_swords_discovery_is_flagged_at_new_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (_, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &Skips::every()).unwrap();
        for flag in sword_flags() {
            assert!(flags.contains(&flag), "{flag} not in {flags:?}");
        }
        let (_, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &Skips::default()).unwrap();
        assert!(!flags.iter().any(|f| f.contains(SWORD.get())));
    }

    #[test]
    fn the_eruptions_never_start_and_leave_the_rocks_falling() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let set: Vec<String> = (ERUPTIONS.iter().map(|n| played_set(n)))
            .chain(rock_flags())
            .collect();
        let mut without = Skips::every();
        assert!(without.areas.remove(&Skip::DeathMountain));
        for (skips, skipped) in [(Skips::every(), true), (without, false)] {
            let (_, flags) = skip(&romfs, &all, &skips).unwrap();
            for flag in &set {
                assert_eq!(flags.contains(flag), skipped, "{flag}");
            }
        }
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
        let (out, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &skips).unwrap();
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
        let lake = parsed(actor::NPC_KAEPORA_LAKE_HYLIA.flow());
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
            !flags.iter().any(|f| f.contains(scene::LAKE_HRL_0011.get())),
            "{flags:?}"
        );
        // The summit's ride moves Link through his flow's own map change,
        // which the relink leaves reachable.
        let summit = parsed(actor::NPC_KAEPORA_DEATH_MOUNTAIN_TRAIL.flow());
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
            let said = flows::talking(&f, |id| id == line);
            assert!(!said.is_empty(), "{name} never says {line}");
            for at in said {
                assert!(f.links_to(at).is_empty(), "{name} still runs event {at}");
            }
        }
    }

    /// The bridge's farewell entry as `skips` writes it, or vanilla when
    /// they leave the flow alone, and the events that entry runs.
    fn farewell(romfs: &Romfs, skips: &Skips) -> (Flowchart, BTreeSet<u16>) {
        let (out, _) = skip(romfs, &Flows::shared(romfs).unwrap(), skips).unwrap();
        let f = match out.get(&flows::rel(BRIDGE)) {
            Some(data) => Flowchart::parse(data).unwrap().unwrap(),
            None => flows::load(romfs, BRIDGE).unwrap().unwrap(),
        };
        let vanilla = flows::load(romfs, BRIDGE).unwrap().unwrap();
        let [wave] = gifts::scene_marks(&vanilla, SARIA_WAVE).0[..] else {
            panic!("the bridge plays her wave other than once");
        };
        let name = &vanilla.events[wave as usize].name;
        let wave = (f.events.iter()).position(|e| &e.name == name).unwrap() as u16;
        let runs = (f.entry_points.iter())
            .map(|e| flows::reachable_from(&f, e.main))
            .find(|r| r.contains(&wave))
            .unwrap();
        (f, runs)
    }

    #[test]
    fn saria_gives_her_gift_on_the_bridge_and_leaves_link_where_he_stands() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let skips = Skips {
            saria: true,
            ..Default::default()
        };
        let (f, runs) = farewell(&romfs, &skips);
        let rendered = flows::render(&f);
        // Neither scene plays: each sets its played flag on the bridge, the
        // gift's grant after its own (`gifts` tests the grant).
        for scene in [SARIA_WAVE, SARIA_GIFT] {
            assert!(!rendered.contains(&format!(r#"{}="{scene}""#, field::EVENT_NAME)));
            assert!(rendered.contains(&format!(
                r#"{}="{PLAYED}.{scene}" Index=-1 Value=true"#,
                field::GAME_DATA_NAME
            )));
        }
        // Link's part starts, flags are set and one Bool is asked: no music
        // stop, no stop, nobody warped in, no ducking, no fade and no map
        // change.
        let bools = flows::running(&f, flows::SET_BOOL);
        let mut asks = vec![];
        for &e in &runs {
            match &f.events[e as usize].kind {
                EventKind::Action { actor, action, .. } => {
                    let actor = f.actor_of(*actor);
                    let action = &actor.actions[*action as usize];
                    let starts = actor.name == actor::PLAYER_EVENT.get()
                        && STARTS.iter().any(|s| action == s.get());
                    assert!(starts || bools.contains(&e), "the farewell runs {action}");
                }
                EventKind::Switch { cases, .. } => asks.push((e, cases.clone())),
                other => panic!("the farewell runs {other:?} at #{e}"),
            }
        }
        // The evening sky is asked for only while the field's first entry
        // hasn't run, and cleared once it has.
        let [(ask, cases)] = &asks[..] else {
            panic!("the farewell asks {asks:?}");
        };
        let params = flows::params_of(&f.events[*ask as usize].kind).unwrap();
        assert_eq!(
            flows::param(params, flows::GAME_DATA),
            Some(flag::HYRULE_FIELD_ARRIVE_ENTRANCE.get())
        );
        let value = |case: usize| {
            let e = cases[case].1;
            assert!(sets(&f, e, flag::HYRULE_FIELD_CHANGE_ENV));
            assert_eq!(f.next(e), None, "the farewell runs on past the sky");
            flows::value(flows::held_at(&f, e, field::VALUE).unwrap())
        };
        assert_eq!([value(0), value(1)], ["false", "true"]);
    }

    #[test]
    fn with_the_saria_skip_off_the_farewell_plays_as_vanilla() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let skips = Skips {
            saria: false,
            ..Skips::every()
        };
        let (f, runs) = farewell(&romfs, &skips);
        let (vanilla, vanilla_runs) = farewell(&romfs, &Skips::default());
        let render = |f: &Flowchart, runs: &BTreeSet<u16>| -> Vec<String> {
            let lines = flows::render(f);
            let lines: Vec<&str> = lines.lines().collect();
            runs.iter()
                .map(|e| {
                    let at = format!("#{e} ");
                    lines
                        .iter()
                        .find(|l| l.starts_with(&at))
                        .unwrap()
                        .to_string()
                })
                .collect()
        };
        assert_eq!(render(&f, &runs), render(&vanilla, &vanilla_runs));
    }

    #[test]
    fn the_forest_door_boots_the_fields_first_arrival_past_sarias_bridge() {
        needs_names!();
        let skipped = NewGame {
            skips: Skips {
                saria: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let away = NewGame {
            on: Words::of([Setting::NpcSoulsStory]),
            ..Default::default()
        };
        let (door, arrival) = (BRIDGE_DOOR.0.hash(), FIELD_ARRIVE.1);
        use crate::checks::DYNAMIC;
        let first = [
            format!("{door}.{DYNAMIC}.{}={arrival}", field::INIT_EVENT_NAME),
            format!(
                "{door}.{DYNAMIC}.{}={}",
                field::INIT_EVENT_FLAG,
                played_flag(arrival)
            ),
        ];
        for game in [skipped, away] {
            assert_eq!(crate::cutscenes::fields(&game), first);
        }
        assert!(crate::cutscenes::fields(&NewGame::default()).is_empty());
    }

    /// The meeting's spot, as a seed with the Great Deku Tree skip writes
    /// it once every skip's wrapper is gone.
    fn meeting(romfs: &Romfs, great_deku: bool) -> String {
        let all = Flows::shared(romfs).unwrap();
        let skips = Skips {
            great_deku,
            ..Default::default()
        };
        let (mut out, _) = skip(romfs, &all, &skips).unwrap();
        crate::wrapper::pass(&all, &mut out).unwrap();
        match out.get(&flows::rel(GREAT_DEKU_FLOW)) {
            Some(data) => flows::render(&Flowchart::parse(data).unwrap().unwrap()),
            None => flows::render(&flows::load(romfs, GREAT_DEKU_FLOW).unwrap().unwrap()),
        }
    }

    /// The events reachable from the spot's entry, rendered.
    fn reached(rendered: &str) -> Vec<&str> {
        let lines: Vec<&str> = rendered.lines().collect();
        let mut todo = vec![lines.iter().find(|l| l.starts_with("entry ")).unwrap()];
        let mut out = Vec::new();
        while let Some(l) = todo.pop() {
            for to in l
                .split('#')
                .skip(1)
                .filter_map(|t| t.split(|c: char| !c.is_ascii_digit()).next())
            {
                let at = format!("#{to} ");
                if let Some(e) = lines.iter().find(|l| l.starts_with(&at))
                    && !out.contains(e)
                {
                    out.push(e);
                    todo.push(e);
                }
            }
        }
        out
    }

    #[test]
    fn the_great_deku_tree_meeting_is_cut_where_its_spot_plays_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let cut = meeting(&romfs, true);
        let ran = reached(&cut).join("\n");
        for gone in [
            TRANSITION.get(),
            entry::EVENT_EVENT_FADE_OUT.get(),
            entry::EVENT_PLAYER_SLOW_WALK_STOP.get(),
            entry::EVENT_PLAYER_UNEQUIP.get(),
            entry::EVENT_TRIGGER_STOP_IN_GAME_BGM.get(),
        ] {
            assert!(!ran.contains(gone), "{gone} still runs:\n{ran}");
        }
        for set in [
            played_flag(scene::KOKIRI_0070),
            played_flag(scene::KOKIRI_0075),
            flag::KOKIRI_FOREST_MEET_DEKU_TREE_OPEN_DEKU_TREE_MOUTH.to_string(),
        ] {
            assert!(ran.contains(&format!("\"{set}\"")), "{set} unset:\n{ran}");
        }
        for step in [MeetDekuTree::Complete, GetStoneOfForest::GoInside] {
            let (quest, step) = crate::steps::named(step);
            let moved = ran
                .lines()
                .any(|l| l.contains(&format!("\"{quest}\"")) && l.contains(&format!("\"{step}\"")));
            assert!(moved, "{quest} not moved to {step}:\n{ran}");
        }
        // With the skip off the spot plays the meeting as vanilla.
        let vanilla = meeting(&romfs, false);
        assert!(vanilla.contains(scene::KOKIRI_0075.get()));
        assert_eq!(
            vanilla,
            flows::render(&flows::load(&romfs, GREAT_DEKU_FLOW).unwrap().unwrap())
        );
    }

    /// No new game starts with the meeting's quest past Mido's release
    /// while he still blocks: past it he talks as if he had let Link by,
    /// and never ends his blocking.
    #[test]
    fn no_new_game_has_mido_blocking_past_his_release() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::presets::{MIDO_LET_BY, forest, forest_progress};
        use crate::settings::OpenForest::{Closed, ExitOnly, Open};
        let all = Flows::shared(&romfs).unwrap();
        let past = [MIDO_LET_BY, MeetDekuTree::Complete].map(crate::steps::saving);
        let let_by = format!(
            "{}=false",
            flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_CHILD_BLOCKER
        );
        for great_deku in [false, true] {
            let skips = Skips {
                great_deku,
                ..Default::default()
            };
            let (_, flags) = skip(&romfs, &all, &skips).unwrap();
            for pick in [Closed, ExitOnly, Open] {
                for presets in [vec![], vec![Setting::AdultDekuTree]] {
                    let mut edits = flags.clone();
                    edits.extend(forest(pick));
                    edits.extend(crate::presets::expand(&presets, &[]));
                    let progress = crate::presets::progress(&presets);
                    let progress = [progress, forest_progress(pick)].concat();
                    edits.extend(progress.iter().map(|(c, s)| crate::steps::at(c, s)));
                    let moved = edits.iter().any(|e| past.contains(e));
                    assert!(
                        !moved || edits.contains(&let_by),
                        "{skips:?} {pick:?} {presets:?}"
                    );
                }
            }
        }
    }
}
