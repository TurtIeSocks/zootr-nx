//! What adult Link's story waits on in a randomizer, by [`AdultStory`]: its
//! bosses beaten, or the medallions they hold in the game (spec 2026-12-30).
//!
//! Sheik teaches the Prelude of Light in the Temple of Time, Kakariko burns
//! and she teaches the Nocturne of Shadow, and Zelda gives the Light Arrows.
//! The game asks each of a sage's quest. Zelda's scene came one step after the
//! last two sages', and the Prelude's scene sent that step back: beaten before
//! it, they left Zelda never coming. Here her scene asks for what it needs,
//! whether Link walks in or warps there, and nothing sends the quest back.

use anyhow::{Context, Result};
use oot_api::AllSage;
use ounce_formats::ainb::File;
use ounce_formats::{Byml, EventKind, Flowchart, Value};
use ounce_romfs::{ModBuilder, Romfs};

use crate::blue_warps;
use crate::flags::played_flag;
use crate::flows::{self, GAME_DATA, IS_BOOL, IS_EXP, Model, Rewrites};
use crate::gamedata::{self, GameData, Op};
use crate::goals::Goal;
use crate::graphs::{logic, node};
use crate::known::ours::name;
use crate::known::{
    ActorName, EntryName, FlagName, FlowName, ItemName, ModuleName, Name, actor, entry, field,
    flag, flow, module, scene,
};
use crate::settings::{AdultStory, NewGame};
use crate::shows;
use crate::statues::waits;
use crate::steps;

/// Whether the Prelude's scene is due, by medallion.
const PRELUDE_DUE: &str = "ZootrPreludeDue";
/// Whether the Light Arrows' is.
const ARROWS_DUE: &str = "ZootrLightArrowsDue";
/// Adult Link has looked around the Temple of Time. His map waits on it, and
/// it on the quest, so nothing else may start there first.
const LOOKED: &FlowName = scene::TIME_TEMPLE_0065;
/// Opens Zelda's scene, on foot or by the Prelude.
const ZELDA: &FlowName = scene::TIME_TEMPLE_0090;
/// The last two sages' scene, which a warp by the Prelude asks for before it
/// starts Zelda's.
const LAST_SAGES: &FlowName = scene::SAGE_ROOM_0010;
/// Each run that moves the quest to a step it may be past.
const PRELUDE: &FlowName = flow::MARKET_ADULT_FIELD_GET_LIGHT_PRELUDE;
const LAST_SAGE: &EntryName = entry::SAGE_ROOM_ALL_SAGE_LAST_SAGE;
const FOREST: &FlowName = flow::FOREST_TEMPLE_SAGE_OF_FOREST_ESCAPE_FROM_TEMPLE_OUT_SIDE;
/// Sheik has taught the Prelude.
const TAUGHT: &FlagName = flag::MARKET_ADULT_GET_LIGHT_PRELUDE;
/// The Forest Temple's quest is over.
const FOREST_DONE: &FlagName = flag::SAGE_OF_FOREST_IS_COMPLETED_EXP;
/// Kakariko burns.
const BURNING: &FlagName = flag::SAGE_OF_SHADOW_KAKARIKO_BURNING;

/// Sends a quest back to a step.
const ROLLBACK: (&ActorName, &EntryName) = (
    actor::CHALLENGE_SYSTEM_ACTOR,
    entry::EVENT_EXECUTE_ROLLBACK_CHALLENGE_STEP,
);

/// The Prelude's trigger, and the Light Arrows'.
const PRELUDE_GRAPH: &ModuleName = module::MARKET_ADULT_PREFAB_EDC2;
const ARROWS_GRAPH: &ModuleName = module::MARKET_ADULT_PREFAB_C668;
const EXP: (&Name, &Name) = (
    field::HOLD_GAME_DATA_GET_BOOL_EXP_SIMPLE,
    field::GAME_DATA_NAME_BOOL_EXP,
);
const CHECK_STEP: (&Name, &Name) = (
    field::HOLD_CHALLENGE_CURRENT_STEP_CHECK_ORDER,
    field::CHALLENGE_STEP_NAME,
);

/// What each part of the story asks.
struct Needs {
    prelude: &'static str,
    kakariko: &'static str,
    arrows: &'static str,
}

const BOSSES: Needs = Needs {
    prelude: "beat:phantom-ganon",
    kakariko: "beat:phantom-ganon and beat:volvagia and beat:morpha",
    arrows: "beat:bongo-bongo and beat:twinrova",
};
const MEDALLIONS: Needs = Needs {
    prelude: "item:forest-medallion",
    kakariko: "item:forest-medallion and item:fire-medallion and item:water-medallion",
    arrows: "item:shadow-medallion and item:spirit-medallion",
};

fn by_medallion(new_game: &NewGame) -> bool {
    new_game.randomized && new_game.on.has(AdultStory::Medallions)
}

/// What the Prelude's scene asks: its need, and Sheik's soul while it's kept
/// from Link. A medallion can come before adult Link has looked around the
/// temple, so the scene waits for that too.
pub(crate) fn prelude_asks(new_game: &NewGame, gd: &GameData) -> Result<Vec<Op>> {
    let mut asks = if by_medallion(new_game) {
        let mut held = Goal::parse(MEDALLIONS.prelude)?.program(gd)?;
        held.extend(looked(gd)?);
        held
    } else {
        vec![Op::read(gd, FOREST_DONE)?]
    };
    owning(&mut asks, new_game, name::SOUL_SHEIK);
    Ok(asks)
}

/// And Link has [`LOOKED`].
fn looked(gd: &GameData) -> Result<[Op; 2]> {
    Ok([Op::read(gd, &played_flag(LOOKED))?, Op::And])
}

/// `needs`, and `soul` while it's shuffled.
fn owning(needs: &mut Vec<Op>, new_game: &NewGame, soul: &ItemName) {
    if waits(new_game, soul) {
        needs.extend(shows::owned(soul.get()));
        needs.push(Op::And);
    }
}

/// The scenes' programs. Zelda waits for a due Prelude, or both would start on
/// the same step, unless Sheik's soul keeps it from Link. Her own keeps her
/// from him where he warps in, as it does where he walks.
pub fn exps(new_game: &NewGame, gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    if !new_game.randomized {
        return Ok(vec![]);
    }
    let medallions = by_medallion(new_game);
    let mut exps = Vec::new();
    let prelude = prelude_asks(new_game, gd)?;
    if medallions {
        exps.push((PRELUDE_DUE.into(), prelude.clone()));
    }
    let needs = if medallions { MEDALLIONS } else { BOSSES };
    let mut arrows = Goal::parse(needs.arrows)?.program(gd)?;
    arrows.extend(looked(gd)?);
    arrows.extend([Op::read(gd, &played_flag(ZELDA))?, Op::Not, Op::And]);
    owning(&mut arrows, new_game, name::SOUL_ZELDA);
    arrows.extend(prelude);
    arrows.extend([Op::Not, Op::read(gd, TAUGHT)?, Op::Or, Op::And]);
    exps.push((ARROWS_DUE.into(), arrows));
    Ok(exps)
}

/// Kakariko burns by medallion. The Nocturne's scene, the burned village and
/// the graveyard all ask [`BURNING`].
pub fn game_data(root: &mut Byml, gd: &GameData, new_game: &NewGame) -> Result<()> {
    if !by_medallion(new_game) {
        return Ok(());
    }
    let due = Goal::parse(MEDALLIONS.kakariko)?.program(gd)?;
    gamedata::rewrite(root, BURNING, &due)
}

/// Nothing sends the sages' quest back, and a warp by the Prelude starts
/// Zelda's scene only once it's due.
pub fn flows(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if !new_game.randomized {
        return Ok(());
    }
    rewrites.edit(flow::ALL_SAGE, |flow| {
        let rolls = flows::running(flow, ROLLBACK);
        let past = flows::string(flag::ALL_SAGE_IS_AFTER_STEP01_01_EXP);
        unless(flow, PRELUDE, rolls, (IS_EXP, past))?;
        // Zelda's scene ends the quest.
        let moves = steps::moves_to(flow, AllSage::Step02);
        let over = flows::string(&played_flag(ZELDA));
        unless(flow, LAST_SAGE, moves, (IS_BOOL, over))
    })?;
    rewrites.edit(blue_warps::FLOW, |flow| {
        let moves = steps::moves_to(flow, AllSage::Step01_00);
        let past = flows::string(flag::ALL_SAGE_IS_AFTER_STEP01_EXP);
        unless(flow, FOREST, moves, (IS_EXP, past))
    })?;
    let sages = rewrites.flow(flow::ALL_SAGE)?;
    let asks = Model::first(&sages, IS_EXP)?;
    rewrites.edit(scene::SY_OCARINA, |flow| {
        let last = flows::running_on(flow, IS_BOOL, GAME_DATA, &played_flag(LAST_SAGES));
        let at = flows::one(flow, last, "questions about the last sages")?;
        let due = [(GAME_DATA, flows::string(ARROWS_DUE))];
        let cases = vec![(EventKind::YES, flow.case(at, EventKind::YES)?)];
        asks.replace(flow, at, due, cases)
    })
}

/// `run` of `flow` steps over its one of `moves` once `query` says yes of a
/// flag.
fn unless(
    flow: &mut Flowchart,
    run: &str,
    mut moves: Vec<u16>,
    (query, flag): ((&ActorName, &EntryName), Value),
) -> Result<()> {
    let reached = flows::reachable(flow, run)?;
    moves.retain(|e| reached.contains(e));
    let at = flows::one(flow, moves, format_args!("quest moves in {run}"))?;
    let next = match flow.next(at) {
        Some(next) => next,
        None => flows::ending_or_new(flow).context("the sages' flow has no quiet end")?,
    };
    let callers = flow.links_to(at);
    let ask = Model::first(flow, query)?.ask(flow, [(GAME_DATA, flag)], next, at)?;
    flow.link_all(callers, Some(ask))
}

/// Writes the two scenes' triggers asking our programs.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, new_game: &NewGame) -> Result<()> {
    if !new_game.randomized {
        return Ok(());
    }
    let mut edit = |graph: &ModuleName, patch: &dyn Fn(&mut File) -> Result<()>| {
        let rel = logic(graph);
        let mut f = File::parse(&builder.read(&rel)?)?;
        patch(&mut f).with_context(|| rel.clone())?;
        builder.write(&rel, &f.to_bytes()?)
    };
    if by_medallion(new_game) {
        edit(PRELUDE_GRAPH, &prelude)?;
    }
    let model = File::parse(&romfs.read(&logic(PRELUDE_GRAPH))?)?;
    edit(ARROWS_GRAPH, &|f| arrows(f, &model))
}

/// The Prelude's trigger asks [`PRELUDE_DUE`], not the Forest Temple's quest.
fn prelude(f: &mut File) -> Result<()> {
    let forest = node(&f.graph()?, EXP, FOREST_DONE)?;
    f.set_value(forest, EXP.1, PRELUDE_DUE)
}

/// The Light Arrows' area and trigger ask [`ARROWS_DUE`], not the quest's step.
/// `model` has the node to copy.
fn arrows(f: &mut File, model: &File) -> Result<()> {
    let g = f.graph()?;
    let step = node(&g, CHECK_STEP, AllSage::Step02.name())?;
    let readers: Vec<_> = (g.nodes.iter().enumerate())
        .flat_map(|(n, node)| node.inputs.iter().map(move |input| (n, input)))
        .filter(|(_, input)| input.sources.iter().any(|l| l.node == step))
        .map(|(n, input)| (n, input.name.clone()))
        .collect();
    let at = model.find(EXP.0).context("no node to copy")?;
    let due = f.copy_node(model, at)?;
    f.set_value(due, EXP.1, ARROWS_DUE)?;
    for (n, input) in readers {
        f.swap_source(n, &input, (step, field::IS_EQUAL), (due, field::BOOL))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::Graph;

    use super::*;
    use crate::game::dev_dump;
    use crate::graphs::link_from;
    use crate::settings::Setting;

    fn game(pick: AdultStory) -> NewGame {
        let mut new_game = NewGame {
            randomized: true,
            ..Default::default()
        };
        new_game.on.insert(pick);
        new_game
    }

    /// The game's own story: no program, no flow and no graph of ours.
    #[test]
    fn a_game_that_s_no_randomizer_is_left_alone() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        for pick in [AdultStory::Bosses, AdultStory::Medallions] {
            let new_game = NewGame {
                randomized: false,
                ..game(pick)
            };
            assert!(exps(&new_game, &gd).unwrap().is_empty());
            let mut rewrites = Rewrites::new(&romfs);
            flows(&mut rewrites, &new_game).unwrap();
            assert!(rewrites.is_empty() && !by_medallion(&new_game));
        }
    }

    /// Zelda's scene reads what the pick asks, and the Prelude's only by
    /// medallion.
    #[test]
    fn each_scene_reads_what_the_setting_picks() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let program = |goal| Goal::parse(goal).unwrap().program(&gd).unwrap();
        let bosses = exps(&game(AdultStory::Bosses), &gd).unwrap();
        let [(arrows, by_boss)] = &bosses[..] else {
            panic!("only the Light Arrows")
        };
        assert_eq!(arrows, ARROWS_DUE);
        assert!(by_boss.starts_with(&program(BOSSES.arrows)));
        let medallions = exps(&game(AdultStory::Medallions), &gd).unwrap();
        let [(prelude, taught), (arrows, by_medal)] = &medallions[..] else {
            panic!("the Prelude and the Light Arrows")
        };
        assert!(prelude == PRELUDE_DUE && arrows == ARROWS_DUE);
        assert!(taught.starts_with(&program(MEDALLIONS.prelude)));
        assert!(by_medal.starts_with(&program(MEDALLIONS.arrows)));
    }

    /// Zelda's scene asks for each soul only while it's shuffled.
    #[test]
    fn a_shuffled_soul_joins_zelda_s_scene() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let mut souls = game(AdultStory::Bosses);
        let reads = |new_game: &NewGame, soul: &ItemName| {
            let exps = exps(new_game, &gd).unwrap();
            let owned = shows::owned(soul.get());
            exps[0].1.windows(owned.len()).any(|w| w == owned)
        };
        for soul in [name::SOUL_SHEIK, name::SOUL_ZELDA] {
            assert!(!reads(&souls, soul), "{soul}");
        }
        souls.on.insert(Setting::NpcSoulsStory);
        for soul in [name::SOUL_SHEIK, name::SOUL_ZELDA] {
            assert!(reads(&souls, soul), "{soul}");
        }
    }

    /// Kakariko's fire is the bosses' until the medallions bring it.
    #[test]
    fn kakariko_burns_by_medallion() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let burning = |pick| {
            let edited = GameData::edited(&romfs, |root| game_data(root, &gd, &game(pick)));
            edited.unwrap().expr(BURNING).unwrap()
        };
        let own = gd.expr(BURNING).unwrap();
        assert_eq!(burning(AdultStory::Bosses), own);
        assert_ne!(burning(AdultStory::Medallions), own);
    }

    /// Each scene asks how far the quest is before it moves it, and goes on to
    /// what followed.
    #[test]
    fn no_scene_sends_the_quest_back() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        flows(&mut rewrites, &game(AdultStory::Bosses)).unwrap();
        let sages = rewrites.flow(flow::ALL_SAGE).unwrap();
        let warps = rewrites.flow(blue_warps::FLOW).unwrap();
        let past = flag::ALL_SAGE_IS_AFTER_STEP01_01_EXP.get().to_owned();
        let begun = flag::ALL_SAGE_IS_AFTER_STEP01_EXP.get().to_owned();
        let last = steps::moves_to(&sages, AllSage::Step02);
        let forest = steps::moves_to(&warps, AllSage::Step01_00);
        for (flow, moves, past) in [
            (&sages, flows::running(&sages, ROLLBACK), past),
            (&sages, last, played_flag(ZELDA)),
            (&warps, forest, begun),
        ] {
            assert!(!moves.is_empty(), "nothing asks {past}");
            for at in moves {
                let [ounce_formats::Link::Branch(ask, _)] = flow.links_to(at)[..] else {
                    panic!("event {at} isn't asked first")
                };
                assert_eq!(flow.case(ask, EventKind::NO).unwrap(), at);
                let read = flows::held_at(flow, ask, GAME_DATA);
                assert_eq!(read, Some(&flows::string(&past)));
                let over = flow.case(ask, EventKind::YES).unwrap();
                assert_ne!(over, at);
            }
        }
    }

    /// A warp by the Prelude asks our program where it asked for the last sages.
    #[test]
    fn the_prelude_brings_zelda_only_once_she_s_due() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        flows(&mut rewrites, &game(AdultStory::Medallions)).unwrap();
        let flow = rewrites.flow(scene::SY_OCARINA).unwrap();
        let asks = |query, flag: &str| flows::running_on(&flow, query, GAME_DATA, flag).len();
        assert_eq!(asks(IS_EXP, ARROWS_DUE), 1);
        assert_eq!(asks(IS_BOOL, &played_flag(LAST_SAGES)), 0);
    }

    #[test]
    fn the_triggers_read_our_programs() {
        let Some(romfs) = dev_dump() else { return };
        let read = |name| File::parse(&romfs.read(&logic(name)).unwrap()).unwrap();
        let parsed = |f: File| {
            let bytes = f.to_bytes().unwrap();
            ounce_formats::ainb::check(&bytes).unwrap();
            Graph::parse(&bytes).unwrap()
        };
        let model = read(PRELUDE_GRAPH);
        let mut f = read(PRELUDE_GRAPH);
        prelude(&mut f).unwrap();
        let g = parsed(f);
        link_from(&g, node(&g, EXP, PRELUDE_DUE).unwrap(), field::BOOL).unwrap();

        let mut f = read(ARROWS_GRAPH);
        arrows(&mut f, &model).unwrap();
        let g = parsed(f);
        let feeds = |n| {
            let inputs = g.nodes.iter().flat_map(|node| &node.inputs);
            inputs
                .filter(|i| i.sources.iter().any(|l| l.node == n))
                .count()
        };
        assert_eq!(feeds(node(&g, EXP, ARROWS_DUE).unwrap()), 2);
        assert_eq!(
            feeds(node(&g, CHECK_STEP, AllSage::Step02.name()).unwrap()),
            0
        );
    }
}
