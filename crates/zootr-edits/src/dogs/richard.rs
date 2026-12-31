//! Richard, moved out of the Market: missing, he's at his spot, and greeted
//! there he runs home. From then on he's in the Market at night, as the game
//! has him, for Link to lead to his owner.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value as Input};
use ounce_formats::{Flowchart, Link, Value, murmur3};
use ounce_romfs::ModBuilder;
use zootr_ids::dogs::{Dog, Spot};

use super::greet::Counts;
use crate::flows::{self, GAME_DATA, IS_EXP, Model, Rewrites, string};
use crate::gamedata::{GameData, Op};
use crate::graphs::{link_from, logic, node, nodes_made};
use crate::known::{
    ActorName, EntryName, FlagName, ModuleName, Name, actor, entry, field, flag, flow, module,
    scene,
};
use crate::shows;

/// The BoolExp true while he's missing and Link hasn't found him.
pub(super) const MISSING: &str = "Rando_RichardMissing";

/// What says which of [`zootr_ids::dogs::RICHARDS_PLACES`] the game drew.
pub(super) const APPEARS: [&FlagName; 3] = [
    flag::SUB_EVENT_FIND_RICHARD_RANDOM_APPEAR_01,
    flag::SUB_EVENT_FIND_RICHARD_RANDOM_APPEAR_02,
    flag::SUB_EVENT_FIND_RICHARD_RANDOM_APPEAR_03,
];

/// The stray the game leaves out for him at each of them.
pub(super) const LEFT_OUT: [Dog; 3] = [Dog::Biscuit, Dog::Dumpling, Dog::Noodle];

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

/// The nodes in [`DOGS`] that make a dog: the three strays the game leaves out
/// while he has their place, and every stray the seed moved out of the Market.
fn nodes(dogs: impl Iterator<Item = Dog>) -> Vec<(&'static Name, bool)> {
    dogs.filter_map(|dog| Some((dog.stray()?.prefab, true)))
        .collect()
}

/// The strays the game leaves out while he has their place.
fn gives_way() -> Vec<(&'static Name, bool)> {
    nodes(LEFT_OUT.into_iter())
}

/// A stray the seed moved out of the Market: the graph would still make one
/// there, so its node makes none. Its own gate goes first, since a node with
/// one keeps making the dog however the graph reads it.
fn stays_away(dogs: impl Iterator<Item = Dog>) -> Vec<(&'static Name, bool)> {
    nodes(dogs).into_iter().map(|(name, _)| (name, false)).collect()
}

/// Whether he isn't home: `gate` is open, and Link hasn't brought him back.
pub(super) fn lost(gate: &str) -> Vec<Op> {
    let back = flag::SUB_EVENT_FIND_RICHARD_RICHARD_RIVIVAL;
    let read = |name: &str| vec![Op::Bool(murmur3(name))];
    shows::and(read(gate), shows::not(read(back)))
}

/// [`MISSING`]: `gate` is open, and Link hasn't found him.
pub(super) fn missing(gd: &GameData, gate: &str) -> Result<(String, Vec<Op>)> {
    let found = Op::Bool(murmur3(Dog::Richard.found()));
    let program = vec![Op::read(gd, gate)?, found, Op::Not, Op::And];
    Ok((MISSING.into(), program))
}

/// The Market has him only once Link has found him, and until then the stray
/// whose place he'd take.
pub(super) fn waits(builder: &mut ModBuilder) -> Result<()> {
    edit_dogs(builder, once_found)
}

/// Each stray is out beside him while he's missing too: the game leaves out
/// whichever one's place he takes.
pub(super) fn moves_nobody(builder: &mut ModBuilder) -> Result<()> {
    edit_dogs(builder, strays_stay)
}

fn edit_dogs(builder: &mut ModBuilder, edit: fn(&[u8]) -> Result<Vec<u8>>) -> Result<()> {
    let rel = logic(DOGS);
    let new = edit(&builder.read(&rel)?).with_context(|| rel.clone())?;
    builder.write(&rel, &new)
}

/// What a node in [`DOGS`] makes a dog of: whether it's made, and unmade.
const MAKES: [&Name; 2] = [field::LOGIC_CREATE, field::LOGIC_DELETE];

fn strays_stay(module: &[u8]) -> Result<Vec<u8>> {
    nodes_made(module, field::ACTOR_LOGIC_ANIMAL_DOG, MAKES, &gives_way())
}

/// The graph `builder` has, with each of `moved` making no dog in the Market.
pub(super) fn moved_out(builder: &mut ModBuilder, moved: &[Dog]) -> Result<()> {
    let rel = logic(DOGS);
    let was = builder.read(&rel)?;
    let open = nodes_made(&was, field::ACTOR_LOGIC_ANIMAL_DOG, MAKES, &nodes(moved.iter().copied()))
        .with_context(|| rel.clone())?;
    let none = nodes_made(
        &open,
        field::ACTOR_LOGIC_ANIMAL_DOG,
        MAKES,
        &stays_away(moved.iter().copied()),
    )
    .with_context(|| rel.clone())?;
    builder.write(&rel, &none)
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
pub(super) fn flows(rewrites: &mut Rewrites, spot: &Spot, counts: &Counts) -> Result<()> {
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
    };
    rewrites.edit(flow::ANIMAL_DOG, |flow| {
        owner_stays_home(flow)?;
        goes_home(flow, &borrowed, counts)
    })
}

fn goes_home(flow: &mut Flowchart, borrowed: &Borrowed, counts: &Counts) -> Result<()> {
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
    // Only once he's out of sight: found, he's gone from his spot.
    let mut next = counts.mark(flow, Dog::Richard)?;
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
    let missing = || [(GAME_DATA, string(MISSING))];
    let home = is.ask(flow, missing(), next, ends)?;
    flow.link(Link::Next(barks), Some(home))?;
    let first = is.ask(flow, missing(), friendly, asks)?;
    flow.set_start(greeting, Some(first))
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, check};

    use zootr_ids::dogs::RICHARDS_PLACES;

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

    /// Each stray is out with each of his places drawn, and he still is.
    #[test]
    fn in_a_hunt_he_takes_no_strays_place() {
        let Some(romfs) = dev_dump() else { return };
        let was = romfs.read(&logic(DOGS)).unwrap();
        let module = strays_stay(&was).unwrap();
        check(&module).unwrap();
        let dogs = |module: &[u8]| -> Vec<(String, bool)> {
            let g = Graph::parse(module).unwrap();
            let dogs = (g.nodes.iter()).filter(|n| n.name == field::ACTOR_LOGIC_ANIMAL_DOG);
            let made = |n: &ounce_formats::ainb::Node| {
                let create = n.input(field::LOGIC_CREATE).unwrap();
                (
                    n.str(field::INSTANCE_NAME).unwrap().to_owned(),
                    create.sources.is_empty(),
                )
            };
            dogs.map(made).collect()
        };
        // Only his own three places still wait on a flag.
        let wait = |module: &[u8]| {
            let waits = dogs(module).into_iter().filter(|(_, always)| !always);
            let mut names: Vec<String> = waits.map(|(name, _)| name).collect();
            names.sort();
            names
        };
        let his = wait(&module);
        assert_eq!(his.len(), RICHARDS_PLACES.len());
        let left = gives_way().into_iter().map(|(n, _)| n.to_string()).collect();
        let mut both = [his, left].concat();
        both.sort();
        assert_eq!(wait(&was), both);
        assert_eq!(
            dogs(&module).len(),
            Dog::ALL.len() - 1 + RICHARDS_PLACES.len()
        );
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
        let counts = Counts::load(&rewrites, None).unwrap();
        flows(&mut rewrites, &spot, &counts).unwrap();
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
        let marks = flows::running_on(&flow, flows::SET_BOOL, GAME_DATA, &Dog::Richard.found());
        assert_eq!(said.last(), marks.first());
    }

    /// Each moved-out stray's node makes none, and a stray the seed left in
    /// the Market keeps its node as the game has it.
    #[test]
    fn a_stray_moved_out_of_the_market_is_made_nowhere_there() {
        let Some(romfs) = dev_dump() else { return };
        let was = romfs.read(&logic(DOGS)).unwrap();
        let moved = [Dog::Biscuit, Dog::Mochi, Dog::Waffles];
        let open = nodes_made(&was, field::ACTOR_LOGIC_ANIMAL_DOG, MAKES, &nodes(moved.into_iter()))
            .unwrap();
        let none = nodes_made(
            &open,
            field::ACTOR_LOGIC_ANIMAL_DOG,
            MAKES,
            &stays_away(moved.into_iter()),
        )
        .unwrap();
        check(&none).unwrap();
        let made = |module: &[u8], dog: Dog| {
            let g = Graph::parse(module).unwrap();
            let prefab = dog.stray().unwrap().prefab;
            let at = node(&g, (field::ACTOR_LOGIC_ANIMAL_DOG, field::INSTANCE_NAME), prefab).unwrap();
            let input = g.nodes[at].input(field::LOGIC_CREATE).unwrap();
            (input.value == ounce_formats::ainb::Value::Bool(true), input.sources.len())
        };
        for dog in moved {
            assert_eq!(made(&none, dog), (false, 0), "{dog}");
        }
        for &dog in Dog::ALL {
            if dog.stray().is_none() || moved.contains(&dog) {
                continue;
            }
            assert_eq!(made(&none, dog), made(&was, dog), "{dog}");
        }
    }

    #[test]
    fn he_is_missing_while_the_gate_is_open_and_nobody_found_him() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let (name, program) = missing(&gd, flag::NPC_HYLIA_SOLDIER_003_GATE_OPEN).unwrap();
        assert_eq!(name, MISSING);
        assert_eq!(program.len(), 4);
    }
}
