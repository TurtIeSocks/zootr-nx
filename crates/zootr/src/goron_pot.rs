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

use anyhow::{Context, Result, bail};
use oot_api::Check;
use ounce_formats::{Actor, Byml, BymlDoc, EventKind, Flowchart, Value};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file, pack_path};
use zootr_hook::GORON_POT as NEW;

use crate::actors;
use crate::actors::Tables;
use crate::checks::{Drop, ItemCheck};
use crate::flows::{self, GAME_DATA, IS_BOOL, Model, Rewrites, string};
use crate::gamedata::Op;
use crate::known::{Name, actor, field, flag, flow, map, scene};
use crate::progressive::Lines;
use crate::settings::NewGame;
use crate::standins::{self, StandIn};
use crate::{ammo, gifts, low, shows};

/// The pot's placement, in child Goron City's static file.
pub const HASH: Check = Check::GCPotFreestandingPoH;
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
/// The scene's param for the spot it sets the piece down on.
const POSITION: &str = "Position";
/// The slot's field naming what it holds.
const ACTOR: &str = "Actor";
/// The pot's own parameters, and how far off the scene's spot it lays a
/// dropped prize after a load: nowhere, as its file leaves it out.
const PARAMETERS: &str = "GoronLargePotParameter";
const LAID: &str = "HeartPieceDropPosOffset";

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
    gifts::check(
        file(),
        flag::GORON_CITY,
        HASH.hash(),
        POT.to_string(),
        PIECE,
    )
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
        k => format!("{NEW}{k}"),
    }
}

/// The BoolExp that's true while Link would get step `k`.
fn gate(k: usize) -> String {
    format!("Rando_GoronPot_{k}")
}

/// What the pot drops when that isn't its heart piece.
fn dealt(drops: &HashMap<u64, Drop>) -> Option<&str> {
    Some(gifts::item_at(drops, HASH.hash(), PIECE)).filter(|item| **item != **PIECE)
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
        // The red rupee's, each supply's Link can be low on, then the
        // ammo's at every level that fires it.
        let fired = line.into_iter().skip(1).map(|(_, pouch)| pouch);
        let supplies = low::supplies(lines).map(|(_, pouch)| pouch.to_owned());
        let ammo = 1 + low::supplies(lines).count();
        let above: Vec<_> = (supplies.enumerate().map(|(i, pouch)| (i + 1, pouch)))
            .chain(fired.map(|pouch| (ammo, pouch)))
            .collect();
        let bottom = (0, above.first()?.1.clone());
        let steps = [bottom].into_iter().chain(above);
        return Some(steps.map(|(k, pouch)| (stand_in(k), pouch)).collect());
    }
    let levels = lines.climbs(item)?.iter().enumerate();
    Some(
        levels
            .map(|(k, (_, pouch))| (stand_in(k), pouch.to_string()))
            .collect(),
    )
}

/// How far each step of what the pot drops rises over the piece's spot, so
/// its lowest point meets the piece's. The scene and the pot set the prize
/// down by its origin, and the pose it lies in tips a long one into the
/// ground (the maintainer, 2026-12-17).
fn rises(romfs: &Romfs, item: &str, new_game: &NewGame) -> Result<Vec<f32>> {
    let tables = Tables::load(romfs)?;
    let piece = ActorPack::load(romfs, PIECE)?;
    let rise = |item: &str| {
        let item = crate::made::item_pack(romfs, item, new_game)?;
        let pose = standins::rest_pose(&tables.actor, &piece, &item)?;
        standins::placed_rise(&tables, Some(&piece), &piece, &item, Some(&pose))
    };
    shown(item, new_game).into_iter().map(rise).collect()
}

/// What the pot shows for `item`, a step at a time.
fn shown<'a>(item: &'a str, new_game: &NewGame) -> Vec<&'a str> {
    match shows::steps(item, Lines::of(new_game)) {
        Some(steps) => steps.into_iter().map(|(step, _)| step).collect(),
        None => vec![item],
    }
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
    for (k, shown) in shown(item, new_game).into_iter().enumerate() {
        StandIn {
            name: &stand_in(k),
            template: ActorPack::load(romfs, PIECE)?,
            item: crate::made::item_pack(romfs, shown, new_game)?,
            price: None,
            // The spots it's set down on rise, not its body ([`rises`]).
            stand: standins::Stand::Body,
            display: false,
        }
        .build(builder, tables)
        .with_context(|| format!("the Goron pot's stand-in for {shown}"))?;
    }
    // One spot for every step: the tallest's, so none sinks.
    let rise = rises(romfs, item, new_game)?.into_iter();
    hold(romfs, builder, rise.fold(f32::MIN, f32::max))
}

/// Name the stand-ins in the drop scene, when the seed deals the pot
/// something else.
pub fn rename(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    drops: &HashMap<u64, Drop>,
    new_game: &NewGame,
) -> Result<()> {
    let Some(item) = dealt(drops) else {
        return Ok(());
    };
    let asks = flows::timeline(romfs, ASKS)?;
    let at = flows::switch(&asks, IS_BOOL).with_context(|| format!("{ASKS} asks no Bool"))?;
    let asks = flows::model(&asks, IS_BOOL, at)?;
    let rises = rises(romfs, item, new_game)?;
    flows::edit(romfs, rewrites, DROP, |flow| bind(flow, &asks, &rises))
}

/// Bind the stand-ins wherever `flow` binds the heart piece: its actor, and
/// the params naming it. Each step past the first gets a run of its own
/// from the piece's first event on, behind its gate, asked as `asks` does.
/// Each step's spot rises by its own of `rises`.
fn bind(flow: &mut Flowchart, asks: &Model, rises: &[f32]) -> Result<()> {
    let piece = (flow.actors.iter()).position(|a| a.name == **PIECE);
    let piece = piece.with_context(|| format!("{} has no {PIECE}", flow.name))?;
    let first = flows::only(flow, (PIECE, flow::EVENT_WARP_TO_TARGET_POS_AND_ROT))?;
    let into = flow.links_to(first);
    let mut head = first;
    if rises.len() > 1 {
        // Only one step's is there, and the scene would make the others.
        flows::set(
            &mut flow.actors[piece].params,
            MEMBER,
            Value::Int(vec![IF_THERE]),
        )?;
    }
    for (k, &rise) in rises.iter().enumerate().skip(1) {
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
        raise(&mut flow.events[copies[&first] as usize].kind, rise)?;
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
    raise(&mut flow.events[first as usize].kind, rises[0])?;
    flow.actors[piece].name = NEW.into();
    for event in &mut flow.events {
        name(&mut event.kind, NEW)?;
    }
    into.into_iter().try_for_each(|l| flow.link(l, Some(head)))
}

/// Raise the spot `warp` sets an actor down on by `by`.
fn raise(warp: &mut EventKind, by: f32) -> Result<()> {
    let EventKind::Action { params, .. } = warp else {
        bail!("{DROP} sets the piece down with no action");
    };
    match params.iter_mut().find(|(key, _)| key == POSITION) {
        Some((_, Value::Float(at))) if at.len() == 3 => at[1] += by,
        _ => bail!("{DROP} sets the piece down on no spot"),
    }
    Ok(())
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

/// Name the stand-in in the pot's heart piece slot, and raise the spot the
/// pot lays it on by `rise`.
fn hold(romfs: &Romfs, builder: &mut ModBuilder, rise: f32) -> Result<()> {
    let pack = ActorPack::load(romfs, POT)?;
    let mut writer = pack.writer();
    let path = actors::path_of(&pack, field::ACTOR_HOLDER_REF)?;
    let old = actors::raw(&pack, &path)?;
    let new = held(&old)?;
    for (path, old, new) in [(path, old, new), laid(&pack, rise)?] {
        builder.resize(&path, old.len(), new.len())?;
        writer.add_file(path, new);
    }
    builder.write(&pack_file(POT), &writer.to_binary())
}

/// The pot's parameters file, laying a dropped prize `rise` over the
/// piece's spot.
fn laid(pack: &ActorPack, rise: f32) -> Result<actors::Edit> {
    let table = actors::path_of(pack, field::GAME_PARAMETER_TABLE_REF)?;
    let file = actors::component(&actors::resolved(pack, &table)?, PARAMETERS);
    let path = pack_path(&file.with_context(|| format!("{POT} has no {PARAMETERS}"))?);
    let old = actors::raw(pack, &path)?;
    let mut doc = BymlDoc::parse(&old)?;
    let off = [("X", 0.0), ("Y", rise), ("Z", 0.0)].map(|(k, v)| (k.into(), Byml::Float(v)));
    (doc.root.as_mut_map()?).insert(LAID.into(), Byml::Map(off.into_iter().collect()));
    Ok((path, old, doc.to_binary()))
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
        .insert(ACTOR.into(), actors::pouch_actor(NEW));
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
        let placed = actors.iter().find(|a| hash_of(a) == Some(HASH.hash()));
        assert_eq!(str_field(placed.unwrap(), GYAML), Some(POT.get()));
    }

    #[test]
    fn the_slot_names_the_stand_in() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let pack = ActorPack::load(&romfs, POT).unwrap();
        let path = actors::path_of(&pack, field::ACTOR_HOLDER_REF).unwrap();
        let new = held(&actors::raw(&pack, &path).unwrap()).unwrap();
        let doc = BymlDoc::parse(&new).unwrap();
        let slot = &doc.root.as_map().unwrap()[&**field::ACTOR_HOLD_SETTINGS]
            .as_map()
            .unwrap()[&**field::PRIZE_HEART_PIECE];
        let actor = slot.as_map().unwrap()[ACTOR].as_string().unwrap();
        assert!(actor.contains(&format!("/{NEW}.")), "{actor}");
    }

    #[test]
    fn the_pot_lays_the_prize_as_high_as_the_scene_does() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let pack = ActorPack::load(&romfs, POT).unwrap();
        let (path, old, new) = laid(&pack, 0.25).unwrap();
        assert!(path.contains(PARAMETERS));
        let root = |data: &[u8]| BymlDoc::parse(data).unwrap().root;
        let (old, mut new) = (root(&old), root(&new));
        let off = new.as_mut_map().unwrap().remove(LAID).unwrap();
        assert_eq!(new, old);
        let off = off.as_map().unwrap();
        let off = ["X", "Y", "Z"].map(|axis| off[axis].as_float().unwrap());
        assert_eq!(off, [0.0, 0.25, 0.0]);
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
        HashMap::from([(HASH.hash(), Drop::from(item.to_owned()))])
    }

    fn climbing() -> NewGame {
        NewGame {
            progressive: true,
            ..NewGame::default()
        }
    }

    /// The drop scene of a seed that deals the pot `item`, read back.
    fn scene(romfs: &Romfs, item: &str) -> Flowchart {
        let mut rewrites = Rewrites::default();
        rename(romfs, &mut rewrites, &deal(item), &climbing()).unwrap();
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

    /// The Hookshot's pose hangs it a quarter of a metre under its origin,
    /// the Boomerang's hardly at all (seen in the ground, 2026-12-17).
    #[test]
    fn a_prize_is_set_down_as_high_as_its_pose_reaches_under_it() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let heights = |flow: &Flowchart| -> Vec<f32> {
            let events = flows::runs_itself(flow, flow.entry_points[0].main).into_iter();
            let spots = events.filter_map(|e| match &flow.events[e as usize].kind {
                EventKind::Action { actor, params, .. } => {
                    let set_down = flow.actor_of(*actor).name.starts_with(NEW);
                    let spot = params.iter().find(|(key, _)| key == POSITION);
                    match spot.filter(|_| set_down) {
                        Some((_, Value::Float(at))) => Some(at[1]),
                        _ => None,
                    }
                }
                _ => None,
            });
            let mut spots: Vec<f32> = spots.collect();
            spots.sort_by(f32::total_cmp);
            spots
        };
        for (item, steps) in [(item::BOOMERANG, 1), (item::HOOKSHOT, 2)] {
            let mut rises = rises(&romfs, item, &climbing()).unwrap();
            assert_eq!(rises.len(), steps, "{item}");
            rises.sort_by(f32::total_cmp);
            let set: Vec<f32> = rises.iter().map(|rise| 99.0 + rise).collect();
            assert_eq!(heights(&scene(&romfs, item)), set, "{item}");
        }
        let long = rises(&romfs, item::HOOKSHOT, &climbing()).unwrap();
        assert!(long.iter().all(|r| (0.2..0.3).contains(r)), "{long:?}");
        let flat = rises(&romfs, item::BOOMERANG, &climbing()).unwrap()[0];
        assert!(flat.abs() < 0.05, "{flat}");
    }

    /// The seed's own items too, which have no row until they're written.
    #[test]
    fn every_level_of_every_line_has_a_height_to_rise_by() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = climbing();
        for &(level, _) in crate::progressive::LINES.into_iter().flatten() {
            let rises = rises(&romfs, level.get(), &new_game);
            let rises = rises.unwrap_or_else(|e| panic!("{level}: {e:#}"));
            assert!(
                rises.iter().all(|r| (-0.1..0.6).contains(r)),
                "{level}: {rises:?}"
            );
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
            let checks = crate::roster::dealt(&romfs, &new_game).unwrap();
            checks.iter().any(|c| c.hash == HASH)
        };
        assert!(dealt(true));
        assert!(!dealt(false));
        assert_eq!(flag_at(HASH.hash()), Some(TAKEN.to_string()));
        assert_eq!(flag_at(HASH.hash() + 1), None);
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
        assert_eq!(held(arrows, &[&ammo::any(item::RANGE_BOW)]), stand_in(1));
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
