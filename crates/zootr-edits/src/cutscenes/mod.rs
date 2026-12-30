//! Cutscene skips. A cutscene is a `Dm_*` event. One that only shows
//! something is skipped two ways: every flow event that starts it is pointed
//! past it, and its played flag is set from the start, so the map doesn't
//! start it either. See `docs/research/cutscenes.md`.

mod catalogue;
mod clock;
mod king_zora;
mod named;

pub use catalogue::{Catalogue, Cutscene, Tier};
use clock::*;
pub(crate) use named::lake_ride;
use named::*;

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, EventKind, Flowchart, Link, Value, murmur3, relink};
use ounce_romfs::Romfs;

use crate::events::{Flows, scene_rest};
use crate::flags::{PLAYED, played_flag, played_name};
use crate::flows::{self, BANC_CHANGE, Rewrites};
use crate::gamedata::GameData;
use crate::known::ours::name;
use crate::known::{ActorName, EntryName, FlowName, actor, entry, field, flow, scene};
use crate::settings::skip::{AREAS, WHOLE};
use crate::settings::{NewGame, Skip, Skips};
use crate::{arrivals, checks, cut, fountain, gifts, living};

/// Area intros whose one change is a warp that walks Link in from the door,
/// where he stands anyway. Skipped with their area.
const POSED: [&FlowName; 1] = [scene::TIME_TEMPLE_0000];
/// Map actors whose read of a played flag is only the area intro's "once"
/// guard: the entrance that boots the intro on the way in, and the area name
/// banner, held back until the intro has played.
const INTRO_GUARDS: [&ActorName; 2] = [arrivals::ENTRANCE, actor::LOCATION_AREA];

/// Skipped cutscenes whose played flag gates a map trigger that starts a flow
/// doing more than play them: `scene::HRL_FIELD_0010` is the end of the
/// field's flow that goes to the castle, which clears the field's first-visit
/// sky, and `scene::TIME_TEMPLE_0020` the end of the Door of Time's discovery
/// flow, which finds the Master Sword. A new game that sets their flag stops
/// the trigger, and that whole flow with it. So each transition to one sets
/// the flag instead, where the cutscene would have ended.
/// `scene::TIME_TEMPLE_0040`, the first pull, is the same in a flow: set at
/// the start, its flag sent every pull of a closed door's sword to the plain
/// swap, past Rauru and the sword's grant. `scene::TIME_TEMPLE_0010`, the
/// door opening, too: the song's flow ends before opening it once its flag
/// is set.
const FLAG_AT_END: [&FlowName; 4] = [
    scene::HRL_FIELD_0010,
    scene::TIME_TEMPLE_0010,
    scene::TIME_TEMPLE_0020,
    scene::TIME_TEMPLE_0040,
];
/// Meeting Zelda in the castle courtyard, which the castle's meet-Zelda flow
/// chains five scene changes for. Any one skipped, or the movie among them
/// left, froze the game on a white screen, and the third, `0050`, is where
/// her letter is granted. So crossing her trigger skips the whole chain with
/// the castle's skips, each transition setting its played flag where it was
/// (see `FLAG_AT_END`), and the letter is granted at `0050`'s flag, see
/// `gifts`. The rest of the flow stays: her warp, both quest steps, the fades.
pub(crate) const ZELDA: [&FlowName; 5] = [
    scene::HRL_CASTLE_0030,
    scene::HRL_CASTLE_0035,
    scene::HRL_CASTLE_0045,
    scene::HRL_CASTLE_0050,
    scene::HRL_CASTLE_0060,
];
/// The Great Deku Tree's death, which the dungeon exit's flow chains on
/// Link's way back to the forest after Queen Gohma. A pre-rendered movie is
/// among them, so like `ZELDA` the chain is swapped whole with the forest's
/// skips, each transition setting its played flag where it was, and
/// Kokiri's Emerald (or its shuffled item), granted in `0130`, follows that
/// scene's flag, see `gifts` (#1304).
pub(crate) const DEKU_DEATH: [&FlowName; 5] = [
    scene::KOKIRI_0080,
    scene::KOKIRI_0095,
    scene::KOKIRI_0090,
    scene::KOKIRI_0130,
    scene::KOKIRI_0140,
];
/// Impa's lullaby, which `DoorOfTime` starts when Link talks to her: the
/// scene, then her talk, then the banc change out to the field, whose boot
/// event plays her escort. Crossing her gives the check and the banc change
/// and nothing else. The scene's transition becomes its played flag, the
/// grant goes right after it, see `gifts`, then comes `BANC_CHANGE`. The
/// escort's transition becomes its flag too, so the quest steps after it run.
pub(crate) const IMPA: [&FlowName; 2] = [scene::MELODY_GET_ZELDA, scene::HRL_FIELD_0020];
/// Scenes a cleared dungeon's blue warp lands on, King Dodongo's and
/// Volvagia's. The warp goes out white and always plays (`cut::KEPT`), and
/// nothing after these in the flow brings the picture back, so a fade-in
/// follows each one's flag.
const WHITED: [&FlowName; 2] = [scene::DEATH_MT_TRAIL_0027, scene::DEATH_MT_CRATER_0010];
const IMPA_SCENE: &FlowName = IMPA[0];
const IMPA_BOOT: &FlowName = flow::HYRULE_FIELD_DOOR_OF_TIME_SEND_OFF;
/// The field's arrival, started by the flow that goes to the castle. It sets the
/// clock, which the clock's start needs, so skipping it sets the time it ends
/// on: the 7:30 it eases to, and the owl's cutscene sets again.
const FIELD_ARRIVAL: &FlowName = scene::HRL_FIELD_0000;
const FIELD_ARRIVAL_TIME: [i32; 2] = [7, 30];
/// The owl's scene on the field's first entry, whose played flag stops the
/// line past the bridge starting that entry.
const FIELD_OWL: &FlowName = scene::HRL_FIELD_0010;
const WORLD: (&ActorName, &EntryName) = (
    actor::EVENT_WORLD_MANAGER_CONTROLLER,
    entry::EVENT_TRIGGER_SET_TIME,
);

pub(crate) const TRANSITION: &EntryName = entry::EVENT_TRANSITION;
pub(crate) const SKIPPED: &EntryName = entry::EVENT_QUERY_IS_EVENT_SKIPED_MOST_RECENT;
/// What [`SKIPPED`] answers for a scene that played to its end, and for one
/// that was skipped.
pub(crate) const PLAYED_OUT: u32 = 0;
pub(crate) const CUT_SHORT: u32 = 1;
/// `name`'s played flag, set, as a new-game flag.
pub fn played_set(name: &str) -> String {
    format!("{}=true", played_flag(name))
}

/// Whether one of the skips above handles `name` by itself, which the cut of
/// the other story scenes leaves alone.
pub(crate) fn owned(name: &str) -> bool {
    let groups: [&[&FlowName]; 12] = [
        &INTRO,
        &SARIA,
        &OWL,
        &OWL_RIDES,
        &POSED,
        &FLAG_AT_END,
        &ZELDA,
        &DEKU_DEATH,
        &IMPA,
        &GREAT_DEKU,
        &ERUPTIONS,
        &[SARIA_WAVE, SARIA_GIFT, FIELD_ARRIVAL],
    ];
    among(name, &groups)
}

/// Whether `name` is in any of `groups`.
fn among(name: &str, groups: &[&[&FlowName]]) -> bool {
    groups.iter().any(|g| g.iter().any(|n| **n == name))
}

/// The skip of the area a cutscene is in, by its name.
pub fn area(name: &str) -> Option<Skip> {
    let rest = scene_rest(name)?;
    AREAS
        .iter()
        .find(|(_, prefixes)| starts(rest, prefixes))
        .map(|a| a.0)
}

/// Whether `area` is one `skips` covers.
fn covered(area: Option<Skip>, skips: &Skips) -> bool {
    area.is_some_and(|a| skips.areas.contains(&a))
}

/// Whether `rest`, a name past `Dm_`, starts with one of `prefixes` and
/// an underscore.
fn starts(rest: &str, prefixes: &[&str]) -> bool {
    (prefixes.iter()).any(|p| rest.strip_prefix(p).is_some_and(|r| r.starts_with('_')))
}

/// Whether `name` plays whole, whatever the setting: see [`WHOLE`].
pub fn whole(name: &str) -> bool {
    scene_rest(name).is_some_and(|rest| starts(rest, &WHOLE))
}

/// Every string in a Banc actor, nested ones included.
fn strings<'a>(v: &'a Byml, out: &mut Vec<&'a str>) {
    match v {
        Byml::String(s) => out.push(s),
        Byml::Array(a) => a.iter().for_each(|v| strings(v, out)),
        Byml::Map(m) => m.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

/// A transition's literal target, if `e` is one.
pub fn transition<'a>(flow: &'a Flowchart, e: &'a EventKind) -> Option<&'a str> {
    let EventKind::Action {
        actor,
        action,
        params,
        ..
    } = e
    else {
        return None;
    };
    if flow.actor_of(*actor).actions[*action as usize] != TRANSITION {
        return None;
    }
    flows::literal(params, field::EVENT_NAME)
}

/// Every event a scene change boots into.
fn boots(all: &Flows) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for flow in all.charts.values() {
        for e in &flow.events {
            if let EventKind::Action { params, .. } = &e.kind
                && let Some(s) = flows::param(params, field::BOOT_EVENT_NAME)
                && scene_rest(s).is_some()
            {
                out.insert(s.to_owned());
            }
        }
    }
    out
}

/// `HavePlayedEvent.<name>` minus its prefix, for every string that is one.
fn played<'a>(strings: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    strings
        .into_iter()
        .filter_map(|s| played_name(s).map(String::from))
        .collect()
}

/// Whether the forest's door into the field boots the field's first arrival
/// itself: with the Saria skip, or while Link can walk by her bridge before
/// her soul is found. Her farewell would have booted it.
fn past_the_bridge(new_game: &NewGame) -> bool {
    let mut waiting = living::waiting(new_game);
    new_game.skips.saria || waiting.any(|s| s.actor == name::SOUL_SARIA)
}

/// The placement fields the skips change beside their flows: the forest's
/// door into the field ([`named::bridge_door`]).
pub fn fields(new_game: &NewGame) -> Vec<String> {
    match past_the_bridge(new_game) {
        true => bridge_door(),
        false => Vec::new(),
    }
}

/// [`fields`] in the door table, before the door rewrite reads it.
pub fn doors(new_game: &NewGame, table: &mut crate::entrances::Table) -> Result<()> {
    match past_the_bridge(new_game) {
        true => bridge_landing(table),
        false => Ok(()),
    }
}

/// Skip what `skips` covers: the flows that start it, relinked, and the
/// new-game flags that stop the map starting it. `all` is every flow.
pub fn skip<'a>(
    romfs: &'a Romfs,
    all: &Flows,
    skips: &Skips,
) -> Result<(Rewrites<'a>, Vec<String>)> {
    let mut out = Rewrites::new(romfs);
    if skips.is_empty() {
        return Ok((out, vec![]));
    }
    let catalogue = Catalogue::load_with(romfs, all)?;
    let picked = catalogue.picked(skips);
    let cuts = catalogue.cut(skips, all);
    // A logic graph reading the played flag waits for the scene, so it's
    // set where the scene would play, as for these. A scene skipped by name
    // is skipped whatever it changes: its graph only guards it.
    let named = |c: &Cutscene| among(&c.name, &[&INTRO, &SARIA, &OWL, &POSED, &ERUPTIONS]);
    let at_end = |c: &Cutscene| {
        (c.graph && !named(c)) || among(&c.name, &[&FLAG_AT_END, &ZELDA, &DEKU_DEATH, &IMPA])
    };
    let swapped = |c: &Cutscene| at_end(c) || c.name == FIELD_ARRIVAL;
    let names: BTreeSet<&str> = picked
        .iter()
        .filter(|c| !swapped(c))
        .map(|c| c.name.as_str())
        .collect();
    let callers: BTreeSet<&String> = picked.iter().flat_map(|c| &c.flows).collect();
    for flow in callers {
        let rel = flows::rel(flow);
        let data = relinked(&romfs.read(&rel)?, &names).with_context(|| format!("in {flow}"))?;
        out.insert(rel, data);
    }
    for c in picked.iter().filter(|c| swapped(c)) {
        for flow in &c.flows {
            out.edit(flow, |f| {
                if c.name == FIELD_ARRIVAL {
                    let [hour, min] = FIELD_ARRIVAL_TIME;
                    let params = [
                        (field::TIME_HOUR.to_string(), Value::Int(vec![hour])),
                        (field::TIME_MIN.to_string(), Value::Int(vec![min])),
                    ];
                    arrivals::replace(f, &c.name, WORLD, &params)?;
                    clock_first(f)
                } else {
                    cut::swap(f, &c.name, &[])?;
                    if c.name == IMPA_SCENE {
                        banc_after(f)?;
                    }
                    Ok(())
                }
            })?;
        }
    }
    if let Some(c) = picked.iter().find(|c| c.name == FIELD_ARRIVAL) {
        let whole = picked.iter().any(|c| c.name == FIELD_OWL);
        for flow in &c.flows {
            field_entry(&mut out, flow, whole)?;
        }
    }
    // A cut scene sets its flag where it played, if anything plays it.
    for (c, plan) in &cuts {
        for flow in &c.flows {
            out.edit(flow, |f| {
                cut::swap(f, &c.name, &plan.copies)?;
                if among(&c.name, &[&WHITED]) {
                    fade_after(f, &c.name)?;
                }
                Ok(())
            })?;
        }
    }
    if cuts.iter().any(|(c, _)| c.name == king_zora::MOVES) {
        king_zora::aside(&mut out)?;
    }
    let mut flags: Vec<String> = picked
        .iter()
        .filter(|c| c.flag && !at_end(c))
        .map(|c| played_set(&c.name))
        .collect();
    flags.extend(
        cuts.iter()
            .filter(|(c, _)| c.flows.is_empty() && !at_end(c))
            .map(|(c, _)| played_set(&c.name)),
    );
    if skips.owl {
        silent_yes(&mut out)?;
        lake_ride(&mut out)?;
        flags.extend(OWL_FLAGS.iter().map(|f| format!("{f}=true")));
    }
    if skips.saria {
        flags.extend(SARIA_FLAGS.iter().map(|f| format!("{f}=true")));
        bridge(&mut out)?;
    }
    if skips.great_deku {
        great_deku(all, &mut out)?;
    }
    if picked.iter().any(|c| c.name == SWORD) {
        flags.extend(sword_flags());
    }
    if skips.areas.contains(&Skip::DeathMountain) {
        flags.extend(rock_flags());
    }
    if skips.areas.contains(&Skip::Fairies) {
        fountain::trim(&mut out)?;
    }
    let skipped = picked.iter().copied().chain(cuts.iter().map(|(c, _)| *c));
    flags.extend(arrivals::visits(all, skipped.map(|c| c.name.as_str())));
    if skips.arrivals {
        let cut_names: BTreeSet<&str> = cuts.iter().map(|(c, _)| c.name.as_str()).collect();
        arrivals::skip(all, &cut_names, &mut out, &mut flags)?;
    }
    flags.sort();
    flags.dedup();
    Ok((out, flags))
}

/// Fades the picture back in after `scene`'s played flag, see [`WHITED`].
fn fade_after(flow: &mut Flowchart, scene: &str) -> Result<()> {
    for at in gifts::scene_marks(flow, scene).1 {
        let fade = flows::fade_in(flow, flow.next(at));
        flow.link(Link::Next(at), Some(fade))?;
    }
    Ok(())
}

/// Where Impa's lullaby scene stood, her talk's banc change instead, after
/// the played flag it was swapped for. A copy, since the talk is skipped too.
fn banc_after(flow: &mut Flowchart) -> Result<()> {
    let banc = flows::running_on(flow, BANC_CHANGE, field::BOOT_EVENT_NAME, IMPA_BOOT);
    let banc = banc
        .first()
        .with_context(|| format!("{} has no banc change to {IMPA_BOOT}", flow.name))?;
    let copy = flow.push(flow.events[*banc as usize].kind.clone());
    let (_, sets) = gifts::scene_marks(flow, IMPA_SCENE);
    let at = flows::one(flow, sets, format_args!("sets of {IMPA_SCENE}'s flag"))?;
    flow.link(Link::Next(at), Some(copy))
}

/// `data` with every transition to one of `names` stepped over.
fn relinked(data: &[u8], names: &BTreeSet<&str>) -> Result<Vec<u8>> {
    let flow = Flowchart::parse(data)?.context("a timeline starts nothing")?;
    let skipped = |i: u16| {
        transition(&flow, &flow.events[i as usize].kind).is_some_and(|t| names.contains(t))
    };
    let mut out = data.to_vec();
    let end = flows::ending(&flow);
    for at in (0u16..)
        .zip(&flow.events)
        .map(|(i, _)| i)
        .filter(|&i| skipped(i))
    {
        let to = past(&flow, at, &skipped)?;
        for link in flow.links_to(at) {
            match (link, to) {
                (Link::Next(i), _) if skipped(i) => {}
                (Link::Branch(..), None) => {
                    let end = end.context("a case runs it last, and nothing else ends quietly")?;
                    relink(&mut out, link, Some(end))?;
                }
                _ => relink(&mut out, link, to)?,
            }
        }
    }
    Ok(out)
}

/// Where to go instead of transition `at`: its next event, through the
/// not-skipped case of a "was it skipped" switch, past any further skipped
/// transitions. `None` is the end of the flow.
fn past(flow: &Flowchart, mut at: u16, skipped: &impl Fn(u16) -> bool) -> Result<Option<u16>> {
    for _ in 0..flow.events.len() {
        let EventKind::Action { next, .. } = &flow.events[at as usize].kind else {
            bail!("event {at} isn't a transition");
        };
        let Some(next) = *next else { return Ok(None) };
        let to = match &flow.events[next as usize].kind {
            EventKind::Switch { actor, query, .. }
                if flow.actor_of(*actor).queries[*query as usize] == SKIPPED =>
            {
                flow.case(next, PLAYED_OUT)?
            }
            _ => next,
        };
        if !skipped(to) {
            return Ok(Some(to));
        }
        at = to;
    }
    bail!("skipped transitions loop back on themselves")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{area, field, flag, flow, map, scene};
    use oot_api::MeetDekuTree;

    #[test]
    fn a_skipped_banner_still_marks_its_area_visited() {
        // The map and minimap show only visited areas (Mac, 2026-11-15).
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (_, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &Skips::every()).unwrap();
        for area in [
            area::KOKIRI_FOREST,
            area::DEATH_MOUNTAIN_TRAIL,
            area::KAKARIKO_VILLAGE,
        ] {
            let visit = format!("{}.{area}=true", flag::IS_VISIT_LOCATION);
            assert!(flags.contains(&visit), "{visit}");
        }
        let (_, none) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &Skips::default()).unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn areas_come_from_the_name() {
        needs_names!();
        assert_eq!(area(scene::KOKIRI_0060), Some(Skip::Kokiri));
        assert_eq!(area(scene::INSIDE_JABU_JABU_0010), Some(Skip::Jabu));
        assert_eq!(area(scene::ZORA_0000), Some(Skip::Zora));
        assert_eq!(area(scene::ZORA_FOUNTAIN_0010), Some(Skip::Zora));
        assert_eq!(area(scene::GERUDO_VALLEY_0000), Some(Skip::Gerudo));
        assert_eq!(area(scene::SY_OCARINA), None);
        assert_eq!(area("Dm_X_0000"), None);
        let mut ids: Vec<_> = AREAS.iter().map(|a| a.0).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), AREAS.len());
    }

    #[test]
    fn the_final_battle_and_the_ending_play_whole() {
        needs_names!();
        assert!(whole(scene::FINAL_BATTLE_0005));
        assert!(whole(scene::ENDING_0000));
        assert!(whole(scene::STAFF_CREDIT_0010));
        assert!(!whole(scene::INSIDE_GANON_CASTLE_0150));
        assert!(!whole(scene::KOKIRI_0060));
    }

    #[test]
    fn named_skips_set_their_flags() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let skips = Skips {
            owl: true,
            saria: true,
            great_deku: true,
            ..Default::default()
        };
        let (_, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &skips).unwrap();
        for f in [
            &played_set(scene::LAKE_HRL_0010),
            &format!("{}=true", flag::NPC_LAKE_HRL_0010_JUST_BEFORE_TALK),
            &played_set(scene::KOKIRI_0045),
            &format!("{}=true", flag::DEMO_KOKIRI_0050_AFTER_NEAR_END),
        ] {
            assert!(flags.contains(&f.to_owned()), "{f} in {flags:?}");
        }
        // The Great Deku Tree's meeting is cut where it plays, not set here.
        let meeting = [
            played_set(scene::KOKIRI_0075),
            crate::steps::saving(MeetDekuTree::Complete),
        ];
        assert!(!meeting.iter().any(|f| flags.contains(f)), "{flags:?}");
    }

    #[test]
    fn the_fountains_are_trimmed_only_with_their_area() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let mut without = Skips::every();
        assert!(without.areas.remove(&Skip::Fairies));
        for (skips, trimmed) in [(Skips::every(), true), (without, false)] {
            let (out, _) = skip(&romfs, &all, &skips).unwrap();
            for name in fountain::FOUNTAINS {
                let rewritten = out.contains_key(&flows::rel(name));
                assert_eq!(rewritten, trimmed, "{name} with its area skipped");
            }
        }
    }

    #[test]
    fn talons_skipped_wake_puts_away_the_cucco_link_held_up() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let caller = flow::GOTO_HYRULE_CASTLE;
        let puts_away =
            |f: &Flowchart| flows::render(f).contains(entry::EVENT_DELETE_SHOW_ITEM.get());
        assert!(!puts_away(&flows::load(&romfs, caller).unwrap().unwrap()));
        let (out, _) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &Skips::every()).unwrap();
        let wake = Flowchart::parse(&out[&flows::rel(caller)])
            .unwrap()
            .unwrap();
        assert!(puts_away(&wake));
        let rendered = flows::render(&wake);
        let transition = format!(r#"{}="{}""#, field::EVENT_NAME, scene::HRL_CASTLE_0020);
        assert!(!rendered.contains(&transition));
    }

    #[test]
    fn the_fields_arrival_still_sets_the_clock_and_the_owls_flag_comes_at_his_end() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let skips = Skips::every();
        let (out, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &skips).unwrap();
        let rendered = |flow: &str| {
            let f = Flowchart::parse(&out[&flows::rel(flow)]).unwrap().unwrap();
            flows::render(&f)
        };
        // The new game leaves the triggers' flags to the flows, but for the
        // sword's discovery, which it stops from starting at all.
        for n in FLAG_AT_END.into_iter().filter(|n| *n != SWORD) {
            assert!(
                !flags.iter().any(|f| f.contains(n.get())),
                "{n} in {flags:?}"
            );
        }
        let hyrule = rendered(flow::GOTO_HYRULE_CASTLE);
        assert!(!hyrule.contains(&format!(
            r#"{}="{}""#,
            field::EVENT_NAME,
            scene::HRL_FIELD_0000
        )));
        assert!(!hyrule.contains(&format!(
            r#"{}="{}""#,
            field::EVENT_NAME,
            scene::HRL_FIELD_0010
        )));
        assert!(hyrule.contains(&format!(
            "{}({}=7 {}=30)",
            entry::EVENT_TRIGGER_SET_TIME,
            field::TIME_HOUR,
            field::TIME_MIN
        )));
        // The clock starts the frame before, or the time is lost.
        let castle = Flowchart::parse(&out[&flows::rel(flow::GOTO_HYRULE_CASTLE)]);
        let castle = castle.unwrap().unwrap();
        for at in flows::running(&castle, WORLD) {
            let before = castle.links_to(at);
            let waits = flows::running(&castle, WAIT);
            assert!(
                !before.is_empty()
                    && before
                        .iter()
                        .all(|l| matches!(l, Link::Next(e) if waits.contains(e))),
                "#{at}: {before:?}"
            );
        }
        assert!(hyrule.contains(&format!(
            r#"{}="{PLAYED}.{}" Index=-1 Value=true"#,
            field::GAME_DATA_NAME,
            scene::HRL_FIELD_0010
        )));
        let door = rendered(flow::DOOR_OF_TIME);
        let opens = [
            scene::TIME_TEMPLE_0010,
            scene::TIME_TEMPLE_0020,
            scene::TIME_TEMPLE_0040,
        ];
        for n in opens {
            let plays = format!(r#"{}="{n}""#, field::EVENT_NAME);
            let transition = entry::EVENT_TRANSITION.get();
            assert!(
                !door
                    .lines()
                    .any(|l| l.contains(transition) && l.contains(&plays))
            );
            assert!(door.contains(&format!(
                r#"{}="{PLAYED}.{n}" Index=-1 Value=true"#,
                field::GAME_DATA_NAME,
            )));
        }
        // Everything else skipped still sets its flag.
        assert!(flags.contains(&played_set(scene::HRL_FIELD_0000)));
    }

    /// What event `e` of `flow` runs when it is the copy `c`, and the event
    /// it goes on to.
    fn runs(flow: &Flowchart, e: u16, c: &cut::Effect) -> Option<Option<u16>> {
        match (&flow.events[e as usize].kind, c) {
            (
                EventKind::Action {
                    actor,
                    action,
                    params,
                    next,
                },
                cut::Effect::Action {
                    actor: a,
                    action: b,
                    params: p,
                },
            ) => {
                let actor = flow.actor_of(*actor);
                (actor.name == a.name && actor.actions[*action as usize] == *b && params == p)
                    .then_some(*next)
            }
            (
                EventKind::SubFlow {
                    flowchart,
                    entry_point,
                    params,
                    next,
                },
                cut::Effect::Call {
                    flowchart: f,
                    entry_point: g,
                    params: p,
                },
            ) => (flowchart == f && entry_point == g && params == p).then_some(*next),
            _ => None,
        }
    }

    #[test]
    fn each_caller_of_a_cut_scene_sets_its_flag_where_the_transition_was_and_runs_its_effects_once()
    {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = Catalogue::load(&romfs).unwrap();
        let all = Flows::shared(&romfs).unwrap();
        // The arrival skip sets some of the same flags.
        let skips = Skips {
            arrivals: false,
            ..Skips::every()
        };
        let (out, flags) = skip(&romfs, &all, &skips).unwrap();
        let cuts = catalogue.cut(&skips, &all);
        assert!(cuts.len() > 60, "{}", cuts.len());
        let mut copied = 0;
        for (c, plan) in &cuts {
            let flag = played_flag(&c.name);
            // A scene nothing plays has its flag from the new game, unless
            // a graph waits on it.
            assert_eq!(
                flags.contains(&format!("{flag}=true")),
                c.flows.is_empty() && !c.graph,
                "{}",
                c.name
            );
            for flow in &c.flows {
                let vanilla = &all.charts[flow];
                let after = Flowchart::parse(&out[&flows::rel(flow)]).unwrap().unwrap();
                let was = gifts::scene_marks(vanilla, &c.name).0.len();
                let (plays, sets) = gifts::scene_marks(&after, &c.name);
                assert!(plays.is_empty(), "{flow} still plays {}", c.name);
                assert_eq!(sets.len(), was, "{flow} sets {flag} once per transition");
                for at in sets {
                    let EventKind::Action { next, .. } = after.events[at as usize].kind else {
                        panic!("{flag} isn't set by an action");
                    };
                    let mut at = next;
                    for copy in &plan.copies {
                        let e = at.unwrap_or_else(|| panic!("{flow} ends before {}", c.name));
                        at = runs(&after, e, copy).unwrap_or_else(|| {
                            panic!("{flow} runs something else than {copy:?} after {flag}")
                        });
                        copied += 1;
                    }
                }
            }
        }
        assert!(copied > 20, "{copied}");
    }

    #[test]
    fn a_scene_outside_its_areas_setting_is_untouched() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = Catalogue::load(&romfs).unwrap();
        let all = Flows::shared(&romfs).unwrap();
        let skips = Skips {
            areas: BTreeSet::from([Skip::Goron]),
            ..Default::default()
        };
        let (out, flags) = skip(&romfs, &all, &skips).unwrap();
        let cuts = catalogue.cut(&skips, &all);
        let names: Vec<&str> = cuts.iter().map(|(c, _)| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                scene::GORON_0000,
                scene::GORON_0020,
                scene::GORON_0025,
                scene::GORON_0030
            ]
        );
        // Only the callers of Goron City's scenes are written, not the song
        // scenes' or the dungeon exits'.
        let theirs: BTreeSet<String> = catalogue
            .picked(&skips)
            .iter()
            .flat_map(|c| &c.flows)
            .chain(cuts.iter().flat_map(|(c, _)| &c.flows))
            .map(|f| flows::rel(f))
            .collect();
        assert!(out.keys().all(|w| theirs.contains(w)), "{:?}", out.keys());
        assert!(out.contains_key(&flows::rel(flow::GET_STONE_OF_FIRE)));
        assert!(!out.contains_key(&flows::rel(flow::SAGE_OF_FIRE)));
        let goron = |f: &String| f.contains("Dm_Goron_") || f == "IsVisitLocation.GoronCity=true";
        assert!(flags.iter().all(goron), "{flags:?}");
    }

    /// The pot's roulette spins it, reads its face and drops its prize. Cut,
    /// a bomb in the pot left the game waiting.
    #[test]
    fn the_spinning_pots_scenes_play() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = Catalogue::load(&romfs).unwrap();
        for n in [scene::GORON_0040, scene::GORON_0045] {
            let c = catalogue.get(n).unwrap();
            assert!(!c.tier.skippable(), "{n}: {:?}", c.tier);
        }
    }

    /// Goron City's graph lights the torches and starts the pot once the
    /// pot's first scene has played. Set at new game, the pot spun from
    /// the first visit.
    #[test]
    fn a_flag_a_graph_reads_is_set_where_its_scene_would_play() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = Catalogue::load(&romfs).unwrap();
        assert!(catalogue.get(scene::GORON_0010).unwrap().graph);
        let skips = Skips {
            areas: BTreeSet::from([Skip::Goron]),
            ..Default::default()
        };
        let (out, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &skips).unwrap();
        assert!(!flags.contains(&played_set(scene::GORON_0010)), "{flags:?}");
        let rel = flows::rel(flow::GORON_CITY_LARGE_POT);
        let pot = flows::render(&Flowchart::parse(&out[&rel]).unwrap().unwrap());
        let plays = format!(r#"{}="{}""#, field::EVENT_NAME, scene::GORON_0010);
        assert!(!pot.contains(&plays), "{pot}");
        assert!(pot.contains(&format!(
            r#"{}="{PLAYED}.{}" Index=-1 Value=true"#,
            field::GAME_DATA_NAME,
            scene::GORON_0010
        )));
    }

    /// Gerudo Valley's graph only starts the valley's first-visit pan, once:
    /// it reads its scene's flag as an intro's entrance does, so a skip sets
    /// it at new game (#1295).
    #[test]
    fn a_graph_that_only_starts_its_scene_is_its_once_guard() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = Catalogue::load(&romfs).unwrap();
        let skips = Skips {
            areas: BTreeSet::from([Skip::Gerudo]),
            ..Default::default()
        };
        let (_, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &skips).unwrap();
        let pan = scene::GERUDO_VALLEY_0000;
        let c = catalogue.get(pan).unwrap();
        assert!(c.map && c.flows.is_empty() && !c.graph);
        assert!(flags.contains(&played_set(pan)), "{flags:?}");
    }

    /// Dodongo's Cavern's first pan is started by a graph that also runs the
    /// one breaking the first cracked wall, which stays broken once the pan
    /// has played. Set at new game, the wall was never there.
    #[test]
    fn a_graph_whose_module_breaks_a_wall_isnt_only_a_guard() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = Catalogue::load(&romfs).unwrap();
        let pan = scene::DODONGO_CAVE_0000;
        assert!(catalogue.get(pan).unwrap().graph);
        let all = Flows::shared(&romfs).unwrap();
        let (_, flags) = skip(&romfs, &all, &Skips::every()).unwrap();
        assert!(!flags.contains(&played_set(pan)), "{flags:?}");
    }

    /// The Great Deku Tree's death, on the way out of his dungeon, holds a
    /// pre-rendered movie, so it goes whole: each of its transitions sets
    /// its played flag where it stood, and none is set at new game (#1304).
    #[test]
    fn the_deku_trees_death_is_swapped_whole_for_its_flags() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let skips = Skips {
            areas: BTreeSet::from([Skip::Kokiri]),
            ..Default::default()
        };
        let (out, flags) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &skips).unwrap();
        let escape = scene::SY_BANC_CHANGE_ESCAPE_DUNGEON;
        let f = Flowchart::parse(&out[&flows::rel(escape)])
            .unwrap()
            .unwrap();
        for n in DEKU_DEATH {
            let plays = (f.events.iter()).filter(|e| transition(&f, &e.kind) == Some(n.get()));
            assert_eq!(plays.count(), 0, "{n} still plays");
            let sets = (0u16..f.events.len() as u16).filter(|&i| crate::wrapper::swapped(&f, i, n));
            assert_eq!(sets.count(), 1, "{n}");
            assert!(!flags.contains(&played_set(n)), "{n}");
        }
    }

    /// King Dodongo's and Volvagia's blue warps go out white. Taken again,
    /// the scene outside was all that brought the picture back, so its flag
    /// alone left the screen white for good.
    #[test]
    fn a_cleared_dungeons_warp_still_fades_back_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let skips = Skips {
            areas: BTreeSet::from([Skip::DeathMountain]),
            ..Default::default()
        };
        let (mut out, _) = skip(&romfs, &Flows::shared(&romfs).unwrap(), &skips).unwrap();
        crate::wrapper::pass(&Flows::shared(&romfs).unwrap(), &mut out).unwrap();
        let f = Flowchart::parse(&out[&flows::rel(scene::SY_BANC_CHANGE_ESCAPE_DUNGEON)]);
        let f = f.unwrap().unwrap();
        for scene in WHITED {
            let sets = gifts::scene_marks(&f, scene).1;
            assert_eq!(sets.len(), 1, "{scene}");
            let back = f.next(sets[0]).expect("something runs after the flag");
            assert!(crate::wrapper::fades_in(&f, back), "{scene}");
        }
    }

    /// The broken stair's graph drops it once its scene has played, which
    /// the bomb flowers start. Set at new game, the stair started dropped.
    #[test]
    fn a_scene_a_gimmick_plays_isnt_flagged_at_new_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = Catalogue::load(&romfs).unwrap();
        let stair = catalogue.get(scene::DODONGO_CAVE_0010).unwrap();
        assert!(stair.graph && stair.flows.is_empty());
        let all = Flows::shared(&romfs).unwrap();
        let (_, flags) = skip(&romfs, &all, &Skips::every()).unwrap();
        assert!(!flags.contains(&played_set(scene::DODONGO_CAVE_0010)));
    }

    /// The Shadow Trial's graph drops its gold block once the block's scene
    /// has played, asking for the scene by name, not its flag. Set at new
    /// game, the block was never there.
    #[test]
    fn a_scene_a_graph_asks_for_by_name_isnt_flagged_at_new_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = Catalogue::load(&romfs).unwrap();
        let all = Flows::shared(&romfs).unwrap();
        let (_, flags) = skip(&romfs, &all, &Skips::every()).unwrap();
        for n in [
            scene::INSIDE_GANON_CASTLE_0007,
            scene::INSIDE_GANON_CASTLE_0040,
        ] {
            assert!(catalogue.get(n).unwrap().graph, "{n}");
            assert!(!flags.contains(&played_set(n)), "{n}");
        }
        // Skipped by name, the intro is flagged all the same.
        assert!(flags.contains(&played_set(scene::KOKIRI_0030)));
    }

    /// The Saria skip's first arrival rides the field's bridge landing: a
    /// door led there boots it the first time, and the forest's own door
    /// keeps it when it leads home.
    #[test]
    fn a_door_into_the_fields_bridge_landing_boots_its_first_arrival() {
        use crate::entrances::{BLOCK, Entrances, Table, fixture::doors_in};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut table = Table::read(&romfs).unwrap();
        let new_game = NewGame {
            skips: Skips {
                saria: true,
                ..Default::default()
            },
            ..Default::default()
        };
        doors(&new_game, &mut table).unwrap();
        let bridge = (table.exits().iter())
            .find(|e| e.name == field::LOST_WOOD_BRIDGE_FRONT_OF_HYRULE_FIELD.get())
            .unwrap();
        let way = (table.exits().iter())
            .find(|e| e.id.starts_with("kakariko-village>hyrule-field"))
            .unwrap();
        let led = Entrances::led(&table, &[(way.id.as_str(), bridge.id.as_str())]);
        let first = |d: &[String; BLOCK.len()]| [d[5].clone(), d[6].clone()];
        let arrival = crate::known::scene::SY_BANC_CHANGE_ARRIVE_HYRULE_FIELD.to_string();
        let want = [arrival.clone(), crate::flags::played_flag(&arrival)];
        for node in [map::KAKARIKO_VILLAGE_CHILD, map::KOKIRI_FOREST_CHILD] {
            let doors = doors_in(&romfs, node, &led, &table);
            assert!(doors.iter().any(|d| first(d) == want), "{node}: {doors:?}");
        }
        let plain = Table::read(&romfs).unwrap();
        let doors = doors_in(&romfs, map::KAKARIKO_VILLAGE_CHILD, &led, &plain);
        assert!(!doors.iter().any(|d| first(d) == want), "{doors:?}");
    }
}
