//! Zelda's escape over the drawbridge, and what follows it, in a randomizer
//! (specs 2026-12-28 and 2026-12-30).
//!
//! The game counts beaten bosses for it, as Link leaves two of the three
//! dungeons. Here Hyrule Field asks for what [`ChildStory`] picks: the three
//! bosses beaten in any order, or the three Spiritual Stones, wherever they
//! came from. After it a Closed Door of Time opens once Link holds the Song of
//! Time too, with no song at the altar, and the castle's steel door never
//! shuts.
//!
//! [`NewGame::boss_moat`] leaves all of it as the game has it.

use anyhow::{Context, Result};
use oot_api::{DoorOfTime, Placement, Step};
use ounce_formats::Flowchart;
use ounce_formats::ainb::{File, Value};
use ounce_romfs::{ModBuilder, Romfs};

use crate::checks::PRESENCE;
use crate::door::{DOOR, OPENED};
use crate::flows::{self, GAME_DATA, IS_EXP, Model, Rewrites};
use crate::gamedata::{GameData, Op};
use crate::goals::Goal;
use crate::graphs::{logic, node, nodes_made};
use crate::known::{FlagName, ModuleName, Name, entry, field, flag, flow, module};
use crate::settings::{ChildStory, DoorOfTime as Door, DoorSong, NewGame};
use crate::steps;

/// Whether Zelda's escape is due: Impa has seen Link off, it hasn't come yet,
/// and what the story needs is met.
const DUE: &str = "ZootrMoatDue";
const BOSSES: &str = "beat:gohma and beat:king-dodongo and beat:barinade";
const STONES: &str = "3 of stones";
/// Impa has seen Link off.
const SEEN_OFF: &FlagName = flag::DOOR_OF_TIME_IS_AFTER_STEP01_EXP;
/// The escape is due or over.
const ESCAPED: &FlagName = flag::DOOR_OF_TIME_IS_AFTER_STEP2_2_EXP;
/// Whether a Closed Door of Time opens: the moat's gifts are Link's, it hasn't
/// opened yet, and he holds its song.
const DOOR_DUE: &str = "ZootrDoorDue";
const SONG: &str = "item:song-of-time";
/// The moat's gifts are Link's.
const GIVEN: &FlagName = flag::DOOR_OF_TIME_IS_AFTER_STEP04_EXP;
/// The drawbridge is up for the escape.
const RAISED: &FlagName = flag::IS_HYRULE_FIELD_BRIDGE_CLOSE;

/// The field's drawbridge, and the box before it that starts the escape.
const DRAWBRIDGE: &ModuleName = module::HYRULE_FIELD_CHILD_PREFAB_0CE5;
/// A graph with each node [`Drive::add`] adds.
const MODEL: &ModuleName = module::DEATH_MOUNTAIN_TRAIL_CHILD_PREFAB_FFA7;
/// The castle's steel door: a leaf that's open until the escape, and one
/// that's shut from then on.
const STEEL_DOOR: &ModuleName = module::HYRULE_CASTLE_PREFAB_C03D;
const LEAVES: [(&Name, bool); 2] = [
    (
        field::LAND_HRL_CASTLE_HYRULE_CASTLE_A_DOOR_STEEL_A_D73E,
        true,
    ),
    (
        field::LAND_HRL_CASTLE_HYRULE_CASTLE_A_DOOR_STEEL_A_1F92,
        false,
    ),
];

/// What `new_game` asks before the escape.
fn needs(new_game: &NewGame) -> Result<Goal> {
    Goal::parse(match new_game.on.has(ChildStory::Stones) {
        true => STONES,
        false => BOSSES,
    })
}

/// Whether a Closed door waits on its song held.
fn waits_on_song(new_game: &NewGame) -> bool {
    new_game.door == Door::Closed && new_game.door_song() == DoorSong::Held
}

/// [`DUE`]'s program, and [`DOOR_DUE`]'s where the door waits on it.
pub fn exps(new_game: &NewGame, gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    if new_game.boss_moat {
        return Ok(vec![]);
    }
    let mut due = needs(new_game)?.program(gd)?;
    due.extend([Op::read(gd, SEEN_OFF)?, Op::And]);
    due.extend([Op::read(gd, ESCAPED)?, Op::Not, Op::And]);
    let mut exps = vec![(DUE.into(), due)];
    if waits_on_song(new_game) {
        let mut door = Goal::parse(SONG)?.program(gd)?;
        door.extend([Op::read(gd, GIVEN)?, Op::And]);
        door.extend([Op::read(gd, OPENED)?, Op::Not, Op::And]);
        exps.push((DOOR_DUE.into(), door));
    }
    Ok(exps)
}

/// The dungeons no longer count, and the moat's gifts open a Closed door that
/// asks for no song.
pub fn flows(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if new_game.boss_moat {
        return Ok(());
    }
    let opens_it = new_game.door == Door::Closed && new_game.door_song() == DoorSong::Unasked;
    rewrites.edit(flow::DOOR_OF_TIME, |flow| {
        uncounted(flow)?;
        if opens_it { opens(flow) } else { Ok(()) }
    })
}

/// A cleared dungeon never starts the escape. Before Impa has seen Link off it
/// doesn't move the quest either, which would take her away with what she
/// holds, nor once the escape is due: it would go back, and shut the door
/// again.
fn uncounted(flow: &mut Flowchart) -> Result<()> {
    let count = entry::DOOR_OF_TIME_CHECK_STONE_NUM;
    let run = flows::reachable(flow, count)?;
    let due = steps::moves_to(flow, DoorOfTime::Step03);
    let due = flows::one(flow, due, "moves to the escape")?;
    let raises = (flows::running(flow, flows::SET_BOOL).into_iter())
        .filter(|e| run.contains(e))
        .collect();
    let raises = flows::one(flow, raises, "Bools set by the count")?;
    for e in [due, raises] {
        flows::step_over(flow, e)?;
    }
    let first = flow.start(count)?;
    let end = flows::ending_or_new(flow).context("the door's flow has no quiet end")?;
    let asks = Model::first(flow, IS_EXP)?;
    let escaped = [(GAME_DATA, flows::string(ESCAPED))];
    let escaped = asks.ask(flow, escaped, end, first)?;
    let seen_off = [(GAME_DATA, flows::string(SEEN_OFF))];
    let seen_off = asks.ask(flow, seen_off, escaped, end)?;
    flow.set_start(count, Some(seen_off))
}

/// The moat's gifts leave the quest where the altar's song did, and the door
/// open.
fn opens(flow: &mut Flowchart) -> Result<()> {
    let given = steps::moves_to(flow, DoorOfTime::Step05);
    let given = flows::one(flow, given, "moves past the moat's gifts")?;
    let step = flows::string(DoorOfTime::Step06.name());
    flows::set(
        flows::params_mut(&mut flow.events[given as usize].kind),
        field::STEP_NAME,
        step,
    )?;
    flows::set_true_after(flow, given, OPENED)
}

/// Writes the drawbridge asking [`DUE`], a Closed door [`DOOR_DUE`], and the
/// castle's steel door open.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, new_game: &NewGame) -> Result<()> {
    if new_game.boss_moat {
        return Ok(());
    }
    let model = File::parse(&romfs.read(&logic(MODEL))?)?;
    let door = waits_on_song(new_game).then_some(TIME_DOOR);
    for drive in [ESCAPE].into_iter().chain(door) {
        let rel = logic(drive.graph);
        let new = drive.add(&builder.read(&rel)?, &model);
        builder.write(&rel, &new.with_context(|| rel.clone())?)?;
    }
    let rel = logic(STEEL_DOOR);
    let new = open(&builder.read(&rel)?).with_context(|| rel.clone())?;
    builder.write(&rel, &new)
}

/// What a graph sets once a BoolExp of ours holds: a Bool, and the door's quest
/// to a step the graph already asks for.
struct Drive {
    graph: &'static ModuleName,
    exp: &'static str,
    sets: &'static FlagName,
    step: Step,
}

/// Raises the drawbridge for the escape. Only the field may: raised with Link in
/// the Market, the bridge would shut him in.
const ESCAPE: Drive = Drive {
    graph: DRAWBRIDGE,
    exp: DUE,
    sets: RAISED,
    step: DoorOfTime::Step03,
};
/// Opens the door, and leaves the quest where the altar's song did.
const TIME_DOOR: Drive = Drive {
    graph: DOOR,
    exp: DOOR_DUE,
    sets: OPENED,
    step: DoorOfTime::Step06,
};

impl Drive {
    /// `module`, its graph, with what drives it. `model` has each node added.
    fn add(&self, module: &[u8], model: &File) -> Result<Vec<u8>> {
        let mut f = File::parse(module)?;
        let copy = |f: &mut File, class: &Name| -> Result<usize> {
            let at = (model.find(class)).with_context(|| format!("no {class} to copy"))?;
            f.copy_node(model, at)
        };
        let step = self.step.name();
        let quest = {
            let g = f.graph()?;
            let asks = (
                field::HOLD_CHALLENGE_CURRENT_STEP_CHECK_ORDER,
                field::CHALLENGE_STEP_NAME,
            );
            let quest = g.nodes[node(&g, asks, step)?].str(field::CHALLENGE_NAME);
            quest.context("the step's check names no quest")?.to_owned()
        };
        let asked = copy(&mut f, field::HOLD_GAME_DATA_GET_BOOL_EXP_SIMPLE)?;
        f.set_value(asked, field::GAME_DATA_NAME_BOOL_EXP, self.exp)?;
        let raises = copy(&mut f, field::TRIGGER_GAME_DATA_SET_BOOL_TRUE)?;
        f.set_value(raises, field::GAME_DATA_NAME_BOOL, self.sets.get())?;
        let moves = copy(&mut f, field::TRIGGER_CHALLENGE_SET_STEP_NO_EVENT_PAUSE)?;
        f.set_value(moves, field::CHALLENGE_NAME, quest.as_str())?;
        f.set_value(moves, field::STEP_NAME, step)?;
        for driven in [raises, moves] {
            f.set_input(driven, field::IS_DRIVE, &Value::Bool(false))?;
            f.link(driven, field::IS_DRIVE, asked, field::BOOL)?;
        }
        f.to_bytes()
    }
}

/// `module`, the steel door's graph, with only the open leaf ever made.
fn open(module: &[u8]) -> Result<Vec<u8>> {
    let made = [field::LOGIC_CREATE, field::LOGIC_DELETE];
    nodes_made(module, field::ACTOR_LOGIC_SIMPLE_ACTOR, made, &LEAVES)
}

/// The guard who takes his post in that doorway after the escape, where he
/// turns Link away.
const GUARD: Placement = Placement::HCGuardOnceZeldaIsGone;

/// Whether `placed` is the [`GUARD`], who never comes. He needs no statue
/// then ([`crate::statues`]).
pub fn stays_away(new_game: &NewGame, placed: Placement) -> bool {
    !new_game.boss_moat && placed == GUARD
}

/// The [`GUARD`] would be there for a grown Link, and the map is the child's.
pub fn fields(new_game: &NewGame) -> Vec<String> {
    if !stays_away(new_game, GUARD) {
        return vec![];
    }
    let presence = format!("{}.{PRESENCE}", GUARD.hash());
    let child = flag::SEQUENCE_IS_CHILDHOOD;
    vec![
        format!("{presence}.{}={child}", field::FLAG_NAME),
        format!("{presence}.{}=true", field::IS_NEGATION),
    ]
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ounce_formats::EventKind;
    use ounce_formats::ainb::Graph;

    use super::*;
    use crate::checks::{actors, banc_files, hash_of, load_bancs, set_fields};
    use crate::game::dev_dump;

    const SOUGHT: [Step; 2] = [DoorOfTime::Step2_1, DoorOfTime::Step2_2];

    fn game(door: Door) -> NewGame {
        NewGame {
            door,
            ..Default::default()
        }
    }

    /// The door's flow in `new_game`.
    fn edited(romfs: &Romfs, new_game: &NewGame) -> Flowchart {
        let mut rewrites = Rewrites::new(romfs);
        flows(&mut rewrites, new_game).unwrap();
        rewrites.flow(flow::DOOR_OF_TIME).unwrap()
    }

    fn moves(flow: &Flowchart, step: Step) -> usize {
        steps::moves_to(flow, step).len()
    }

    #[test]
    fn the_game_s_own_moat_is_left_alone() {
        let Some(romfs) = dev_dump() else { return };
        let new_game = NewGame {
            boss_moat: true,
            ..Default::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        flows(&mut rewrites, &new_game).unwrap();
        assert!(rewrites.is_empty() && fields(&new_game).is_empty());
        let gd = GameData::load(&romfs).unwrap();
        assert!(exps(&new_game, &gd).unwrap().is_empty());
        assert!(!stays_away(&new_game, GUARD));
    }

    /// The program reads the bosses or the stones, and both of the quest's
    /// bounds.
    #[test]
    fn the_escape_is_due_on_what_the_setting_picks() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let read = |flag: &FlagName| Op::read(&gd, flag).unwrap();
        for (pick, needs) in [(ChildStory::Bosses, BOSSES), (ChildStory::Stones, STONES)] {
            let mut new_game = game(Door::Open);
            new_game.on.insert(pick);
            let [(name, due)] = &exps(&new_game, &gd).unwrap()[..] else {
                panic!("one BoolExp");
            };
            assert_eq!(name, DUE);
            let needs = Goal::parse(needs).unwrap().program(&gd).unwrap();
            assert!(due.starts_with(&needs), "{pick:?}");
            let (seen_off, escaped) = (read(SEEN_OFF), read(ESCAPED));
            let tail = [seen_off, Op::And, escaped, Op::Not, Op::And];
            assert_eq!(due[needs.len()..], tail);
        }
    }

    /// Only a Closed door that asks for its song held reads it.
    #[test]
    fn a_closed_door_is_due_on_its_song() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let door = |new_game: &NewGame| {
            let exps = exps(new_game, &gd).unwrap();
            exps.into_iter().find(|(name, _)| name == DOOR_DUE)
        };
        let (_, due) = door(&game(Door::Closed)).unwrap();
        for op in [Op::read(&gd, GIVEN), Op::read(&gd, OPENED)] {
            assert!(due.contains(&op.unwrap()));
        }
        let songless = NewGame {
            songless_door: true,
            ..game(Door::Closed)
        };
        for new_game in [songless, game(Door::Song), game(Door::Open)] {
            assert!(door(&new_game).is_none());
        }
    }

    /// A dungeon cleared before Impa has seen Link off, or once the escape is
    /// due, leaves the quest where it is, and none starts the escape.
    #[test]
    fn a_cleared_dungeon_counts_only_between_impa_and_the_escape() {
        let Some(romfs) = dev_dump() else { return };
        for door in [Door::Closed, Door::Song, Door::Open] {
            let flow = edited(&romfs, &game(door));
            let count = entry::DOOR_OF_TIME_CHECK_STONE_NUM;
            let run = flows::reachable(&flow, count).unwrap();
            let steps_in = |step| {
                let on = steps::moves_to(&flow, step).into_iter();
                on.filter(|e| run.contains(e)).count()
            };
            assert_eq!(steps_in(DoorOfTime::Step03), 0);
            assert!(SOUGHT.into_iter().all(|s| steps_in(s) == 1));
            let raised = flows::running(&flow, flows::SET_BOOL).into_iter();
            assert_eq!(raised.filter(|e| run.contains(e)).count(), 0);
            let asked = |ask, exp: &FlagName| {
                assert!(flows::running(&flow, IS_EXP).contains(&ask));
                assert_eq!(
                    flows::held_at(&flow, ask, GAME_DATA),
                    Some(&flows::string(exp))
                );
                [EventKind::YES, EventKind::NO].map(|case| flow.case(ask, case).unwrap())
            };
            let [seen_off, not_yet] = asked(flow.start(count).unwrap(), SEEN_OFF);
            assert_eq!(flow.next(not_yet), None, "before Impa, the count ends");
            let [escaped, _] = asked(seen_off, ESCAPED);
            assert_eq!(flow.next(escaped), None, "past it, the count ends");
        }
    }

    /// Only a Closed door that asks no song opens at the moat, and the quest
    /// goes where the sword wants it.
    #[test]
    fn the_moat_s_gifts_open_a_songless_door() {
        let Some(romfs) = dev_dump() else { return };
        for (door, songless_door, at_moat, at_door) in [
            (Door::Closed, true, 0, 2),
            (Door::Closed, false, 1, 1),
            (Door::Song, false, 1, 1),
        ] {
            let new_game = NewGame {
                songless_door,
                ..game(door)
            };
            let flow = edited(&romfs, &new_game);
            assert_eq!(moves(&flow, DoorOfTime::Step05), at_moat, "{door:?}");
            assert_eq!(moves(&flow, DoorOfTime::Step06), at_door, "{door:?}");
        }
    }

    #[test]
    fn a_graph_moves_the_quest_on_our_word() {
        let Some(romfs) = dev_dump() else { return };
        let read = |name: &ModuleName| romfs.read(&logic(name)).unwrap();
        let model = File::parse(&read(MODEL)).unwrap();
        for drive in [ESCAPE, TIME_DOOR] {
            let bytes = drive.add(&read(drive.graph), &model).unwrap();
            ounce_formats::ainb::check(&bytes).unwrap();
            let g = Graph::parse(&bytes).unwrap();
            let reads = (
                field::HOLD_GAME_DATA_GET_BOOL_EXP_SIMPLE,
                field::GAME_DATA_NAME_BOOL_EXP,
            );
            let asked = node(&g, reads, drive.exp).unwrap();
            let driven = (0..g.nodes.len()).filter(|&n| {
                let input = g.nodes[n].input(field::IS_DRIVE);
                input.is_some_and(|i| i.sources.iter().any(|l| l.node == asked))
            });
            assert_eq!(driven.count(), 2, "{}: the Bool and the quest", drive.graph);
        }
    }

    #[test]
    fn the_steel_door_stands_open() {
        let Some(romfs) = dev_dump() else { return };
        let bytes = open(&romfs.read(&logic(STEEL_DOOR)).unwrap()).unwrap();
        ounce_formats::ainb::check(&bytes).unwrap();
        let g = Graph::parse(&bytes).unwrap();
        let leaf = (field::ACTOR_LOGIC_SIMPLE_ACTOR, field::INSTANCE_NAME);
        for (name, made) in LEAVES {
            let at = &g.nodes[node(&g, leaf, name).unwrap()];
            for (input, value) in [(field::LOGIC_CREATE, made), (field::LOGIC_DELETE, false)] {
                let input = at.input(input).unwrap();
                assert!(input.sources.is_empty());
                assert_eq!(input.value, Value::Bool(value), "{name}");
            }
        }
    }

    /// One guard, in the child's castle alone.
    #[test]
    fn the_doorway_s_guard_never_comes() {
        let Some(romfs) = dev_dump() else { return };
        let castle = banc_files(&romfs).unwrap().into_iter();
        let castle = castle.filter(|f| f.contains("/HyruleCastle_"));
        let edits = fields(&game(Door::Closed));
        let mut maps = Vec::new();
        for (rel, doc) in load_bancs(&romfs, castle.collect()) {
            let mut root = Arc::unwrap_or_clone(doc.unwrap()).root;
            if set_fields(&mut root, &edits).unwrap().is_empty() {
                continue;
            }
            maps.push(rel);
            let mut placed = actors(&root).unwrap().iter();
            let guard = placed.find(|a| hash_of(a) == Some(GUARD.hash())).unwrap();
            let gate = crate::world::presence_of(guard).unwrap();
            assert_eq!(gate.flag, flag::SEQUENCE_IS_CHILDHOOD.get());
            assert!(gate.negated);
        }
        assert!(
            !maps.is_empty() && maps.iter().all(|m| !m.contains("Adult")),
            "{maps:?}"
        );
    }
}
