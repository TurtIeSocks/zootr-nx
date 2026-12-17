//! The Goron City spinning pot's heart piece as a check (EIE).
//!
//! The pot makes its prize as the map loads, from the heart piece slot of
//! its own holder, and drops it on the heart piece face. Its own code sets
//! the pot's Bool once that held prize is taken, and stops dropping it
//! after (`main` 0x26eec90, 0x26ee010). A world pickup in the slot drops,
//! but is taken by touch, never sets the Bool and comes back on every load
//! (Mac, 2026-11-21). So the slot holds a stand-in built on the heart
//! piece's own actor, which keeps its take: live, it set the Bool and
//! stayed gone after a reload. The drop scene binds the piece by name, so
//! it names the stand-in too.
//!
//! An item shown a step at a time has a stand-in per step. The slot names
//! the first, and the hook holds the one Link would get (`zootr-hook`'s
//! `game/pot.rs`) by the pot's keyed line ([`line`]). The drop scene can't
//! bind an actor picked as it runs, so from the piece on it has a run per
//! step, each behind its step's gate.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{
    Actor, ActorPack, BymlDoc, EventKind, Flowchart, ModBuilder, Romfs, Value, pack_file,
};
use zootr_hook::GORON_POT as NEW;

use crate::checks::{Drop, ItemCheck};
use crate::flows::{self, GAME_DATA, IS_BOOL, Model, Rewrites, string};
use crate::gamedata::Op;
use crate::known::{Name, actor, field, flag, flow, map, scene};
use crate::progressive::Lines;
use crate::settings::NewGame;
use crate::standins::{self, StandIn, Tables};
use crate::{ammo, gifts, shows};

/// The pot's placement, in child Goron City's static file.
pub const HASH: u64 = 14691060592470890818;
/// The pot.
const POT: &Name = actor::OBJ_GORON_CITY_LARGE_POT_A_01;
/// What it drops: the stand-ins' template.
const PIECE: &Name = actor::OBJ_HEART_PIECE;
/// Set by the pot's own code once its prize is taken.
const TAKEN: &Name = flag::GORON_LARGE_POT_IS_GET_HEART_PIECE;
/// The scene that drops the piece, binding it by name.
const DROP: &Name = scene::GORON_0045;
/// How a scene finds an actor it names, and the way that uses the one in
/// the world and makes none, as it finds Link's ocarina, whichever he has.
const MEMBER: &str = "EventMemberCreateMethod";
const IF_THERE: i32 = 3;
/// A flow asking a Bool, as the scene's gates are asked.
const ASKS: &Name = crate::steps::BANC;
/// The scene's string params naming an actor.
const ACTOR_NAME: &str = "ActorName";
/// The slot's field naming what it holds.
const ACTOR: &str = "Actor";

/// The Banc file the pot is placed in.
fn file() -> String {
    format!(
        "Banc/{}/{}_Static.bcett.byml.zs",
        flag::GORON_CITY,
        map::GORON_CITY_CHILD
    )
}

/// The pot's check, dealt with the freestanding setting like every other
/// heart piece lying in the world.
pub fn check() -> ItemCheck {
    gifts::check(file(), flag::GORON_CITY, HASH, POT.to_string(), PIECE)
}

/// Whether `check` is the pot's.
pub fn is_pot(check: &ItemCheck) -> bool {
    check.hash == HASH && is_holder(&check.holder)
}

/// Whether `holder` is the pot.
pub fn is_holder(holder: &str) -> bool {
    *holder == **POT
}

/// The Bool the tracker ticks the pot's check by.
pub fn flag_at(hash: u64) -> Option<String> {
    (hash == HASH).then(|| TAKEN.to_string())
}

/// The stand-in for step `k` of what the pot drops. Step 0's is the one
/// the slot names.
fn stand_in(k: usize) -> String {
    match k {
        0 => NEW.to_owned(),
        k => format!("{NEW}_{k}"),
    }
}

/// The BoolExp that's true while Link would get step `k`.
fn gate(k: usize) -> String {
    format!("Rando_GoronPot_{k}")
}

/// What the pot drops when that isn't its heart piece.
fn dealt(drops: &HashMap<u64, Drop>) -> Option<&str> {
    Some(gifts::item_at(drops, HASH, PIECE)).filter(|item| **item != **PIECE)
}

/// Each step of what the pot drops past its first, by its number, with the
/// program that's true while Link would get it.
fn later_steps(drops: &HashMap<u64, Drop>, lines: Lines) -> Vec<(usize, Vec<Op>)> {
    let steps = dealt(drops).and_then(|item| shows::steps(item, lines));
    let steps = steps.into_iter().flatten().enumerate().skip(1);
    steps.map(|(k, (_, program))| (k, program)).collect()
}

/// The BoolExps the drop scene picks its step by.
pub fn exps(drops: &HashMap<u64, Drop>, lines: Lines) -> Vec<(String, Vec<Op>)> {
    let steps = later_steps(drops, lines).into_iter();
    steps.map(|(k, program)| (gate(k), program)).collect()
}

/// The hook's keyed line for what the pot drops, when that's shown a step
/// at a time: each step's stand-in, with the pouch name owning it means.
pub fn line(drops: &HashMap<u64, Drop>, lines: Lines) -> Option<Vec<(String, String)>> {
    let item = dealt(drops)?;
    if let Some(line) = ammo::line(item, lines) {
        // The red rupee's, then the ammo's at every level that fires it.
        let steps = line.into_iter().enumerate();
        return Some(steps.map(|(i, (_, p))| (stand_in(i.min(1)), p)).collect());
    }
    let levels = lines.climbs(item)?.iter().enumerate();
    Some(
        levels
            .map(|(k, (_, pouch))| (stand_in(k), pouch.to_string()))
            .collect(),
    )
}

/// Have the pot drop what the seed deals it, as a stand-in built on the
/// heart piece, one per step of an item shown a step at a time.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    drops: &HashMap<u64, Drop>,
    new_game: &NewGame,
) -> Result<()> {
    let Some(item) = dealt(drops) else {
        return Ok(());
    };
    let steps = shows::steps(item, Lines::of(new_game));
    let shown = match &steps {
        Some(steps) => steps.iter().map(|(step, _)| *step).collect(),
        None => vec![item],
    };
    for (k, shown) in shown.into_iter().enumerate() {
        StandIn {
            name: &stand_in(k),
            template: ActorPack::load(romfs, PIECE)?,
            item: standins::item_pack(romfs, shown, new_game)?,
            price: None,
            // Its drop has no placement of its own: the body moves.
            stand: standins::Stand::Body,
            display: false,
        }
        .build(builder, tables)
        .with_context(|| format!("the Goron pot's stand-in for {shown}"))?;
    }
    hold(romfs, builder)
}

/// Name the stand-ins in the drop scene, when the seed deals the pot
/// something else.
pub fn rename(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    drops: &HashMap<u64, Drop>,
    lines: Lines,
) -> Result<()> {
    if dealt(drops).is_none() {
        return Ok(());
    }
    let asks = flows::timeline(romfs, ASKS)?;
    let at = flows::switch(&asks, IS_BOOL).with_context(|| format!("{ASKS} asks no Bool"))?;
    let asks = flows::model(&asks, IS_BOOL, at)?;
    let later: Vec<usize> = (later_steps(drops, lines).iter()).map(|s| s.0).collect();
    flows::edit(romfs, rewrites, DROP, |flow| bind(flow, &asks, &later))
}

/// Bind the stand-ins wherever `flow` binds the heart piece: its actor, and
/// the params naming it. Each step of `later` gets a run of its own from
/// the piece's first event on, behind its gate, asked as `asks` does.
fn bind(flow: &mut Flowchart, asks: &Model, later: &[usize]) -> Result<()> {
    let piece = (flow.actors.iter()).position(|a| a.name == **PIECE);
    let piece = piece.with_context(|| format!("{} has no {PIECE}", flow.name))?;
    let first = flows::only(flow, (PIECE, flow::EVENT_WARP_TO_TARGET_POS_AND_ROT))?;
    let into = flow.links_to(first);
    let mut head = first;
    if !later.is_empty() {
        // Only one step's is there, and the scene would make the others.
        flows::set(
            &mut flow.actors[piece].params,
            MEMBER,
            Value::Int(vec![IF_THERE]),
        )?;
    }
    for &k in later {
        // Its own actor, with the piece's actions, which the copies name
        // by their place among them.
        let own = flow.actors.len() as u16;
        flow.actors.push(Actor {
            name: stand_in(k),
            ..flow.actors[piece].clone()
        });
        let swap = |a| if a == piece as u16 { own } else { a };
        let copies = flows::copy_run(flow, Some(first), &swap);
        for &copy in copies.values() {
            name(&mut flow.events[copy as usize].kind, &stand_in(k))?;
        }
        let mut params = asks.params.clone();
        flows::set(&mut params, GAME_DATA, string(&gate(k)))?;
        let (actor, query) = flow.query(&asks.actor, flows::IS_EXP.1);
        // Case 0 is true.
        head = flow.push(EventKind::Switch {
            actor,
            query,
            params,
            cases: vec![(0, copies[&first]), (1, head)],
        });
    }
    flow.actors[piece].name = NEW.into();
    for event in &mut flow.events {
        name(&mut event.kind, NEW)?;
    }
    into.into_iter().try_for_each(|l| flow.link(l, Some(head)))
}

/// Name `to` wherever `event` names the heart piece.
fn name(event: &mut EventKind, to: &str) -> Result<()> {
    let EventKind::Action { params, .. } = event else {
        return Ok(());
    };
    if flows::param(params, ACTOR_NAME) == Some(PIECE) {
        flows::set(params, ACTOR_NAME, string(to))?;
    }
    Ok(())
}

/// Name the stand-in in the pot's heart piece slot.
fn hold(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let pack = ActorPack::load(romfs, POT)?;
    let path = standins::path_of(&pack, field::ACTOR_HOLDER_REF)?;
    let old = standins::raw(&pack, &path)?;
    let new = held(&old)?;
    builder.resize(&path, old.len(), new.len())?;
    let mut writer = pack.writer();
    writer.add_file(path, new);
    builder.write(&pack_file(POT), &writer.to_binary())
}

/// The pot's holder file `old`, its heart piece slot naming the stand-in.
fn held(old: &[u8]) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(old)?;
    let slot = (doc.root.as_mut_map()?)
        .get_mut(&**field::ACTOR_HOLD_SETTINGS)
        .and_then(|s| s.as_mut_map().ok())
        .and_then(|s| s.get_mut(&**field::PRIZE_HEART_PIECE))
        .with_context(|| format!("{POT} has no {}", field::PRIZE_HEART_PIECE))?;
    slot.as_mut_map()?
        .insert(ACTOR.into(), standins::pouch_actor(NEW));
    Ok(doc.to_binary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{GYAML, actors, hash_of, str_field};
    use crate::game::dev_dump;
    use crate::known::item;

    #[test]
    fn the_pot_stands_where_its_check_says() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let doc = BymlDoc::parse(&romfs.read(&file()).unwrap()).unwrap();
        let actors = actors(&doc.root).unwrap();
        let placed = actors.iter().find(|a| hash_of(a) == Some(HASH));
        assert_eq!(str_field(placed.unwrap(), GYAML), Some(POT.get()));
    }

    #[test]
    fn the_slot_names_the_stand_in() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let pack = ActorPack::load(&romfs, POT).unwrap();
        let path = standins::path_of(&pack, field::ACTOR_HOLDER_REF).unwrap();
        let new = held(&standins::raw(&pack, &path).unwrap()).unwrap();
        let doc = BymlDoc::parse(&new).unwrap();
        let slot = &doc.root.as_map().unwrap()[&**field::ACTOR_HOLD_SETTINGS]
            .as_map()
            .unwrap()[&**field::PRIZE_HEART_PIECE];
        let actor = slot.as_map().unwrap()[ACTOR].as_string().unwrap();
        assert!(actor.contains(&format!("/{NEW}.")), "{actor}");
    }

    #[test]
    fn the_drop_scene_binds_the_stand_in() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let flow = scene(&romfs, item::BOOMERANG);
        assert!(flow.actors.iter().any(|a| a.name == NEW));
        assert!(!flow.actors.iter().any(|a| a.name == **PIECE));
        assert_eq!(flows::switch(&flow, flows::IS_EXP), None);
        assert_eq!(bound(&flow, flow.entry_points[0].main), [NEW]);
    }

    fn deal(item: &str) -> HashMap<u64, Drop> {
        HashMap::from([(HASH, Drop::from(item.to_owned()))])
    }

    /// The drop scene of a seed that deals the pot `item`, read back.
    fn scene(romfs: &Romfs, item: &str) -> Flowchart {
        let mut rewrites = Rewrites::default();
        rename(romfs, &mut rewrites, &deal(item), Lines::climbing()).unwrap();
        flows::current(romfs, &rewrites, DROP).unwrap()
    }

    /// The pieces and stand-ins the events from `start` on act on or name.
    fn bound(flow: &Flowchart, start: Option<u16>) -> Vec<String> {
        let mut names = std::collections::BTreeSet::new();
        for e in flows::runs_itself(flow, start) {
            if let EventKind::Action { actor, params, .. } = &flow.events[e as usize].kind {
                names.insert(flow.actor_of(*actor).name.clone());
                names.extend(flows::param(params, ACTOR_NAME).map(str::to_owned));
            }
        }
        names.retain(|n| n.starts_with(NEW) || **n == **PIECE);
        names.into_iter().collect()
    }

    #[test]
    fn the_drop_scene_has_a_run_per_step_behind_its_gate() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        for (item, steps) in [
            (item::HOOKSHOT, 2),
            (item::BOMB_BAG_SMALL, 3),
            (actor::T_BOX_ARROW_BUNDLE_SMALL, 2),
        ] {
            let flow = scene(&romfs, item);
            let asks = flows::running(&flow, flows::IS_EXP);
            assert_eq!(asks.len(), steps - 1, "{item}");
            let mut last = None;
            for at in asks {
                let EventKind::Switch { params, cases, .. } = &flow.events[at as usize].kind else {
                    unreachable!("a query is a switch");
                };
                let k = (1..steps).find(|&k| flows::param(params, GAME_DATA) == Some(&gate(k)));
                assert_eq!(bound(&flow, Some(cases[0].1)), [stand_in(k.unwrap())]);
                // With no gate true, the last question falls to step 0's.
                last = last.or(Some(cases[1].1));
            }
            assert_eq!(bound(&flow, last), [NEW], "{item}");
            let all: Vec<String> = (0..steps).map(stand_in).collect();
            assert_eq!(bound(&flow, flow.entry_points[0].main), all, "{item}");
            for a in flow.actors.iter().filter(|a| a.name.starts_with(NEW)) {
                let found = a.params.iter().find(|p| p.0 == MEMBER).unwrap();
                assert_eq!(found.1, Value::Int(vec![IF_THERE]), "{}", a.name);
            }
            // Every action a copy names is one its own actor has.
            for e in &flow.events {
                if let EventKind::Action { actor, action, .. } = &e.kind {
                    assert!((*action as usize) < flow.actor_of(*actor).actions.len());
                }
            }
        }
    }

    #[test]
    fn freestanding_deals_it_and_the_tracker_knows_its_flag() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let dealt = |freestanding| {
            let new_game = NewGame {
                freestanding,
                ..NewGame::default()
            };
            let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
            checks.iter().any(|c| c.hash == HASH)
        };
        assert!(dealt(true));
        assert!(!dealt(false));
        assert_eq!(flag_at(HASH), Some(TAKEN.to_string()));
        assert_eq!(flag_at(HASH + 1), None);
    }

    #[test]
    fn the_shuffle_takes_it_with_any_item() {
        needs_names!();
        let open = crate::narrowing::Let::of(&NewGame::default());
        assert!(crate::narrowing::shuffleable(&check(), open));
        for item in [item::HOOKSHOT, item::BOOMERANG, item::DUNGEON_SMALL_KEY] {
            assert!(crate::narrowing::allowed(&check(), item, true), "{item}");
        }
    }

    /// The hook holds the stand-in of the step `shows::steps` shows, and the
    /// scene has a gate for each past the first.
    #[test]
    fn each_step_has_a_level_in_the_hooks_line_and_a_gate() {
        needs_names!();
        let held = |item: &str, owned: &[&str]| {
            let line = line(&deal(item), Lines::climbing()).unwrap();
            let level = line.iter().rposition(|(_, p)| owned.contains(&p.as_str()));
            let next = level.map_or(0, |i| (i + 1).min(line.len() - 1));
            line[next].0.clone()
        };
        let (hook, long) = (item::HOOKSHOT.get(), item::LONGSHOT.get());
        for dealt in [hook, long] {
            assert_eq!(held(dealt, &[]), NEW);
            assert_eq!(held(dealt, &[hook]), stand_in(1));
            assert_eq!(held(dealt, &[long]), stand_in(1));
            assert_eq!(exps(&deal(dealt), Lines::climbing()).len(), 1);
        }
        let arrows = actor::T_BOX_ARROW_BUNDLE_SMALL.get();
        assert_eq!(held(arrows, &[]), NEW);
        for &(_, bow) in crate::progressive::line(item::RANGE_BOW).unwrap() {
            assert_eq!(held(arrows, &[bow.get()]), stand_in(1), "{bow}");
        }
    }

    #[test]
    fn an_item_shown_one_way_needs_no_line_or_gate() {
        needs_names!();
        let single = Lines {
            progressive: false,
            ..Lines::climbing()
        };
        for (item, lines) in [
            (item::BOOMERANG.get(), Lines::climbing()),
            (item::HOOKSHOT.get(), single),
            (PIECE.get(), Lines::climbing()),
        ] {
            assert_eq!(line(&deal(item), lines), None, "{item}");
            assert!(exps(&deal(item), lines).is_empty(), "{item}");
        }
    }
}
