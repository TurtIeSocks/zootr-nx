//! The Door of Time at Open or Song. The door only opens at the quest step
//! that also sends Impa and Zelda away, so it reads `OPENED`, a bool its
//! graph already holds: set from the start at Open, by the Song of Time's
//! scene at Song. Either way a new game starts as if Link had met Rauru: the sages' quest
//! under way and the Light Medallion in hand. So every pull of the sword is
//! the plain swap, and the door's quest never ends.
//!
//! Adult Link can put the sword back at once, at Closed too in a randomizer.
//! The pedestal waited for the Forest Temple and Sheik stood on it until the
//! Prelude of Light, while what the temple asks could lie with the child. Now
//! Sheik stands there only for the Prelude's scene: it plays with the one the
//! map places, where the other songs' scenes bring their own.

use anyhow::{Context, Result, ensure};
use oot_api::{DoorOfTime, Step};
use ounce_formats::ainb::{File, Graph};
use ounce_formats::{Actor, Byml, EventKind, Flowchart, Params, Value, murmur3};

use crate::flows::{self, IS_EXP, Model, Rewrites};
use crate::gamedata::{self, GameData, Op};
use crate::graphs::{logic, node, relinked};
use crate::known::{
    ActorName, EntryName, FlagName, FlowName, ModuleName, Name, actor, entry, field, flag, flow,
    module,
};
use crate::opening;
use crate::sages;
use crate::settings::{DoorOfTime as Setting, NewGame};
use crate::world::Era;

/// Set when the door opens. A new game at Open starts with it.
pub const OPENED: &FlagName = flag::MARKET_CHILD_TIME_TEMPLE_DOOR_OPENED;
/// While it holds, a song at the altar does nothing: before the quest step
/// the moat scene leads to, and once the door is open.
const DEAF: &FlagName = flag::MARKET_CHILD_TIME_TEMPLE_DOOR_OCARINA_REACTS;
pub(crate) const DOOR: &ModuleName = module::MARKET_COMMON_F252;
const PEDESTAL: &ModuleName = module::MARKET_ADULT_PREFAB_89DA;
const SHEIK: &ModuleName = module::MARKET_ADULT_PREFAB_7F43;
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
const FOREST_DONE: &FlagName = flag::SAGE_OF_FOREST_IS_COMPLETED_EXP;
/// Whether Sheik is away from the pedestal.
const SHEIK_AWAY: &str = "ZootrSheikAway";
/// Sheik has taught the Prelude.
const PRELUDE: &FlagName = flag::MARKET_ADULT_GET_LIGHT_PRELUDE;
/// True from the sages' first step: from the start of a new game, or at
/// Closed once Link has woken as an adult.
const STARTED: &FlagName = flag::ALL_SAGE_IS_AFTER_READY_EXP;
const PROGRESS: &EntryName = entry::EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP;
/// Hides the quest progress banner.
const QUIET: &Name = field::IS_IGNORE_CHALLENGE_PROGRESS_UI;
/// The opening leaves this quest's step to the first swap to adult: while
/// it's under way the forest is silent, child Link included.
const SAGE_OF_FOREST: &FlowName = flow::SAGE_OF_FOREST;
/// The plain swap a sword pull runs once a game is past Rauru.
const CHILD_TO_ADULT: &FlowName = flow::MARKET_CHILD_FIELD_CHILD_TO_ADULT;
/// True once the forest sage's quest has reached Step01.
const FOREST_STARTED: &FlagName = flag::SAGE_OF_FOREST_IS_AFTER_STEP01_EXP;
/// The swap's one Bool: Link is no longer a child.
const SETS_ADULT: (&ActorName, &EntryName) = flows::SET_BOOL;
/// Runs once Link has met Rauru and woken in the temple.
const FIRST_ADULT: (&FlowName, &FlowName) = (flow::ALL_SAGE, flow::MARKET_ADULT_ALL_SAGE_START);

/// Patches one graph file.
type Edit = fn(Vec<u8>) -> Result<Vec<u8>>;
/// What lets adult Link put the sword back at once.
const FREED: [(&ModuleName, Edit); 2] = [(PEDESTAL, pedestal), (SHEIK, sheik)];

/// The door opens on `OPENED` where it opened after the step.
fn door(data: Vec<u8>) -> Result<Vec<u8>> {
    let g = Graph::parse(&data)?;
    let step = node(
        &g,
        (CHECK_STEP, field::CHALLENGE_STEP_NAME),
        OPEN_STEP.name(),
    )?;
    let opened = node(&g, BOOL, OPENED)?;
    relinked(&data, (step, field::IS_AFTER), (opened, "Bool"))
}

/// The pedestal takes the sword back once the quest has started, where it
/// waited for the Forest Temple.
fn pedestal(data: Vec<u8>) -> Result<Vec<u8>> {
    let mut f = File::parse(&data)?;
    let forest = node(&f.graph()?, EXP, FOREST_DONE)?;
    f.set_value(forest, EXP.1, STARTED.get())?;
    f.to_bytes()
}

/// Sheik leaves on [`SHEIK_AWAY`], where the Prelude's lesson sent them off.
/// Their graph already reads `STARTED`, unlinked: it reads ours instead.
fn sheik(data: Vec<u8>) -> Result<Vec<u8>> {
    let g = Graph::parse(&data)?;
    let prelude = node(&g, BOOL, PRELUDE)?;
    let started = node(&g, EXP, STARTED)?;
    let mut f = File::parse(&relinked(&data, (prelude, "Bool"), (started, "Bool"))?)?;
    f.set_value(started, EXP.1, SHEIK_AWAY)?;
    f.to_bytes()
}

/// Whether adult Link can put the sword back at once.
fn freed(new_game: &NewGame) -> bool {
    new_game.door != Setting::Closed || new_game.randomized
}

/// Sheik is away once the Prelude is taught, and from the quest's start until
/// it's due.
pub fn exps(new_game: &NewGame, gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    if !freed(new_game) {
        return Ok(vec![]);
    }
    let mut away = sages::prelude_asks(new_game, gd)?;
    away.extend([Op::Not, Op::read(gd, STARTED)?, Op::And]);
    away.extend([Op::read(gd, PRELUDE)?, Op::Or]);
    Ok(vec![(SHEIK_AWAY.into(), away)])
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
        } else if action != flows::SET_BOOL.1 {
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
        step = flow.act(actor, action, params, Some(step));
    }
    let started = [(flows::GAME_DATA, flows::string(FOREST_STARTED.get()))];
    let ask = Model::first(sages, IS_EXP)?.ask(flow, started, adult, step)?;
    flow.link_all(callers, Some(ask))
}

/// Have the Song of Time open the door whatever the quest says: the song's
/// flow no longer asks for the moat scene, and leaves the quest where it is,
/// since the step it moved to sends Zelda and Impa away.
fn song(flow: &mut Flowchart) -> Result<()> {
    let run = flows::reachable(flow, entry::DOOR_OF_TIME_OPEN_DOOR)?;
    let one = |flow: &Flowchart, what| -> Result<u16> {
        let mut found = flows::running(flow, what);
        found.retain(|e| run.contains(e));
        flows::one(flow, found, format_args!("{} in the song", what.1))
    };
    let asks = one(flow, IS_EXP)?;
    flow.settle(asks, EventKind::YES)?;
    let step = one(flow, (actor::CHALLENGE_SYSTEM_ACTOR, PROGRESS))?;
    flows::step_over(flow, step)
}

/// At Song the altar takes a song until the door is open, whatever the quest
/// says.
pub fn game_data(root: &mut Byml, setting: Setting) -> Result<()> {
    if setting != Setting::Song {
        return Ok(());
    }
    let values = gamedata::program_mut(root, DEAF)?;
    let opened = i64::from(murmur3(OPENED));
    values.retain(|v| {
        (v.as_array().ok())
            .and_then(|i| i.get(1)?.as_int::<i64>().ok())
            .is_some_and(|operand| operand == opened)
    });
    ensure!(values.len() == 1, "{DEAF} doesn't read {OPENED} once");
    Ok(())
}

/// Write `new_game`'s Door of Time: at Closed only the way back, and only in
/// a randomizer. Returns the GameData edits a new game needs.
pub fn write(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<Vec<String>> {
    if freed(new_game) {
        graphs(rewrites, &FREED)?;
    }
    match new_game.door {
        Setting::Closed => return Ok(vec![]),
        Setting::Song => rewrites.edit(flow::DOOR_OF_TIME, song)?,
        Setting::Open => {}
    }
    past_rauru(rewrites, new_game.age == Era::Adult)?;
    let open = (new_game.door == Setting::Open).then(|| format!("{OPENED}=true"));
    Ok(open.into_iter().collect())
}

/// Write each graph with its edit.
fn graphs(rewrites: &mut Rewrites, edits: &[(&ModuleName, Edit)]) -> Result<()> {
    let romfs = rewrites.romfs();
    for (name, patch) in edits {
        let rel = logic(name);
        let patched = patch(romfs.read(&rel)?).with_context(|| rel.clone())?;
        rewrites.insert(rel, patched);
    }
    Ok(())
}

/// Write the door's graph, and replay the first adult flow at the end of
/// the opening, so the game moves the quests itself. Rauru's gift is
/// `gifts::give_all`'s, in the opening.
/// An `adult` start grows up right after the opening, so the forest sage's
/// step comes in the opening too, where it would wait for the first swap.
fn past_rauru(rewrites: &mut Rewrites, adult: bool) -> Result<()> {
    graphs(rewrites, &[(DOOR, door)])?;
    let romfs = rewrites.romfs();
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
    rewrites.edit(opening::OPENING, |flow| opening::before_save(flow, opening))?;
    rewrites.edit(CHILD_TO_ADULT, |flow| start_forest(flow, &sages, forest))
}

#[cfg(test)]
mod tests {
    use oot_api::{AllSage, SageOfForest, SageOfLight};

    use super::*;
    use crate::game::dev_dump;
    use crate::graphs::link_from;
    use crate::known::field;
    use crate::settings::AdultStory;
    use ounce_romfs::Romfs;

    /// `name`'s graph once `patch`ed, its links made as the game's are.
    fn patched(romfs: &Romfs, name: &ModuleName, patch: Edit) -> Graph {
        let bytes = patch(romfs.read(&logic(name)).unwrap()).unwrap();
        ounce_formats::ainb::check(&bytes).unwrap();
        Graph::parse(&bytes).unwrap()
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
    fn the_pedestal_waits_for_nothing_and_sheik_for_the_prelude() {
        let Some(romfs) = dev_dump() else { return };
        let g = patched(&romfs, PEDESTAL, pedestal);
        assert!(node(&g, EXP, FOREST_DONE).is_err());
        let started = node(&g, EXP, STARTED).unwrap();
        let (n, ..) = link_from(&g, started, "Bool").unwrap();
        assert_eq!(g.nodes[n].name, field::INV_BOOL_MODULE);

        let g = patched(&romfs, SHEIK, sheik);
        let away = node(&g, EXP, SHEIK_AWAY).unwrap();
        let (n, input, _) = link_from(&g, away, "Bool").unwrap();
        assert!(g.nodes[n].name == field::ACTOR_LOGIC_NPC && input == field::LOGIC_DELETE);
    }

    /// Sheik is there only while the Prelude is due, by boss or by medallion.
    #[test]
    fn sheik_comes_for_the_prelude() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let new_game_of = |door, randomized, pick| {
            let mut new_game = NewGame {
                door,
                randomized,
                ..Default::default()
            };
            new_game.on.insert(pick);
            new_game
        };
        let away = |door, randomized, pick| {
            let new_game = new_game_of(door, randomized, pick);
            let asks = sages::prelude_asks(&new_game, &gd).unwrap();
            (exps(&new_game, &gd).unwrap(), asks)
        };
        let (none, _) = away(Setting::Closed, false, AdultStory::Bosses);
        assert!(none.is_empty(), "the game's own Sheik stays");
        for (door, randomized, pick) in [
            (Setting::Closed, true, AdultStory::Bosses),
            (Setting::Closed, true, AdultStory::Medallions),
            (Setting::Open, false, AdultStory::Bosses),
        ] {
            let (exps, asks) = away(door, randomized, pick);
            let [(name, program)] = &exps[..] else {
                panic!("only Sheik's")
            };
            assert!(name == SHEIK_AWAY && program.starts_with(&asks));
            assert_eq!(program[asks.len()], Op::Not);
            let scene = sages::exps(&new_game_of(door, randomized, pick), &gd).unwrap();
            let due = scene.iter().find(|(name, _)| name == "ZootrPreludeDue");
            assert!(
                due.is_none_or(|(_, due)| *due == asks),
                "seen before the scene"
            );
        }
    }

    /// Closed writes nothing in a game that's no randomizer, and in one only
    /// the way back. Only Open starts with the door open.
    #[test]
    fn closed_is_the_game_s_own_door() {
        let Some(romfs) = dev_dump() else { return };
        let written = |door, randomized| {
            let mut rewrites = Rewrites::new(&romfs);
            let new_game = NewGame {
                door,
                randomized,
                ..Default::default()
            };
            let flags = write(&mut rewrites, &new_game).unwrap();
            (rewrites, flags)
        };
        let (rewrites, flags) = written(Setting::Closed, false);
        assert!(rewrites.is_empty() && flags.is_empty());
        let (mut closed, flags) = written(Setting::Closed, true);
        assert!(flags.is_empty(), "{flags:?}");
        for (name, _) in FREED {
            assert!(closed.remove(&logic(name)).is_some(), "{name}");
        }
        assert!(closed.is_empty(), "only the way back");
        let (open, flags) = written(Setting::Open, true);
        assert_eq!(flags, [format!("{OPENED}=true")]);
        let (mut song, flags) = written(Setting::Song, true);
        assert!(flags.is_empty(), "{flags:?}");
        // Song is Open plus its own edit of the door's flow.
        assert!(song.remove(&flows::rel(flow::DOOR_OF_TIME)).is_some());
        assert_eq!(*song, *open);
    }

    /// At Song, the right melody sets `OPENED` with no word from the quest,
    /// and the quest stays put.
    #[test]
    fn the_song_alone_opens_the_door() {
        let Some(romfs) = dev_dump() else { return };
        let mut flow = flows::timeline(&romfs, flow::DOOR_OF_TIME).unwrap();
        let run = |flow: &Flowchart, what| {
            let run = flows::reachable(flow, entry::DOOR_OF_TIME_OPEN_DOOR).unwrap();
            let on = flows::running(flow, what).into_iter();
            on.filter(|e| run.contains(e)).count()
        };
        let step = (actor::CHALLENGE_SYSTEM_ACTOR, PROGRESS);
        assert_eq!((run(&flow, IS_EXP), run(&flow, step)), (1, 1));
        song(&mut flow).unwrap();
        assert_eq!((run(&flow, IS_EXP), run(&flow, step)), (0, 0));
        assert_eq!(run(&flow, flows::SET_BOOL), 1, "it still opens the door");
        let melody = (
            actor::GAME_SYSTEM_ACTOR,
            entry::EVENT_QUERY_IS_RECOMMENDED_MELODY,
        );
        assert_eq!(run(&flow, melody), 1, "it still asks for the song");
    }

    /// At Song the altar is deaf only once the door is open. The other picks
    /// leave the game's own rule.
    #[test]
    fn the_altar_takes_the_song_at_any_step() {
        let Some(romfs) = dev_dump() else { return };
        let deaf = murmur3(DEAF);
        let reads = |setting| {
            let gd = GameData::edited(&romfs, |root| game_data(root, setting)).unwrap();
            (gd.exp_inputs(deaf), gd.expr_of(deaf).unwrap())
        };
        let opened = murmur3(OPENED);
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
        let mut rewrites = Rewrites::new(romfs);
        past_rauru(&mut rewrites, adult).unwrap();
        let flow = ounce_formats::Flowchart::parse(&rewrites[&flows::rel(opening::OPENING)])
            .unwrap()
            .unwrap();
        let steps: Vec<_> = flows::running(&flow, (actor::CHALLENGE_SYSTEM_ACTOR, PROGRESS))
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
        let mut rewrites = Rewrites::new(&romfs);
        past_rauru(&mut rewrites, false).unwrap();
        let flow = ounce_formats::Flowchart::parse(&rewrites[&flows::rel(CHILD_TO_ADULT)])
            .unwrap()
            .unwrap();
        let adult = flows::only(&flow, SETS_ADULT).unwrap();
        let ask = flows::running(&flow, IS_EXP)[0];
        assert!(
            flows::reachable(&flow, CHILD_TO_ADULT)
                .unwrap()
                .contains(&ask)
        );
        let params = flows::params_of(&flow.events[ask as usize].kind).unwrap();
        assert_eq!(
            flows::param(params, field::GAME_DATA_NAME),
            Some(FOREST_STARTED.get())
        );
        assert_eq!(flow.case(ask, EventKind::YES).unwrap(), adult);
        let step = flow.case(ask, EventKind::NO).unwrap();
        let EventKind::Action { next, params, .. } = &flow.events[step as usize].kind else {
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
