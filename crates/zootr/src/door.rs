//! The Door of Time at Open or Song. The door only opens at the quest step
//! that also sends Impa and Zelda away, so it reads `OPENED`, a bool its
//! graph already holds: set from the start at Open, by the Song of Time's
//! scene at Song. Either way a new game starts as if Link had met Rauru: the sages' quest
//! under way and the Light Medallion in hand. So every pull of the sword is
//! the plain swap, and the door's quest never ends.
//!
//! Adult Link can put the sword back at once. The pedestal waited for the
//! Forest Temple and Sheik stood on it until the Prelude of Light. Her song
//! scene brings its own Sheik, as all her others do.

use anyhow::{Context, Result, bail, ensure};
use oot_api::{DoorOfTime, Step};
use ounce_formats::ainb::Patch;
use ounce_formats::{Actor, Byml, EventKind, Flowchart, Params, Value, murmur3};
use ounce_romfs::Romfs;

use crate::flows::{self, IS_EXP, Rewrites};
use crate::gamedata;
use crate::graphs::{logic, node, relink};
use crate::known::{Name, field, flag, flow, map};
use crate::settings::DoorOfTime as Setting;
use crate::starting;

/// Set when the door opens. A new game at Open starts with it.
pub const OPENED: &Name = flag::MARKET_CHILD_TIME_TEMPLE_DOOR_OPENED;
/// While it holds, a song at the altar does nothing: before the quest step
/// the moat scene leads to, and once the door is open.
const DEAF: &Name = flag::MARKET_CHILD_TIME_TEMPLE_DOOR_OCARINA_REACTS;
const DOOR: &Name = map::MARKET_COMMON_F252;
const PEDESTAL: &Name = map::MARKET_ADULT_PREFAB_89DA;
const SHEIK: &Name = map::MARKET_ADULT_PREFAB_7F43;
const CHECK_STEP: &Name = field::HOLD_CHALLENGE_CURRENT_STEP_CHECK_ORDER;
/// The step that opens the door.
const OPEN_STEP: Step = DoorOfTime::Step06;
const BOOL: (&Name, &Name) = (
    field::HOLD_GAME_DATA_GET_BOOL_SIMPLE,
    field::GAME_DATA_NAME_BOOL,
);
const EXP: (&Name, &Name) = (
    field::HOLD_GAME_DATA_GET_BOOL_EXP_SIMPLE,
    field::GAME_DATA_NAME_BOOL_EXP,
);
const FOREST_DONE: &Name = flag::SAGE_OF_FOREST_IS_COMPLETED_EXP;
/// Sheik leaves once she's taught the Prelude.
const PRELUDE: &Name = flag::MARKET_ADULT_GET_LIGHT_PRELUDE;
/// True from the sages' first step, so from the start of a new game.
const STARTED: &Name = flag::ALL_SAGE_IS_AFTER_READY_EXP;
const SET_BOOL: &Name = flow::EVENT_TRIGGER_SET_GAME_DATA_BOOL;
const PROGRESS: &Name = flow::EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP;
/// Hides the quest progress banner.
const QUIET: &Name = field::IS_IGNORE_CHALLENGE_PROGRESS_UI;
/// The opening leaves this quest's step to the first swap to adult: while
/// it's under way the forest is silent, child Link included.
const SAGE_OF_FOREST: &Name = flow::SAGE_OF_FOREST;
/// The plain swap a sword pull runs once a game is past Rauru.
const CHILD_TO_ADULT: &Name = flow::MARKET_CHILD_FIELD_CHILD_TO_ADULT;
/// True once the forest sage's quest has reached Step01.
const FOREST_STARTED: &Name = flag::SAGE_OF_FOREST_IS_AFTER_STEP01_EXP;
/// The swap's one Bool: Link is no longer a child.
const SETS_ADULT: (&Name, &Name) = (field::GAME_DATA_ACTOR, SET_BOOL);
/// Runs once Link has met Rauru and woken in the temple.
const FIRST_ADULT: (&Name, &Name) = (flow::ALL_SAGE, field::MARKET_ADULT_ALL_SAGE_START);

/// Patches one graph file.
type Edit = fn(Vec<u8>) -> Result<Vec<u8>>;

/// The door opens on `OPENED` where it opened after the step.
fn door(data: Vec<u8>) -> Result<Vec<u8>> {
    let mut patch = Patch::new(data)?;
    let step = node(
        patch.graph(),
        (CHECK_STEP, field::CHALLENGE_STEP_NAME),
        OPEN_STEP.name(),
    )?;
    let opened = node(patch.graph(), BOOL, OPENED)?;
    relink(&mut patch, (step, flag::IS_AFTER), (opened, "Bool"))?;
    Ok(patch.into_bytes())
}

/// The pedestal takes the sword back once the quest has started, where it
/// waited for the Forest Temple.
fn pedestal(data: Vec<u8>) -> Result<Vec<u8>> {
    let mut patch = Patch::new(data)?;
    let forest = node(patch.graph(), EXP, FOREST_DONE)?;
    patch.set_str(forest, EXP.1, STARTED)?;
    Ok(patch.into_bytes())
}

/// Sheik leaves once the quest has started, where she waited to teach the
/// Prelude. Her graph already reads `STARTED`, unlinked.
fn sheik(data: Vec<u8>) -> Result<Vec<u8>> {
    let mut patch = Patch::new(data)?;
    let prelude = node(patch.graph(), BOOL, PRELUDE)?;
    let started = node(patch.graph(), EXP, STARTED)?;
    relink(&mut patch, (prelude, "Bool"), (started, "Bool"))?;
    Ok(patch.into_bytes())
}

/// The events of the first adult flow that set a bool or reach a quest
/// step, as (actor, action, params), with no progress banner.
fn first_adult(flow: &Flowchart) -> Result<Vec<(&Actor, &str, Params)>> {
    let mut events = Vec::new();
    for e in flows::reachable(flow, FIRST_ADULT.1)? {
        let EventKind::Action {
            actor,
            action,
            params,
            ..
        } = &flow.events[e as usize].kind
        else {
            continue;
        };
        let actor = flow.actor_of(*actor);
        let action = actor.actions[*action as usize].as_str();
        let mut params = params.clone();
        if action == PROGRESS {
            flows::set(&mut params, QUIET, Value::Bool(vec![true]))?;
        } else if action != SET_BOOL {
            continue;
        }
        events.push((actor, action, params));
    }
    Ok(events)
}

/// Run `forest` (the forest sage's step) as the swap to adult makes Link an
/// adult, while that quest hasn't reached it yet.
fn start_forest(
    flow: &mut Flowchart,
    sages: &Flowchart,
    forest: Vec<(&Actor, &str, Params)>,
) -> Result<()> {
    ensure!(
        !forest.is_empty(),
        "the first adult flow never starts the forest sage"
    );
    let adult = flows::only(flow, SETS_ADULT)?;
    let callers = flow.links_to(adult);
    let mut step = adult;
    for (actor, action, params) in forest.into_iter().rev() {
        let (actor, action) = flow.action(actor, action);
        step = flow.push(EventKind::Action {
            next: Some(step),
            actor,
            action,
            params,
        });
    }
    let asks = flows::switch(sages, IS_EXP).context("the first adult flow asks no BoolExp")?;
    let asks = flows::model(sages, IS_EXP, asks)?;
    let (actor, query) = flow.query(&asks.actor, asks.name);
    let mut params = asks.params;
    flows::set(
        &mut params,
        field::GAME_DATA_NAME,
        flows::string(FOREST_STARTED.get()),
    )?;
    // Case 0 is true.
    let ask = flow.push(EventKind::Switch {
        actor,
        query,
        params,
        cases: vec![(0, adult), (1, step)],
    });
    for link in callers {
        flow.link(link, Some(ask))?;
    }
    Ok(())
}

/// Have the Song of Time open the door whatever the quest says: the song's
/// flow no longer asks for the moat scene, and leaves the quest where it is,
/// since the step it moved to sends Zelda and Impa away.
fn song(flow: &mut Flowchart) -> Result<()> {
    let run = flows::reachable(flow, field::DOOR_OF_TIME_OPEN_DOOR)?;
    let one = |flow: &Flowchart, what| -> Result<u16> {
        let found = flows::running(flow, what);
        let [e] = found
            .into_iter()
            .filter(|e| run.contains(e))
            .collect::<Vec<_>>()[..]
        else {
            bail!("the song's flow doesn't run {what:?} once");
        };
        Ok(e)
    };
    let asks = one(flow, IS_EXP)?;
    let EventKind::Switch { cases, .. } = &flow.events[asks as usize].kind else {
        unreachable!("a query is a switch")
    };
    // Case 0 is true.
    let past = cases.iter().find(|c| c.0 == 0).map(|c| c.1);
    ensure!(past.is_some(), "the quest check leads nowhere");
    for link in flow.links_to(asks) {
        flow.link(link, past)?;
    }
    let step = one(flow, (field::CHALLENGE_SYSTEM_ACTOR, PROGRESS))?;
    flows::step_over(flow, step)
}

/// At Song the altar takes a song until the door is open, whatever the quest
/// says.
pub fn game_data(root: &mut Byml, setting: Setting) -> Result<()> {
    if setting != Setting::Song {
        return Ok(());
    }
    let values = gamedata::program(root, DEAF)?;
    let opened = i64::from(murmur3(OPENED.as_bytes()));
    values.retain(|v| {
        (v.as_array().ok())
            .and_then(|i| i.get(1)?.as_int::<i64>().ok())
            .is_some_and(|operand| operand == opened)
    });
    ensure!(values.len() == 1, "{DEAF} doesn't read {OPENED} once");
    Ok(())
}

/// Write the Door of Time at `setting`: nothing at Closed. Returns the
/// GameData edits a new game needs.
pub fn write(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    setting: Setting,
    adult: bool,
) -> Result<Vec<String>> {
    match setting {
        Setting::Closed => return Ok(vec![]),
        Setting::Song => flows::edit(romfs, rewrites, flow::DOOR_OF_TIME, song)?,
        Setting::Open => {}
    }
    past_rauru(romfs, rewrites, adult)?;
    let open = (setting == Setting::Open).then(|| format!("{OPENED}=true"));
    Ok(open.into_iter().collect())
}

/// Write the patched graphs, and replay the first adult flow at the end of
/// the opening, so the game moves the quests itself. Rauru's gift is
/// `gifts::give_all`'s, in the opening.
/// An `adult` start grows up right after the opening, so the forest sage's
/// step comes in the opening too, where it would wait for the first swap.
fn past_rauru(romfs: &Romfs, rewrites: &mut Rewrites, adult: bool) -> Result<()> {
    let graphs: [(&Name, Edit); 3] = [(DOOR, door), (PEDESTAL, pedestal), (SHEIK, sheik)];
    for (name, patch) in graphs {
        let rel = logic(name);
        let patched = patch(romfs.read(&rel)?).with_context(|| rel.clone())?;
        rewrites.insert(rel, patched);
    }
    let (name, _) = FIRST_ADULT;
    let sages = flows::timeline(romfs, name)?;
    let (forest, rest): (Vec<_>, Vec<_>) = first_adult(&sages)?.into_iter().partition(|e| {
        e.1 == PROGRESS.get()
            && flows::param(&e.2, field::CHALLENGE_NAME) == Some(SAGE_OF_FOREST.get())
    });
    let opening = match adult {
        true => [rest, forest.clone()].concat(),
        false => rest,
    };
    flows::edit(romfs, rewrites, starting::OPENING, |flow| {
        starting::before_save(flow, opening)
    })?;
    flows::edit(romfs, rewrites, CHILD_TO_ADULT, |flow| {
        start_forest(flow, &sages, forest)
    })
}

#[cfg(test)]
mod tests {
    use oot_api::{AllSage, SageOfForest, SageOfLight};
    use ounce_formats::ainb::Graph;

    use super::*;
    use crate::game::dev_dump;
    use crate::gamedata::GameData;
    use crate::graphs::link_from;
    use crate::known::field;

    fn patched(romfs: &Romfs, name: &Name, patch: Edit) -> Graph {
        Graph::parse(&patch(romfs.read(&logic(name)).unwrap()).unwrap()).unwrap()
    }

    #[test]
    fn the_door_reads_the_bool() {
        let Some(romfs) = dev_dump() else { return };
        let g = patched(&romfs, DOOR, door);
        let opened = node(&g, BOOL, OPENED).unwrap();
        let (n, ..) = link_from(&g, opened, "Bool").unwrap();
        assert_eq!(g.nodes[n].name, field::OPERATE_OR_FIX_INPUT_TRUE);
    }

    #[test]
    fn the_pedestal_and_sheik_wait_for_nothing() {
        let Some(romfs) = dev_dump() else { return };
        let g = patched(&romfs, PEDESTAL, pedestal);
        assert!(node(&g, EXP, FOREST_DONE).is_err());
        let started = node(&g, EXP, STARTED).unwrap();
        let (n, ..) = link_from(&g, started, "Bool").unwrap();
        assert_eq!(g.nodes[n].name, field::INV_BOOL_MODULE);

        let g = patched(&romfs, SHEIK, sheik);
        let started = node(&g, EXP, STARTED).unwrap();
        let (n, input, _) = link_from(&g, started, "Bool").unwrap();
        assert!(g.nodes[n].name == field::ACTOR_LOGIC_NPC && input == field::LOGIC_DELETE);
    }

    /// Closed writes nothing, and only Open starts with the door open.
    #[test]
    fn closed_is_the_game_s_own_door() {
        let Some(romfs) = dev_dump() else { return };
        let written = |setting| {
            let mut rewrites = Rewrites::new();
            let flags = write(&romfs, &mut rewrites, setting, false).unwrap();
            (rewrites, flags)
        };
        let (rewrites, flags) = written(Setting::Closed);
        assert!(rewrites.is_empty() && flags.is_empty());
        let (open, flags) = written(Setting::Open);
        assert_eq!(flags, [format!("{OPENED}=true")]);
        let (mut song, flags) = written(Setting::Song);
        assert!(flags.is_empty(), "{flags:?}");
        // Song is Open plus its own edit of the door's flow.
        assert!(song.remove(&flows::rel(flow::DOOR_OF_TIME)).is_some());
        assert_eq!(song, open);
    }

    /// At Song, the right melody sets `OPENED` with no word from the quest,
    /// and the quest stays put.
    #[test]
    fn the_song_alone_opens_the_door() {
        let Some(romfs) = dev_dump() else { return };
        let mut flow = flows::timeline(&romfs, flow::DOOR_OF_TIME).unwrap();
        let run = |flow: &Flowchart, what| {
            let run = flows::reachable(flow, field::DOOR_OF_TIME_OPEN_DOOR).unwrap();
            let on = flows::running(flow, what).into_iter();
            on.filter(|e| run.contains(e)).count()
        };
        let step = (field::CHALLENGE_SYSTEM_ACTOR, PROGRESS);
        assert_eq!((run(&flow, IS_EXP), run(&flow, step)), (1, 1));
        song(&mut flow).unwrap();
        assert_eq!((run(&flow, IS_EXP), run(&flow, step)), (0, 0));
        assert_eq!(run(&flow, flows::SET_BOOL), 1, "it still opens the door");
        let melody = (
            field::GAME_SYSTEM_ACTOR,
            flow::EVENT_QUERY_IS_RECOMMENDED_MELODY,
        );
        assert_eq!(run(&flow, melody), 1, "it still asks for the song");
    }

    /// At Song the altar is deaf only once the door is open. The other picks
    /// leave the game's own rule.
    #[test]
    fn the_altar_takes_the_song_at_any_step() {
        let Some(romfs) = dev_dump() else { return };
        let deaf = murmur3(DEAF.as_bytes());
        let reads = |setting| {
            let gd = GameData::edited(&romfs, |root| game_data(root, setting)).unwrap();
            (gd.exp_inputs(deaf), gd.expr_of(deaf).unwrap())
        };
        let opened = murmur3(OPENED.as_bytes());
        let (inputs, rule) = reads(Setting::Song);
        assert_eq!(inputs, [opened]);
        assert!(!rule.unwrap().contains('!'), "deaf once it's open");
        let own = GameData::edited(&romfs, |_| Ok(())).unwrap();
        let own = (own.exp_inputs(deaf), own.expr_of(deaf).unwrap());
        assert_eq!(own.0.len(), 2, "the quest step and the door");
        for setting in [Setting::Closed, Setting::Open] {
            assert_eq!(reads(setting), own);
        }
    }

    #[test]
    fn a_new_game_starts_past_rauru() {
        let Some(romfs) = dev_dump() else { return };
        for adult in [false, true] {
            starts_past_rauru(&romfs, adult);
        }
    }

    /// The opening's quest steps, with the forest sage's only for `adult`.
    fn starts_past_rauru(romfs: &Romfs, adult: bool) {
        let mut rewrites = Rewrites::new();
        past_rauru(romfs, &mut rewrites, adult).unwrap();
        let flow = ounce_formats::Flowchart::parse(&rewrites[&flows::rel(starting::OPENING)])
            .unwrap()
            .unwrap();
        let steps: Vec<_> = flows::running(&flow, (field::CHALLENGE_SYSTEM_ACTOR, PROGRESS))
            .into_iter()
            .filter_map(|e| match &flow.events[e as usize].kind {
                EventKind::Action { params, .. } => Some((
                    flows::param(params, field::CHALLENGE_NAME)?,
                    flows::param(params, field::STEP_NAME)?,
                    params
                        .iter()
                        .any(|(k, v)| k == QUIET && *v == Value::Bool(vec![true])),
                )),
                _ => None,
            })
            .collect();
        for want in [AllSage::Step01, SageOfLight::Complete] {
            let quest = crate::steps::quest(want);
            assert!(
                steps.contains(&(&*quest, want.name(), true)),
                "{want:?} not in {steps:?}"
            );
        }
        assert_eq!(
            steps.iter().any(|s| s.0 == SAGE_OF_FOREST),
            adult,
            "{steps:?} moves the forest sage on, adult {adult}"
        );
    }

    #[test]
    fn the_swap_to_adult_starts_the_forest_sage_once() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        past_rauru(&romfs, &mut rewrites, false).unwrap();
        let flow = ounce_formats::Flowchart::parse(&rewrites[&flows::rel(CHILD_TO_ADULT)])
            .unwrap()
            .unwrap();
        let adult = flows::only(&flow, SETS_ADULT).unwrap();
        let ask = flows::switch(&flow, IS_EXP).unwrap();
        assert!(
            flows::reachable(&flow, CHILD_TO_ADULT)
                .unwrap()
                .contains(&ask)
        );
        let EventKind::Switch { params, cases, .. } = &flow.events[ask as usize].kind else {
            unreachable!("a switch runs the query")
        };
        assert_eq!(
            flows::param(params, field::GAME_DATA_NAME),
            Some(FOREST_STARTED.get())
        );
        let (started, step) = (cases[0], cases[1]);
        assert_eq!(started, (0, adult));
        let EventKind::Action { next, params, .. } = &flow.events[step.1 as usize].kind else {
            panic!("the step isn't an action")
        };
        assert_eq!(*next, Some(adult));
        assert_eq!(
            flows::param(params, field::CHALLENGE_NAME),
            Some(SAGE_OF_FOREST.get())
        );
        assert_eq!(
            flows::param(params, field::STEP_NAME),
            Some(SageOfForest::Step01.name())
        );
    }
}
