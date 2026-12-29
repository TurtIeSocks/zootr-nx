//! Richard, moved out of the Market: missing, he's at his spot, and greeted
//! there he runs home. From then on he's in the Market at night, as the game
//! has him, for Link to lead to his owner.

use anyhow::{Context, Result};
use oot_api::Placement;
use ounce_formats::ainb::{File, Value as Input};
use ounce_formats::{Flowchart, Link, Value, murmur3};
use ounce_romfs::ModBuilder;
use zootr_ids::dogs::{Dog, Spot};

use crate::flows::{self, GAME_DATA, IS_EXP, Model, Rewrites, SET_BOOL, string};
use crate::gamedata::{GameData, Op};
use crate::graphs::{link_from, logic, node};
use crate::known::{
    ActorName, EntryName, FlagName, ModuleName, actor, entry, field, flag, flow, module, scene,
};

/// The BoolExp true while he's missing and Link hasn't found him.
pub(super) const ROAMS: &str = "Rando_RichardRoams";

/// Where the game has him in the Market while he's missing, by which of
/// [`APPEARS`] it drew.
pub(super) const MISSING: [Placement; 3] = [
    Placement::MarketRichardFirst,
    Placement::MarketRichardSecond,
    Placement::MarketRichardThird,
];

const APPEARS: [&FlagName; 3] = [
    flag::SUB_EVENT_FIND_RICHARD_RANDOM_APPEAR_01,
    flag::SUB_EVENT_FIND_RICHARD_RANDOM_APPEAR_02,
    flag::SUB_EVENT_FIND_RICHARD_RANDOM_APPEAR_03,
];

/// The graph that makes the Market's dogs.
const DOGS: &ModuleName = module::HRL_MARKET_CHILD_DOG_PREFAB_7574;

/// What a greeting starts with: no dog follows Link any more.
const DISMISS: (&ActorName, &EntryName) = (
    actor::NPC_EVENT_STARTER,
    entry::EVENT_STRAY_DOG_SET_TAKEN_AWAY_DISABLE_ALL,
);
const SPEAK: (&ActorName, &EntryName) = (actor::NPC_EVENT_STARTER, entry::EVENT_PLAY_AS);
const WAIT: (&ActorName, &EntryName) = (actor::EVENT_SYSTEM_ACTOR, entry::EVENT_WAIT);
const RUN: (&ActorName, &EntryName) = (
    actor::NPC_EVENT_STARTER,
    entry::EVENT_AI_SCHEDULE_MOVE_TO_POS,
);

const PICKS: (&ActorName, &EntryName) = (
    actor::ANIMAL_DOG_RICHARD_01,
    entry::EVENT_TRIGGER_AI_SCHEDULE_SELECT_SCHEDULE,
);

/// How long he answers Link, in frames, 30 a second.
const ANSWERS: i32 = 60;
/// How long he has to run to one end of his path, then to turn for the other,
/// which he fades on the way to.
const RUNS: [i32; 2] = [45, 16];
/// How many times fainter he gets before he's gone, and how long each takes.
const FAINTER: u8 = 8;
const FADES: i32 = 4;
/// His run's speed, as his owner's scene has it.
const GEAR: i32 = 1;

/// [`ROAMS`]: `gate` is open, and Link hasn't found him.
pub(super) fn roams(gd: &GameData, gate: &str) -> Result<(String, Vec<Op>)> {
    let found = Op::Bool(murmur3(Dog::Richard.found()));
    let program = vec![Op::read(gd, gate)?, found, Op::Not, Op::And];
    Ok((ROAMS.into(), program))
}

/// The Market has him only once Link has found him, and until then the stray
/// whose place he'd take.
pub(super) fn write(builder: &mut ModBuilder) -> Result<()> {
    let rel = logic(DOGS);
    let new = once_found(&builder.read(&rel)?).with_context(|| rel.clone())?;
    builder.write(&rel, &new)
}

fn once_found(module: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(module)?;
    let g = f.graph()?;
    let holds = (
        field::HOLD_GAME_DATA_GET_BOOL_SIMPLE,
        field::GAME_DATA_NAME_BOOL,
    );
    let appears = APPEARS.map(|name| node(&g, holds, name));
    let mut found = None;
    for appears in appears {
        let appears = appears?;
        let (all, input, _) = link_from(&g, appears, field::BOOL)?;
        let found = match found {
            Some(found) => found,
            None => {
                let new = f.duplicate(appears)?;
                let name = Input::String(Dog::Richard.found());
                f.set_input(new, field::GAME_DATA_NAME_BOOL, &name)?;
                *found.insert(new)
            }
        };
        f.add_source(all, &input, found, field::BOOL)?;
    }
    f.to_bytes()
}

/// What his greeting borrows from the game's other flows, since the dogs'
/// has none of them.
struct Borrowed {
    /// Lets go of what he was playing.
    picks: Model,
    /// To one end of his path, then the other: wherever on it Link greeted
    /// him, one of them is a way off.
    runs: [Model; 2],
    fade: Model,
    mark: Model,
}

/// Greeted away from the Market, a dog's flow makes his owner beside Link,
/// since it names her and she isn't there. She stays home.
fn owner_stays_home(flow: &mut Flowchart) -> Result<()> {
    let owner = actor::NPC_HYLIA_052_CHILD.get();
    let owner = flow.actors.iter_mut().find(|a| a.name == owner);
    flows::only_if_there(owner.context("the dogs' flow has no owner")?)
}

/// Greeted while he roams, he answers Link, runs home from `spot` and counts
/// as found. His owner stays home, whichever dog Link greets.
pub(super) fn flows(rewrites: &mut Rewrites, spot: &Spot) -> Result<()> {
    let faint = (
        actor::NPC_HYLIA_DAMPE_002,
        entry::EVENT_TRIGGER_SET_MODEL_ALPHA,
    );
    let mut fade = Model::first(&rewrites.flow(flow::GIMMICK_FLOW_GRAVE_YARD)?, faint)?;
    // Every map's stand is the same one, a hand's width apart at most.
    let [x, y, z] = spot.stands.first().context("no stand")?.at;
    let run = Model::first(&rewrites.flow(scene::GERUDO_0010)?, RUN)?;
    let mut picks = Model::first(&rewrites.flow(flow::SUB_EVENT_FIND_RICHARD)?, PICKS)?;
    // An actor of the other flows has none of the settings the game reads as
    // this one starts, and it crashes without them.
    let dog = Model::first(&rewrites.flow(flow::ANIMAL_DOG)?, SPEAK)?.actor;
    fade.actor = dog.clone();
    picks.actor = dog.clone();
    let to = |along: f32| -> Result<Model> {
        let mut run = run.clone();
        run.actor = dog.clone();
        let to = Value::Float(vec![x + along, y, z]);
        flows::set(&mut run.params, "Pos", to)?;
        Ok(run)
    };
    let borrowed = Borrowed {
        picks,
        runs: [to(spot.loops)?, to(-spot.loops)?],
        fade,
        mark: Model::first(&rewrites.flow(flow::SUB_EVENT_FIND_RICHARD)?, SET_BOOL)?,
    };
    rewrites.edit(flow::ANIMAL_DOG, |flow| {
        owner_stays_home(flow)?;
        goes_home(flow, &borrowed)
    })
}

fn goes_home(flow: &mut Flowchart, borrowed: &Borrowed) -> Result<()> {
    let greeting = entry::CORRECT;
    // He takes the greeting's friendly side with no question about the
    // quest: its other side has his owner scold Link, and she isn't here.
    let asks = flow.start(greeting)?;
    let cases = flow.events[asks as usize].kind.cases();
    let friendly = flows::running(flow, DISMISS);
    let friendly = (cases.iter().map(|c| c.1)).find(|e| friendly.contains(e));
    let friendly = friendly.context("his greeting has no friendly side")?;
    let barks = flows::running_on(flow, SPEAK, field::AS_NAME, "Yes");
    let barks = flows::one(flow, barks, "barks")?;
    let ends = flow.next(barks).context("nothing follows his bark")?;

    let is = Model::first(flow, IS_EXP)?;
    let wait = Model::first(flow, WAIT)?;
    let speak = Model::first(flow, SPEAK)?;
    let frames = |n: i32| [(field::FRAMES, Value::Int(vec![n]))];
    let found = string(&Dog::Richard.found());
    let mut next = borrowed.mark.mark(flow, found, None)?;
    for step in 0..FAINTER {
        next = wait.push(flow, frames(FADES), Some(next))?;
        let alpha = f32::from(step) / f32::from(FAINTER);
        let alpha = [(field::ALPHA, Value::Float(vec![alpha]))];
        next = borrowed.fade.push(flow, alpha, Some(next))?;
    }
    for (run, long) in borrowed.runs.iter().zip(RUNS).rev() {
        next = wait.push(flow, frames(long), Some(next))?;
        let how = [
            (field::AS_NAME, string("Run")),
            (field::DESIRED_GEAR, Value::Int(vec![GEAR])),
        ];
        next = run.push(flow, how, Some(next))?;
    }
    // As his owner's scene has it: straight from his bark he only turns.
    next = wait.push(flow, frames(1), Some(next))?;
    let stands = [(field::AS_NAME, string("Wait"))];
    next = speak.push(flow, stands, Some(next))?;
    next = borrowed.picks.push(flow, [], Some(next))?;
    next = wait.push(flow, frames(ANSWERS), Some(next))?;
    let roams = || [(GAME_DATA, string(ROAMS))];
    let home = is.ask(flow, roams(), next, ends)?;
    flow.link(Link::Next(barks), Some(home))?;
    let first = is.ask(flow, roams(), friendly, asks)?;
    flow.set_start(greeting, Some(first))
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, check};

    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn the_market_waits_for_him_to_be_found() {
        let Some(romfs) = dev_dump() else { return };
        let module = once_found(&romfs.read(&logic(DOGS)).unwrap()).unwrap();
        check(&module).unwrap();
        let g = Graph::parse(&module).unwrap();
        let holds = (
            field::HOLD_GAME_DATA_GET_BOOL_SIMPLE,
            field::GAME_DATA_NAME_BOOL,
        );
        let found = node(&g, holds, &Dog::Richard.found()).unwrap();
        for name in APPEARS {
            let appears = node(&g, holds, name).unwrap();
            let (all, input, _) = link_from(&g, appears, field::BOOL).unwrap();
            assert_eq!(g.nodes[all].name, field::OPERATE_AND);
            let reads = &g.nodes[all].input(&input).unwrap().sources;
            assert!(reads.iter().any(|s| s.node == found), "{name}");
        }
    }

    #[test]
    fn greeted_he_runs_home_and_counts_as_found() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        let spot = Spot {
            area: String::new(),
            loops: 2.0,
            street: false,
            stands: vec![zootr_ids::dogs::Stand {
                map: String::new(),
                part: String::new(),
                at: [1.0, 5.0, 3.0],
            }],
        };
        flows(&mut rewrites, &spot).unwrap();
        let flow = rewrites.flow(flow::ANIMAL_DOG).unwrap();
        let was = flows::load(&romfs, flow::ANIMAL_DOG).unwrap().unwrap();
        let first = flow.start(entry::CORRECT).unwrap();
        // Past the gate and found, or before it, he's the game's own.
        let no = flow.case(first, ounce_formats::EventKind::NO).unwrap();
        assert_eq!(no, was.start(entry::CORRECT).unwrap());
        // Roaming, it runs through his bark to the found flag, and nothing
        // in it waits on his owner.
        let mut at = flow.case(first, ounce_formats::EventKind::YES).ok();
        let mut said = vec![];
        while let Some(e) = at {
            let kind = &flow.events[e as usize].kind;
            said.push(e);
            at = match kind {
                ounce_formats::EventKind::Switch { .. } => kind.case(ounce_formats::EventKind::YES),
                ounce_formats::EventKind::Fork { join, .. } => Some(*join),
                _ => flow.next(e),
            };
        }
        let run = flows::running(&flow, RUN);
        assert_eq!(run.len(), 2);
        let owner = (flow.actors.iter()).find(|a| a.name == actor::NPC_HYLIA_052_CHILD.get());
        let made = field::EVENT_MEMBER_CREATE_METHOD.get();
        let made = flows::int(&owner.unwrap().params, made);
        assert_eq!(made, Some(flows::IF_THERE));
        let actors = |f: &Flowchart| f.actors.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        assert_eq!(actors(&flow), actors(&was));
        assert!(run.iter().all(|r| said.contains(r)));
        let marks = flows::running_on(&flow, SET_BOOL, GAME_DATA, &Dog::Richard.found());
        assert_eq!(said.last(), marks.first());
    }

    #[test]
    fn he_roams_while_the_gate_is_open_and_nobody_found_him() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let (name, program) = roams(&gd, flag::NPC_HYLIA_SOLDIER_003_GATE_OPEN).unwrap();
        assert_eq!(name, ROAMS);
        assert_eq!(program.len(), 4);
    }
}
