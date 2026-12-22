//! Quest steps a test start moves on. A quest ("challenge") holds a current
//! step that NPCs, gates and AI graphs read, and only the flow action
//! `EventExecuteProgressChallengeStep` moves it: writing the saved
//! `Step_<Challenge>` leaves the quest system on the old one.
//!
//! A new game replays the steps in its opening (see `crate::opening::replay`). A
//! running game runs one through the dev panel: every seed adds a dev entry
//! to the map change flow, which the hook starts with the step's names as
//! arguments.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use oot_api::Step;
use ounce_formats::{Byml, BymlDoc, BymlMap, EventKind, Flowchart, Params, Value};
use ounce_romfs::Romfs;

use crate::actors::row_id;
use crate::checks::str_field;
use crate::flows::{self, Model, running, set};
use crate::gamedata::GameData;
use crate::known::{Name, field, flag, flow, scene};
use crate::rsdb;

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

#[cfg(test)]
mod tests {

    use super::*;
    use crate::game::dev_dump;
    use crate::known::flow;
    use oot_api::{GotoHyruleCastle, SageOfSpirit};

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
}
