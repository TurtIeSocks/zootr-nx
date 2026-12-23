//! Quest steps a test start moves on. A quest ("challenge") holds a current
//! step that NPCs, gates and AI graphs read, and only the flow action
//! `EventExecuteProgressChallengeStep` moves it: writing the saved
//! `Step_<Challenge>` leaves the quest system on the old one.
//!
//! A new game replays the steps in its opening (see `starting::replay`). A
//! running game runs one through the dev panel: every seed adds a dev entry
//! to the map change flow, which the hook starts with the step's names as
//! arguments.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use oot_api::Step;
use ounce_formats::{Byml, BymlDoc, BymlMap, EntryPoint, EventKind, Flowchart, Params, Value};
use ounce_romfs::Romfs;
use zootr_hook::{
    ARG_ACTOR, ARG_CHALLENGE, ARG_EQUIP, ARG_GIVE, ARG_NOTICE, ARG_STEP_NAME, ARG_TAKE, DEV_EVENT,
};

use crate::actors::row_id;
use crate::checks::str_field;
use crate::events::Flows;
use crate::flows::{self, Model, Rewrites, running, set, switch};
use crate::gamedata::GameData;
use crate::grant;
use crate::known::{Name, field, flag, flow, scene};
use crate::notice::Shows;
use crate::rsdb;
use crate::starting;

/// The flow with the quest's own progress event, to copy.
pub(crate) const TEMPLATE: &Name = flow::SAGE_OF_SPIRIT;
pub(crate) const PROGRESS: (&Name, &Name) = (
    field::CHALLENGE_SYSTEM_ACTOR,
    flow::EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP,
);
/// Hides the quest progress banner.
pub(crate) const QUIET: &Name = field::IS_IGNORE_CHALLENGE_PROGRESS_UI;
/// The flow every map change runs, which the hook starts, and the entry the
/// game starts when a request names none.
pub(crate) const BANC: &Name = scene::SY_BANC_CHANGE_GO;
const ENTRY: &Name = flag::ENTRY_POINT0;
pub(crate) const IS_BOOL: (&Name, &Name) = (field::GAME_DATA_ACTOR, flow::EVENT_QUERY_IS_BOOL);
/// The challenge's saved step, an Enum whose values are its steps.
pub const SAVED: &str = "Step_";

/// The quest flow, which holds the shape of each event the steps copy.
pub(crate) fn template(romfs: &Romfs) -> Result<Flowchart> {
    flows::timeline(romfs, TEMPLATE)
}

/// The quest flow's own progress event.
pub(crate) fn progress(flow: &Flowchart) -> Result<Model> {
    let at = *running(flow, PROGRESS)
        .first()
        .context("the quest flow never progresses")?;
    flows::model(flow, PROGRESS, at)
}

/// `progress`'s params, moving `challenge` to `step`, with no banner.
pub(crate) fn moving(progress: &Model, challenge: Value, step: Value) -> Result<Params> {
    let mut params = progress.params.clone();
    set(&mut params, field::CHALLENGE_NAME, challenge)?;
    set(&mut params, field::STEP_NAME, step)?;
    set(&mut params, QUIET, Value::Bool(vec![true]))?;
    Ok(params)
}

/// A `Challenge=Step` line, as a test start writes it.
pub fn parse(line: &str) -> Result<(String, String)> {
    let (challenge, step) = (line.split_once('='))
        .map(|(c, s)| (c.trim(), s.trim()))
        .filter(|(c, s)| !c.is_empty() && !s.is_empty())
        .with_context(|| format!("{line} isn't CHALLENGE=STEP"))?;
    Ok((challenge.into(), step.into()))
}

/// Whether `challenge` is a quest in the game and `step` one of its steps.
pub fn check(gd: &GameData, challenge: &str, step: &str) -> Result<()> {
    let name = saved(challenge);
    let steps = gd.enum_values(&name).with_context(|| {
        let quests = quests(gd);
        let near = crate::nearest::offer(challenge, quests.keys().map(String::as_str));
        format!("{challenge} isn't a quest: the game has no {name}{near}")
    })?;
    ensure!(
        steps.iter().any(|s| s == step),
        "{step} isn't a step of {challenge}. Its steps are {}",
        steps.join(", ")
    );
    Ok(())
}

/// Every quest `gd` knows a saved step for, with its steps in order. Needs
/// [`learn`] first, which names the saved steps.
pub fn quests(gd: &GameData) -> BTreeMap<String, Vec<String>> {
    (gd.names())
        .filter_map(|n| Some((n.strip_prefix(SAVED)?.to_owned(), gd.enum_values(n)?)))
        .collect()
}

/// The quest `step` belongs to.
pub fn quest(step: Step) -> Name {
    Name(step.quest())
}

/// `step` as text, as [`parse`] reads it: its quest, then its own name.
pub fn named(step: Step) -> (String, String) {
    (quest(step).to_string(), step.name().to_owned())
}

/// `step` as the `CHALLENGE=STEP` line a person types.
pub fn line(step: Step) -> String {
    format!("{}={}", quest(step), step.name())
}

/// The edit that saves `step`'s quest at it.
pub fn saving(step: Step) -> String {
    at(quest(step), step.name())
}

/// Quest `challenge`'s saved step, by name.
pub fn saved(challenge: impl std::fmt::Display) -> String {
    format!("{SAVED}{challenge}")
}

/// The edit that saves quest `challenge` at `step`.
pub fn at(challenge: impl std::fmt::Display, step: impl std::fmt::Display) -> String {
    format!("{}={step}", saved(challenge))
}

/// Teach `gd` every quest's saved step name, which its data keeps only as
/// a hash: a BoolExp on one then reads as the saved step and its value.
pub fn learn(romfs: &Romfs, gd: &mut GameData) -> Result<()> {
    for challenge in starts(romfs)?.keys() {
        gd.learn(&saved(challenge));
    }
    Ok(())
}

/// Every quest in the quest table, with the flag that starts it when it
/// names one (`DependFlagName`).
pub fn starts(romfs: &Romfs) -> Result<BTreeMap<String, Option<String>>> {
    let table = BymlDoc::parse(&romfs.read(&rsdb::path(CHALLENGES))?)?;
    let mut out = BTreeMap::new();
    for row in table.root.as_array()? {
        let Some(challenge) = str_field(row, rsdb::ROW_ID).and_then(challenge_of) else {
            continue;
        };
        let start = str_field(row, field::DEPEND_FLAG_NAME).filter(|f| !f.is_empty());
        out.insert(challenge.to_owned(), start.map(str::to_owned));
    }
    Ok(out)
}

/// The quest a quest table row's id names: its file name, none when empty.
fn challenge_of(id: &str) -> Option<&str> {
    let name = id.rsplit('/').next()?.split('.').next()?;
    (!name.is_empty()).then_some(name)
}

/// The table of quests, a row each, its id the quest's file name under `Work/Challenge`.
pub(crate) const CHALLENGES: &str = "Challenge";

/// `quest`'s row in the quest `table`.
pub(crate) fn row<'a>(table: &'a mut Byml, quest: &Name) -> Result<&'a mut BymlMap> {
    let row = (table.as_mut_array()?.iter_mut())
        .find(|r| row_id(r).contains(&format!("/{quest}.")))
        .with_context(|| format!("the quest table has no {quest}"))?;
    Ok(row.as_mut_map()?)
}

/// `quest`'s steps in the quest `table`.
pub(crate) fn of<'a>(table: &'a mut Byml, quest: &Name) -> Result<&'a mut Vec<Byml>> {
    let steps = row(table, quest)?.get_mut(field::STEPS.get());
    let steps = steps.with_context(|| format!("{quest} has no steps"))?;
    Ok(steps.as_mut_array()?)
}

/// [`parse`] and [`check`] each of `lines`, in order.
pub fn parse_all(gd: &GameData, lines: &[String]) -> Result<Vec<(String, String)>> {
    lines
        .iter()
        .map(|l| {
            let (challenge, step) = parse(l)?;
            check(gd, &challenge, &step).with_context(|| format!("quest step {l}"))?;
            Ok((challenge, step))
        })
        .collect()
}

/// An argument's name as the flow reads it.
pub(crate) fn arg(name: &[u8]) -> String {
    String::from_utf8_lossy(&name[..name.len() - 1]).into_owned()
}

/// Add the hook's own entry, [`DEV_EVENT`], to the map change flow: when
/// the hook passes `ZootrNotice`, show a received item's notice
/// ([`crate::notice`]). Else when it passes `ZootrGive`, grant the item
/// `ZootrActor`, equipped if `ZootrEquip`. Else run the quest step named by
/// `ZootrChallenge` and `ZootrStepName`. Each ends the event.
///
/// The map change's own entry stays as it was. A request's arguments
/// outlive it and a doorway names none of them, so branches there took over
/// every doorway after a notice ("+N more", and no map change).
pub fn dev_branch(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let template = template(romfs)?;
    let progress = progress(&template)?;
    let grant = starting::template(romfs)?;
    let shows = Shows::load(romfs)?;
    flows::edit(romfs, rewrites, BANC, |flow| {
        branch(flow, &progress, &grant, &shows)
    })
}

/// [`dev_branch`]'s event row: the map change's, starting its entry, run
/// beside play so a received item doesn't flicker the HUD (issue #458).
pub fn dev_event(events: &mut rsdb::Events) -> Result<()> {
    events.copy_beside_play(&arg(DEV_EVENT), BANC)
}

/// A switch on the bool argument `name`, to `yes` when it holds, else `no`.
pub(crate) fn when(
    flow: &mut Flowchart,
    asks: &Model,
    name: &[u8],
    yes: u16,
    no: u16,
) -> Result<u16> {
    let (actor, query) = flow.query(&asks.actor, asks.name);
    let mut params = asks.params.clone();
    set(&mut params, field::BOOL_VALUE, Value::Argument(arg(name)))?;
    // Case 0 is true.
    Ok(flow.push(EventKind::Switch {
        actor,
        query,
        params,
        cases: vec![(0, yes), (1, no)],
    }))
}

/// The grant of the item the hook names, then the end. It's the starting
/// items' own grant event, so no "You got" window.
/// The game's own take of `ZootrActor`: its grant with `Num=-1`, as a
/// mask sale takes the mask.
fn take(flow: &mut Flowchart, template: &Flowchart) -> Result<u16> {
    let at = grant(flow, template, false)?;
    let EventKind::Action { params, .. } = &mut flow.events[at as usize].kind else {
        unreachable!("grant pushes an action");
    };
    flows::set(params, flows::NUM, Value::Int(vec![-1]))?;
    Ok(at)
}

fn grant(flow: &mut Flowchart, template: &Flowchart, equip: bool) -> Result<u16> {
    let (actor, params) = starting::grant_event(template)?;
    let params = starting::granting(
        params,
        Value::Argument(arg(ARG_ACTOR)),
        Value::Bool(vec![equip]),
    )?;
    let (actor, action) = flow.action(actor, flows::GRANT.1);
    Ok(flow.push(EventKind::Action {
        next: None,
        actor,
        action,
        params,
    }))
}

/// Keep each quest `progress` moves on from moving back: every event that
/// moves one to an earlier step is stepped over. A step moves back as
/// readily as forward: Impa's send-off sets the Fire quest to
/// `KakarikoVillageNpc`, two steps before the trail the gate preset opens.
pub fn hold(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    all: &Flows,
    progress: &[(String, String)],
) -> Result<()> {
    if progress.is_empty() {
        return Ok(());
    }
    let gd = GameData::load(romfs)?;
    let wait = grant::frame(&flows::timeline(romfs, grant::POUCH)?)?;
    for (challenge, step) in progress {
        let steps = (gd.enum_values(&saved(challenge)))
            .with_context(|| format!("{challenge} isn't a quest"))?;
        let at = (steps.iter().position(|s| s == step))
            .with_context(|| format!("{step} isn't a step of {challenge}"))?;
        let rewinds = |flow: &Flowchart| rewinds(flow, challenge, &steps[..at]);
        let mut names: Vec<&String> = (all.charts.iter())
            .filter(|(_, flow)| !rewinds(flow).is_empty())
            .map(|(name, _)| name)
            .collect();
        names.sort();
        for name in names {
            flows::edit(romfs, rewrites, name, |flow| {
                quiet_end(flow, &wait);
                rewinds(flow)
                    .into_iter()
                    .try_for_each(|e| flows::step_over(flow, e))
            })?;
        }
    }
    Ok(())
}

/// Give `flow` a one-frame `wait` to end on when it has no quiet end: a
/// case can't end a flow, so a case's stepped over move goes there.
/// Returns the quiet end.
pub(crate) fn quiet_end(flow: &mut Flowchart, wait: &Model) -> u16 {
    if let Some(end) = flows::ending(flow) {
        return end;
    }
    let (actor, action) = flow.action(&wait.actor, wait.name);
    flow.push(EventKind::Action {
        next: None,
        actor,
        action,
        params: wait.params.clone(),
    })
}

/// `flow`'s events moving `step`'s quest to it.
pub(crate) fn moves_to(flow: &Flowchart, step: Step) -> Vec<u16> {
    let (quest, step) = named(step);
    rewinds(flow, &quest, &[step])
}

/// `flow`'s events moving `challenge` to one of `earlier`.
pub(crate) fn rewinds(flow: &Flowchart, challenge: &str, earlier: &[String]) -> Vec<u16> {
    running(flow, PROGRESS)
        .into_iter()
        .filter(|&e| match &flow.events[e as usize].kind {
            EventKind::Action { params, .. } => {
                flows::param(params, field::CHALLENGE_NAME) == Some(challenge)
                    && flows::param(params, field::STEP_NAME)
                        .is_some_and(|s| earlier.iter().any(|b| b == s))
            }
            _ => false,
        })
        .collect()
}

/// The map change flow's entry the game starts, and its first event.
pub(crate) fn entry(flow: &Flowchart) -> Result<(usize, u16)> {
    let entry = (flow.entry_points.iter())
        .position(|e| e.name == ENTRY)
        .with_context(|| format!("{BANC} has no {ENTRY}"))?;
    let main = flow.entry_points[entry]
        .main
        .with_context(|| format!("{ENTRY} runs nothing"))?;
    Ok((entry, main))
}

fn branch(
    flow: &mut Flowchart,
    progress: &Model,
    template: &Flowchart,
    shows: &Shows,
) -> Result<()> {
    let asks = switch(flow, IS_BOOL).with_context(|| format!("{BANC} never asks {IS_BOOL:?}"))?;
    let asks = flows::model(flow, IS_BOOL, asks)?;
    let (actor, action) = flow.action(&progress.actor, progress.name);
    let params = moving(
        progress,
        Value::Argument(arg(ARG_CHALLENGE)),
        Value::Argument(arg(ARG_STEP_NAME)),
    )?;
    let run = flow.push(EventKind::Action {
        next: None,
        actor,
        action,
        params,
    });
    // Equipping is a second query, between two grants, so the only argument
    // a flow reads is the one the steps already prove: a query's `BoolValue`.
    let plain = grant(flow, template, false)?;
    let equipped = grant(flow, template, true)?;
    let take = take(flow, template)?;
    let give = when(flow, &asks, ARG_EQUIP, equipped, plain)?;
    let give = when(flow, &asks, ARG_TAKE, take, give)?;
    let give = when(flow, &asks, ARG_GIVE, give, run)?;
    let notice = shows.branch(flow, |flow, name, yes, no| when(flow, &asks, name, yes, no))?;
    let head = when(flow, &asks, ARG_NOTICE, notice, give)?;
    flow.entry_points.push(EntryPoint {
        name: arg(DEV_EVENT),
        main: Some(head),
        vars: vec![],
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::{actor, field, flow};
    use oot_api::{GetEpona, GetStoneOfFire, GotoHyruleCastle, SageOfSpirit};
    use zootr_hook::Notice;

    /// Every event any of `flow`'s entries reaches.
    fn reached(flow: &Flowchart) -> BTreeSet<u16> {
        (flow.entry_points.iter())
            .flat_map(|e| flows::reachable_from(flow, e.main))
            .collect()
    }

    #[test]
    fn a_quest_row_names_its_file_and_an_empty_id_none() {
        assert_eq!(
            challenge_of("Work/Challenge/FakeQuest.row"),
            Some("FakeQuest")
        );
        assert_eq!(challenge_of(""), None);
        assert_eq!(challenge_of("Work/Challenge/"), None);
    }

    #[test]
    fn a_quest_the_opening_moves_on_never_moves_back() {
        let Some(romfs) = dev_dump() else { return };
        let all = Flows::shared(&romfs).unwrap();
        let mut rewrites = Rewrites::new();
        let trail = named(GetStoneOfFire::DeathMtTrailIn);
        hold(&romfs, &mut rewrites, &all, &[trail]).unwrap();
        let earlier = [
            GetStoneOfFire::Ready,
            GetStoneOfFire::KakarikoVillageNpc,
            GetStoneOfFire::KakarikoVillageLetter,
        ];
        let sets = |flow: &Flowchart, steps: &[Step]| {
            let reached = reached(flow);
            (steps.iter().flat_map(|&s| moves_to(flow, s))).any(|e| reached.contains(&e))
        };
        // Impa's send-off moved it back before.
        assert!(sets(&all.charts[&**flow::DOOR_OF_TIME], &earlier));
        let after = |name: &str| flows::current(&romfs, &rewrites, name).unwrap();
        for name in all.charts.keys() {
            assert!(!sets(&after(name), &earlier), "{name} still moves it back");
        }
        let door = after(flow::DOOR_OF_TIME);
        // Its own step, the Door of Time's, stays.
        assert!(
            running(&door, PROGRESS)
                .iter()
                .any(|e| reached(&door).contains(e))
        );
        // The trail's arrival still moves it on.
        let fire = after(flow::GET_STONE_OF_FIRE);
        assert!(sets(&fire, &[GetStoneOfFire::DeathMtTrailNpc]));
    }

    #[test]
    fn epona_won_at_the_start_stays_won() {
        let Some(romfs) = dev_dump() else { return };
        let all = Flows::shared(&romfs).unwrap();
        let won = named(GetEpona::Complete);
        let epona = won.0.clone();
        let gd = GameData::load(&romfs).unwrap();
        let steps = gd.enum_values(&saved(&epona)).unwrap();
        let (last, earlier) = steps.split_last().unwrap();
        assert_eq!(*last, won.1);
        let mut rewrites = Rewrites::new();
        hold(&romfs, &mut rewrites, &all, &[won]).unwrap();
        let moves = |flow: &Flowchart| {
            let reached = reached(flow);
            (rewinds(flow, &epona, earlier).iter()).any(|e| reached.contains(e))
        };
        // Malon's song, and the grown Malon, whose flow has no quiet end.
        for name in [scene::MELODY_GET_EPONA, actor::NPC_HYLIA_MALON_ADULT] {
            assert!(moves(&all.charts[&**name]), "{name}");
        }
        for name in all.charts.keys() {
            let flow = flows::current(&romfs, &rewrites, name).unwrap();
            assert!(!moves(&flow), "{name} still moves her back");
        }
    }

    #[test]
    fn a_line_is_a_challenge_and_a_step() {
        let step = SageOfSpirit::Step02;
        assert_eq!(parse(&line(step)).unwrap(), named(step));
        let spaced = format!(" {} ", line(step).replace('=', " = "));
        assert_eq!(parse(&spaced).unwrap(), named(step));
        for bad in [
            &**flow::SAGE_OF_SPIRIT,
            "=Step02",
            format!("{}=", flow::SAGE_OF_SPIRIT).as_str(),
            "",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_learned_quest_is_listed_with_its_steps() {
        let Some(romfs) = dev_dump() else { return };
        let mut gd = GameData::load(&romfs).unwrap();
        assert!(quests(&gd).is_empty(), "nothing learned yet");
        learn(&romfs, &mut gd).unwrap();
        let quests = quests(&gd);
        let (quest, step) = named(SageOfSpirit::Step02);
        let steps = &quests[&quest];
        assert!(steps.contains(&step), "{steps:?}");
        assert!(quests.contains_key(&**flow::GOTO_HYRULE_CASTLE));
    }

    #[test]
    fn a_quest_and_its_steps_must_exist() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        for step in [SageOfSpirit::Step02, GotoHyruleCastle::Step02] {
            let (quest, step) = named(step);
            check(&gd, &quest, &step).unwrap();
        }
        let err = check(&gd, "SageOfNothing", "Step02").unwrap_err();
        assert!(err.to_string().contains("isn't a quest"), "{err}");
        let err = check(&gd, flow::SAGE_OF_SPIRIT, "Step99").unwrap_err();
        let err = err.to_string();
        assert!(
            err.contains("Step99") && err.contains(SageOfSpirit::Step02.name()),
            "{err}"
        );
        let lines = [
            line(SageOfSpirit::Step02),
            format!("{}=Nope", flow::GOTO_HYRULE_CASTLE),
        ];
        let err = parse_all(&gd, &lines).unwrap_err();
        assert!(
            format!("{err:#}").contains(&format!("{}=Nope", flow::GOTO_HYRULE_CASTLE)),
            "{err:#}"
        );
    }

    /// A switch's params, and the events its cases go to.
    fn asked(flow: &Flowchart, at: u16) -> (&Params, [u16; 2]) {
        match &flow.events[at as usize].kind {
            EventKind::Switch { params, cases, .. } => match cases[..] {
                [(0, yes), (1, no)] => (params, [yes, no]),
                ref other => panic!("{other:?}"),
            },
            other => panic!("not a switch: {other:?}"),
        }
    }

    /// The argument a switch asks.
    fn asks(flow: &Flowchart, at: u16) -> (Value, [u16; 2]) {
        let (params, cases) = asked(flow, at);
        let held = params.iter().find(|(k, _)| k == field::BOOL_VALUE).unwrap();
        (held.1.clone(), cases)
    }

    fn param<'a>(flow: &'a Flowchart, at: u16, key: &str) -> &'a Value {
        let EventKind::Action { params, .. } = &flow.events[at as usize].kind else {
            panic!("not an action")
        };
        &params.iter().find(|(k, _)| k == key).unwrap().1
    }

    fn argument(name: &str) -> Value {
        Value::Argument(name.into())
    }

    /// The map change flow with the dev branches, and its first event before.
    fn branched(romfs: &Romfs) -> (Flowchart, Flowchart, u16) {
        let before = flows::load(romfs, BANC).unwrap().unwrap();
        let was = (before.entry_points.iter())
            .find(|e| e.name == ENTRY)
            .unwrap()
            .main
            .unwrap();
        let mut rewrites = Rewrites::new();
        dev_branch(romfs, &mut rewrites).unwrap();
        let data = &rewrites[&flows::rel(BANC)];
        let flow = Flowchart::parse(data).unwrap().unwrap();
        assert_eq!(Flowchart::parse(&flow.to_bytes()).unwrap().unwrap(), flow);
        (before, flow, was)
    }

    /// The first event of the dev entry.
    fn head(flow: &Flowchart) -> u16 {
        let dev = arg(DEV_EVENT);
        let entry = flow.entry_points.iter().find(|e| e.name == dev).unwrap();
        entry.main.unwrap()
    }

    /// The give branch: where ZootrNotice false, asked first, goes.
    fn past_notice(flow: &Flowchart) -> u16 {
        let (notice, [_, rest]) = asks(flow, head(flow));
        assert_eq!(notice, argument("ZootrNotice"));
        rest
    }

    /// The action at `at`, and the event after it.
    fn then(flow: &Flowchart, at: u16) -> Option<u16> {
        let EventKind::Action { next, .. } = &flow.events[at as usize].kind else {
            panic!("event {at} isn't an action")
        };
        *next
    }

    #[test]
    fn a_dev_branch_shows_a_notice_first() {
        let Some(romfs) = dev_dump() else { return };
        let (_, flow, _) = branched(&romfs);
        let (_, [notice, _]) = asks(&flow, head(&flow));
        let (asked, [summary, popup]) = asks(&flow, notice);
        assert_eq!(asked, argument("ZootrSummary"));
        assert_eq!(
            param(&flow, popup, flag::ACTOR_NAME),
            &argument("ZootrActor")
        );
        let banner = then(&flow, popup).expect("the popup goes on to the banner");
        let kind = |notice| Value::Int(vec![crate::notice::banner(notice).kind]);
        assert_eq!(param(&flow, banner, field::TYPE), &kind(Notice::Item));
        assert_eq!(then(&flow, banner), None, "a notice ends the event");
        let (asked, [mixed, from]) = asks(&flow, summary);
        assert_eq!(asked, argument("ZootrMixed"));
        for (at, notice) in [(mixed, Notice::Mixed), (from, Notice::Summary)] {
            assert_eq!(param(&flow, at, field::TYPE), &kind(notice));
            assert_eq!(then(&flow, at), None, "a summary has no popup");
        }
    }

    #[test]
    fn a_doorways_map_change_reads_no_hook_argument() {
        let Some(romfs) = dev_dump() else { return };
        let (_, flow, was) = branched(&romfs);
        let (_, main) = entry(&flow).unwrap();
        assert_eq!(main, was, "the map change starts where it did");
        let read = |e: u16| match &flow.events[e as usize].kind {
            EventKind::Switch { params, .. } | EventKind::Action { params, .. } => params
                .iter()
                .any(|(_, v)| matches!(v, Value::Argument(a) if a.starts_with("Zootr"))),
            _ => false,
        };
        let reads: Vec<u16> = (flows::reachable_from(&flow, Some(main)).into_iter())
            .filter(|&e| read(e))
            .collect();
        assert!(
            reads.is_empty(),
            "a doorway reads a hook argument at {reads:?}"
        );
    }

    #[test]
    fn a_dev_branch_runs_the_step_when_it_isnt_a_give() {
        let Some(romfs) = dev_dump() else { return };
        let (before, flow, _) = branched(&romfs);
        // Give is next, and ZootrGive false runs the step.
        let (give, [_, run]) = asks(&flow, past_notice(&flow));
        assert_eq!(give, argument("ZootrGive"));
        let EventKind::Action { next, .. } = &flow.events[run as usize].kind else {
            panic!("no step")
        };
        assert_eq!(*next, None);
        for (key, arg) in [
            (field::CHALLENGE_NAME, "ZootrChallenge"),
            (field::STEP_NAME, "ZootrStepName"),
        ] {
            assert_eq!(param(&flow, run, key), &argument(arg), "{key}");
        }
        assert_eq!(param(&flow, run, QUIET), &Value::Bool(vec![true]));
        let steps = running(&flow, PROGRESS);
        assert_eq!(steps, [run], "one step in the flow");
        // Nothing else changed: every old event is as it was.
        for (i, e) in before.events.iter().enumerate() {
            assert_eq!(flow.events[i], *e, "event {i}");
        }
    }

    #[test]
    fn a_dev_branch_grants_or_takes_what_the_hook_names() {
        let Some(romfs) = dev_dump() else { return };
        let (_, flow, _) = branched(&romfs);
        let (_, [item, _]) = asks(&flow, past_notice(&flow));
        let (asked, [take, equip]) = asks(&flow, item);
        assert_eq!(asked, argument("ZootrTake"));
        let (asked, [equipped, plain]) = asks(&flow, equip);
        assert_eq!(asked, argument("ZootrEquip"));
        let grants = running(&flow, flows::GRANT);
        assert_eq!(grants.len(), 3, "no other grant joined the flow");
        // The take is the plain grant with `Num=-1`, as a mask sale's.
        assert!(grants.contains(&take));
        assert_eq!(then(&flow, take), None, "a take ends the event");
        assert_eq!(param(&flow, take, "Actor"), &argument("ZootrActor"));
        assert_eq!(param(&flow, take, crate::flows::NUM), &Value::Int(vec![-1]));
        assert_eq!(
            param(&flow, take, field::IS_EQUIP_D_IRECT),
            &Value::Bool(vec![false])
        );
        for (at, equips) in [(equipped, true), (plain, false)] {
            assert!(grants.contains(&at));
            let EventKind::Action { next, .. } = &flow.events[at as usize].kind else {
                unreachable!()
            };
            assert_eq!(*next, None, "a grant ends the event");
            assert_eq!(param(&flow, at, "Actor"), &argument("ZootrActor"));
            assert_eq!(
                param(&flow, at, field::IS_EQUIP_D_IRECT),
                &Value::Bool(vec![equips])
            );
            // One item and no get event, as the opening grants.
            assert_eq!(
                param(&flow, at, field::IS_GET_EVENT),
                &Value::Bool(vec![false])
            );
            assert_eq!(param(&flow, at, crate::flows::NUM), &Value::Int(vec![1]));
        }
    }

    #[test]
    fn a_dev_branch_never_warps() {
        let Some(romfs) = dev_dump() else { return };
        let (_, flow, _) = branched(&romfs);
        let warp = (actor::PLAYER_EVENT, flow::EVENT_PLAYER_WARP_TO_TARGET_ACTOR);
        assert!(
            running(&flow, warp).is_empty(),
            "the hook moves Link itself"
        );
    }

    #[test]
    fn the_hook_and_the_flow_name_the_same_arguments() {
        assert_eq!(
            [arg(DEV_EVENT), arg(ARG_CHALLENGE), arg(ARG_STEP_NAME)],
            ["Rando_Dev", "ZootrChallenge", "ZootrStepName"]
        );
        assert_eq!(
            [arg(ARG_GIVE), arg(ARG_ACTOR), arg(ARG_TAKE), arg(ARG_EQUIP)],
            ["ZootrGive", "ZootrActor", "ZootrTake", "ZootrEquip"]
        );
        assert_eq!(
            [ARG_NOTICE, zootr_hook::ARG_SUMMARY, zootr_hook::ARG_MIXED].map(arg),
            ["ZootrNotice", "ZootrSummary", "ZootrMixed"]
        );
    }
}
